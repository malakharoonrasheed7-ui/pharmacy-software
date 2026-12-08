use chrono::{NaiveDate, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::audit::record_audit;
use crate::commands::accounting::{
    get_ap_summary, get_ar_aging, get_balance_sheet, get_cash_and_bank_summary,
    get_profit_and_loss, get_trial_balance,
};
use crate::commands::pos::business_today_and_warning;
use crate::error::{CoreError, CoreResult};
use crate::export::{
    render_csv, render_pdf, render_xlsx, write_export_file, ExportCell, ExportColumn,
    ExportColumnKind, ReportExportData,
};
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportQuery {
    pub report_key: String,
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub branch_id: Option<String>,
    pub search: Option<String>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportColumnDto {
    pub key: String,
    pub header: String,
    pub kind: String, // TEXT | MONEY | INTEGER | DATE
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
#[serde(tag = "type", content = "value")]
pub enum ReportCellDto {
    Text(String),
    Money(i64),
    Integer(i64),
    Date(String),
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReportResultDto {
    pub report_key: String,
    pub title: String,
    pub date_range: String,
    pub columns: Vec<ReportColumnDto>,
    pub rows: Vec<Vec<ReportCellDto>>,
    pub totals: Option<Vec<ReportCellDto>>,
    pub total_rows: usize,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ExportFileResultDto {
    pub file_path: String,
    pub file_name: String,
    pub format: String,
    pub row_count: usize,
    pub bytes: Vec<u8>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountingReconciliationDto {
    pub trial_balance_reconciles: bool,
    pub balance_sheet_balances: bool,
    pub ar_reconciles: bool,
    pub ar_ledger_minor: i64,
    pub ar_gl_minor: i64,
    pub ap_reconciles: bool,
    pub ap_ledger_minor: i64,
    pub ap_gl_minor: i64,
    pub inventory_stock_minor: i64,
    pub inventory_gl_minor: i64,
    pub inventory_variance_minor: i64,
    pub cash_sessions_open_count: i64,
    pub source_of_truth_note: String,
}

fn validate_dates(df: Option<&str>, dt: Option<&str>) -> CoreResult<(Option<String>, Option<String>)> {
    let f = clean_opt(df);
    let t = clean_opt(dt);
    let f_d = if let Some(ref s) = f {
        Some(
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|_| CoreError::Validation(format!("Invalid dateFrom '{s}'")))?,
        )
    } else {
        None
    };
    let t_d = if let Some(ref s) = t {
        Some(
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|_| CoreError::Validation(format!("Invalid dateTo '{s}'")))?,
        )
    } else {
        None
    };
    if let (Some(a), Some(b)) = (f_d, t_d) {
        if b < a {
            return Err(CoreError::Validation(
                "dateTo cannot be earlier than dateFrom.".to_string(),
            ));
        }
    }
    Ok((f, t))
}

fn check_report_permission(ctx: &AppContext, report_key: &str) -> CoreResult<crate::security::ActiveSession> {
    if report_key.starts_with("sales_") {
        ctx.session
            .require_any_permission(&["reports.sales.view", "reports.view"])
    } else if report_key.starts_with("purchases_") || report_key.starts_with("purchase_") || report_key == "supplier_payments" {
        ctx.session
            .require_any_permission(&["reports.purchase.view", "reports.view"])
    } else if report_key.starts_with("inventory_") {
        ctx.session
            .require_any_permission(&["reports.inventory.view", "reports.view"])
    } else if report_key.starts_with("customers_") {
        ctx.session
            .require_any_permission(&["reports.customer.view", "reports.view"])
    } else if report_key.starts_with("suppliers_") {
        ctx.session
            .require_any_permission(&["reports.supplier.view", "reports.view"])
    } else if report_key.starts_with("prescriptions_") {
        ctx.session
            .require_any_permission(&["reports.prescription.view", "reports.view"])
    } else if report_key.starts_with("fin_") {
        ctx.session.require_any_permission(&[
            "reports.accounting.view",
            "accounting.reports.view",
            "accounting.view",
            "reports.view",
        ])
    } else {
        Err(CoreError::Validation(format!(
            "Unknown report key '{report_key}'."
        )))
    }
}

fn col(key: &str, header: &str, kind: &str) -> ReportColumnDto {
    ReportColumnDto {
        key: key.to_string(),
        header: header.to_string(),
        kind: kind.to_string(),
    }
}

fn build_report(ctx: &AppContext, query: &ReportQuery) -> CoreResult<ReportResultDto> {
    let key = query.report_key.trim();
    let _user = check_report_permission(ctx, key)?;
    let (df, dt) = validate_dates(query.date_from.as_deref(), query.date_to.as_deref())?;
    let branch_id = clean_opt(query.branch_id.as_deref());
    let search = clean_opt(query.search.as_deref()).map(|s| s.to_lowercase());
    let date_range = match (&df, &dt) {
        (Some(a), Some(b)) => format!("{a} to {b}"),
        (Some(a), None) => format!("From {a}"),
        (None, Some(b)) => format!("Up to {b}"),
        (None, None) => "All Dates".to_string(),
    };

    let (title, columns, mut rows, totals): (
        &str,
        Vec<ReportColumnDto>,
        Vec<Vec<ReportCellDto>>,
        Option<Vec<ReportCellDto>>,
    ) = if key.starts_with("fin_") {
        match key {
            "fin_trial_balance" => {
                let tb = get_trial_balance(ctx, df.as_deref(), dt.as_deref())?;
                let cols = vec![
                    col("code", "Code", "TEXT"),
                    col("name", "Account", "TEXT"),
                    col("type", "Type", "TEXT"),
                    col("pdr", "Period Debit", "MONEY"),
                    col("pcr", "Period Credit", "MONEY"),
                    col("cdr", "Closing Debit", "MONEY"),
                    col("ccr", "Closing Credit", "MONEY"),
                ];
                let r = tb
                    .rows
                    .into_iter()
                    .map(|x| {
                        vec![
                            ReportCellDto::Text(x.account_code),
                            ReportCellDto::Text(x.account_name),
                            ReportCellDto::Text(x.account_type),
                            ReportCellDto::Money(x.period_debit_minor),
                            ReportCellDto::Money(x.period_credit_minor),
                            ReportCellDto::Money(x.closing_debit_minor),
                            ReportCellDto::Money(x.closing_credit_minor),
                        ]
                    })
                    .collect();
                let tot = vec![
                    ReportCellDto::Text("TOTAL".to_string()),
                    ReportCellDto::Text(String::new()),
                    ReportCellDto::Text(String::new()),
                    ReportCellDto::Money(tb.total_period_debit_minor),
                    ReportCellDto::Money(tb.total_period_credit_minor),
                    ReportCellDto::Money(tb.total_closing_debit_minor),
                    ReportCellDto::Money(tb.total_closing_credit_minor),
                ];
                ("Trial Balance", cols, r, Some(tot))
            }
            "fin_profit_and_loss" => {
                let pnl = get_profit_and_loss(ctx, df.as_deref(), dt.as_deref())?;
                let cols = vec![
                    col("line", "Statement Line", "TEXT"),
                    col("amount", "Amount", "MONEY"),
                ];
                let r = vec![
                    vec![ReportCellDto::Text("Sales Revenue".to_string()), ReportCellDto::Money(pnl.sales_revenue_minor)],
                    vec![ReportCellDto::Text("Less: Sales Returns".to_string()), ReportCellDto::Money(-pnl.sales_returns_minor)],
                    vec![ReportCellDto::Text("Net Revenue".to_string()), ReportCellDto::Money(pnl.net_revenue_minor)],
                    vec![ReportCellDto::Text("Cost of Goods Sold".to_string()), ReportCellDto::Money(-pnl.cogs_minor)],
                    vec![ReportCellDto::Text("Gross Profit".to_string()), ReportCellDto::Money(pnl.gross_profit_minor)],
                    vec![ReportCellDto::Text("Operating Expenses".to_string()), ReportCellDto::Money(-pnl.operating_expenses_minor)],
                    vec![ReportCellDto::Text("Other Income".to_string()), ReportCellDto::Money(pnl.other_income_minor)],
                    vec![ReportCellDto::Text("Net Profit / (Loss)".to_string()), ReportCellDto::Money(pnl.net_profit_minor)],
                ];
                ("Profit & Loss Statement", cols, r, None)
            }
            "fin_balance_sheet" => {
                let bs = get_balance_sheet(ctx, dt.as_deref())?;
                let cols = vec![
                    col("section", "Section", "TEXT"),
                    col("code", "Code", "TEXT"),
                    col("name", "Account", "TEXT"),
                    col("bal", "Balance", "MONEY"),
                ];
                let mut r = Vec::new();
                for a in bs.assets {
                    r.push(vec![ReportCellDto::Text("ASSET".to_string()), ReportCellDto::Text(a.account_code), ReportCellDto::Text(a.account_name), ReportCellDto::Money(a.balance_minor)]);
                }
                for l in bs.liabilities {
                    r.push(vec![ReportCellDto::Text("LIABILITY".to_string()), ReportCellDto::Text(l.account_code), ReportCellDto::Text(l.account_name), ReportCellDto::Money(l.balance_minor)]);
                }
                for e in bs.equity {
                    r.push(vec![ReportCellDto::Text("EQUITY".to_string()), ReportCellDto::Text(e.account_code), ReportCellDto::Text(e.account_name), ReportCellDto::Money(e.balance_minor)]);
                }
                r.push(vec![ReportCellDto::Text("EQUITY".to_string()), ReportCellDto::Text("RE".to_string()), ReportCellDto::Text("Current Earnings".to_string()), ReportCellDto::Money(bs.retained_earnings_minor)]);
                ("Balance Sheet", cols, r, None)
            }
            _ => {
                let cb = get_cash_and_bank_summary(ctx, df.as_deref(), dt.as_deref())?;
                let cols = vec![
                    col("acct", "Account", "TEXT"),
                    col("inflow", "Inflow", "MONEY"),
                    col("outflow", "Outflow", "MONEY"),
                    col("bal", "Balance", "MONEY"),
                ];
                let r = vec![
                    vec![ReportCellDto::Text("Cash on Hand".to_string()), ReportCellDto::Money(cb.cash_inflow_minor), ReportCellDto::Money(cb.cash_outflow_minor), ReportCellDto::Money(cb.cash_balance_minor)],
                    vec![ReportCellDto::Text("Bank Account".to_string()), ReportCellDto::Money(cb.bank_inflow_minor), ReportCellDto::Money(cb.bank_outflow_minor), ReportCellDto::Money(cb.bank_balance_minor)],
                ];
                let tot = vec![
                    ReportCellDto::Text("TOTAL LIQUID".to_string()),
                    ReportCellDto::Money(cb.cash_inflow_minor + cb.bank_inflow_minor),
                    ReportCellDto::Money(cb.cash_outflow_minor + cb.bank_outflow_minor),
                    ReportCellDto::Money(cb.total_liquid_minor),
                ];
                ("Cash & Bank Summary", cols, r, Some(tot))
            }
        }
    } else if key == "customers_ar_aging" {
        let ar = get_ar_aging(ctx, dt.as_deref())?;
        let cols = vec![
            col("code", "Code", "TEXT"),
            col("name", "Customer", "TEXT"),
            col("out", "Outstanding", "MONEY"),
            col("cur", "Current", "MONEY"),
            col("d30", "1-30 Days", "MONEY"),
            col("d60", "31-60 Days", "MONEY"),
            col("d90", "61-90 Days", "MONEY"),
            col("over90", ">90 Days", "MONEY"),
        ];
        let r = ar
            .rows
            .into_iter()
            .map(|x| {
                vec![
                    ReportCellDto::Text(x.customer_code),
                    ReportCellDto::Text(x.customer_name),
                    ReportCellDto::Money(x.outstanding_minor),
                    ReportCellDto::Money(x.current_minor),
                    ReportCellDto::Money(x.days_1_30_minor),
                    ReportCellDto::Money(x.days_31_60_minor),
                    ReportCellDto::Money(x.days_61_90_minor),
                    ReportCellDto::Money(x.over_90_minor),
                ]
            })
            .collect();
        (
            "Accounts Receivable Aging",
            cols,
            r,
            Some(vec![
                ReportCellDto::Text("TOTAL".to_string()),
                ReportCellDto::Text(String::new()),
                ReportCellDto::Money(ar.total_outstanding_minor),
                ReportCellDto::Text(String::new()),
                ReportCellDto::Text(String::new()),
                ReportCellDto::Text(String::new()),
                ReportCellDto::Text(String::new()),
                ReportCellDto::Text(String::new()),
            ]),
        )
    } else if key == "suppliers_ap_aging" {
        let ap = get_ap_summary(ctx)?;
        let cols = vec![
            col("code", "Code", "TEXT"),
            col("name", "Supplier", "TEXT"),
            col("out", "Outstanding Payable", "MONEY"),
        ];
        let r = ap
            .rows
            .into_iter()
            .map(|x| {
                vec![
                    ReportCellDto::Text(x.supplier_code),
                    ReportCellDto::Text(x.supplier_name),
                    ReportCellDto::Money(x.outstanding_minor),
                ]
            })
            .collect();
        (
            "Accounts Payable Summary",
            cols,
            r,
            Some(vec![
                ReportCellDto::Text("TOTAL".to_string()),
                ReportCellDto::Text(String::new()),
                ReportCellDto::Money(ap.total_payable_minor),
            ]),
        )
    } else {
        let conn = ctx.db.lock_conn()?;
        let (today, warning_days) = business_today_and_warning(&conn);
        let today_str = today.format("%Y-%m-%d").to_string();
        let near_cutoff = (today + chrono::Duration::days(warning_days))
            .format("%Y-%m-%d")
            .to_string();

        match key {
            "sales_daily" | "sales_weekly" | "sales_monthly" => {
                let grp = match key {
                    "sales_weekly" => "strftime('%Y-W%W', sale_date)",
                    "sales_monthly" => "substr(sale_date, 1, 7)",
                    _ => "sale_date",
                };
                let sql = format!(
                    "SELECT {grp} AS period, COUNT(*), COALESCE(SUM(subtotal_minor), 0),
                            COALESCE(SUM(discount_minor), 0), COALESCE(SUM(tax_minor), 0),
                            COALESCE(SUM(total_minor), 0)
                     FROM sales
                     WHERE status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND (?1 IS NULL OR sale_date >= ?1)
                       AND (?2 IS NULL OR sale_date <= ?2)
                       AND (?3 IS NULL OR branch_id = ?3)
                     GROUP BY period ORDER BY period DESC"
                );
                let mut stmt = conn.prepare(&sql)?;
                let r: Vec<Vec<ReportCellDto>> = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Date(row.get(0)?),
                            ReportCellDto::Integer(row.get(1)?),
                            ReportCellDto::Money(row.get(2)?),
                            ReportCellDto::Money(row.get(3)?),
                            ReportCellDto::Money(row.get(4)?),
                            ReportCellDto::Money(row.get(5)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                let tot_cnt: i64 = r.iter().filter_map(|x| match x[1] { ReportCellDto::Integer(v) => Some(v), _ => None }).sum();
                let tot_gross: i64 = r.iter().filter_map(|x| match x[2] { ReportCellDto::Money(v) => Some(v), _ => None }).sum();
                let tot_disc: i64 = r.iter().filter_map(|x| match x[3] { ReportCellDto::Money(v) => Some(v), _ => None }).sum();
                let tot_tax: i64 = r.iter().filter_map(|x| match x[4] { ReportCellDto::Money(v) => Some(v), _ => None }).sum();
                let tot_net: i64 = r.iter().filter_map(|x| match x[5] { ReportCellDto::Money(v) => Some(v), _ => None }).sum();
                (
                    match key {
                        "sales_weekly" => "Weekly Sales Summary",
                        "sales_monthly" => "Monthly Sales Summary",
                        _ => "Daily Sales Summary",
                    },
                    vec![
                        col("period", "Period", "DATE"),
                        col("txns", "Invoices", "INTEGER"),
                        col("gross", "Subtotal", "MONEY"),
                        col("disc", "Discount", "MONEY"),
                        col("tax", "Tax", "MONEY"),
                        col("net", "Net Sales", "MONEY"),
                    ],
                    r,
                    Some(vec![
                        ReportCellDto::Text("TOTAL".to_string()),
                        ReportCellDto::Integer(tot_cnt),
                        ReportCellDto::Money(tot_gross),
                        ReportCellDto::Money(tot_disc),
                        ReportCellDto::Money(tot_tax),
                        ReportCellDto::Money(tot_net),
                    ]),
                )
            }
            "sales_by_medicine" => {
                let mut stmt = conn.prepare(
                    "SELECT si.medicine_name_snapshot, COALESCE(SUM(si.quantity - si.returned_qty), 0) AS qty,
                            COALESCE(SUM(si.discount_minor), 0), COALESCE(SUM(si.line_total_minor), 0)
                     FROM sale_items si
                     JOIN sales s ON s.id = si.sale_id
                     WHERE s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND (?1 IS NULL OR s.sale_date >= ?1)
                       AND (?2 IS NULL OR s.sale_date <= ?2)
                       AND (?3 IS NULL OR s.branch_id = ?3)
                     GROUP BY si.medicine_id, si.medicine_name_snapshot
                     ORDER BY SUM(si.line_total_minor) DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Integer(row.get(1)?),
                            ReportCellDto::Money(row.get(2)?),
                            ReportCellDto::Money(row.get(3)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Sales by Medicine (Best Sellers)",
                    vec![
                        col("med", "Medicine", "TEXT"),
                        col("qty", "Net Qty Sold", "INTEGER"),
                        col("disc", "Discounts", "MONEY"),
                        col("total", "Sales Total", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "sales_by_category" => {
                let mut stmt = conn.prepare(
                    "SELECT COALESCE(mc.name, 'Uncategorized'),
                            COALESCE(SUM(si.quantity - si.returned_qty), 0),
                            COALESCE(SUM(si.line_total_minor), 0)
                     FROM sale_items si
                     JOIN sales s ON s.id = si.sale_id
                     JOIN medicines m ON m.id = si.medicine_id
                     LEFT JOIN medicine_categories mc ON mc.id = m.category_id
                     WHERE s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND (?1 IS NULL OR s.sale_date >= ?1)
                       AND (?2 IS NULL OR s.sale_date <= ?2)
                       AND (?3 IS NULL OR s.branch_id = ?3)
                     GROUP BY mc.id
                     ORDER BY SUM(si.line_total_minor) DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Integer(row.get(1)?),
                            ReportCellDto::Money(row.get(2)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Sales by Category",
                    vec![
                        col("cat", "Category", "TEXT"),
                        col("qty", "Net Qty", "INTEGER"),
                        col("total", "Sales Total", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "sales_by_cashier" => {
                let mut stmt = conn.prepare(
                    "SELECT COALESCE(s.cashier_name_snapshot, u.full_name), COUNT(*),
                            COALESCE(SUM(s.discount_minor), 0), COALESCE(SUM(s.total_minor), 0)
                     FROM sales s
                     JOIN users u ON u.id = s.cashier_id
                     WHERE s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND (?1 IS NULL OR s.sale_date >= ?1)
                       AND (?2 IS NULL OR s.sale_date <= ?2)
                       AND (?3 IS NULL OR s.branch_id = ?3)
                     GROUP BY s.cashier_id
                     ORDER BY SUM(s.total_minor) DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Integer(row.get(1)?),
                            ReportCellDto::Money(row.get(2)?),
                            ReportCellDto::Money(row.get(3)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Sales by Cashier",
                    vec![
                        col("cashier", "Cashier", "TEXT"),
                        col("cnt", "Invoices", "INTEGER"),
                        col("disc", "Discounts", "MONEY"),
                        col("total", "Sales Total", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "sales_by_customer" | "sales_credit" => {
                let credit_only = key == "sales_credit";
                let mut stmt = conn.prepare(
                    "SELECT COALESCE(s.customer_name_snapshot, 'Walk-in Customer'), COUNT(*),
                            COALESCE(SUM(s.total_minor), 0), COALESCE(SUM(s.paid_minor), 0),
                            COALESCE(SUM(s.balance_due_minor), 0)
                     FROM sales s
                     WHERE s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND (?1 IS NULL OR s.sale_date >= ?1)
                       AND (?2 IS NULL OR s.sale_date <= ?2)
                       AND (?3 IS NULL OR s.branch_id = ?3)
                       AND (?4 = 0 OR s.balance_due_minor > 0 OR EXISTS (
                           SELECT 1 FROM sale_payments sp WHERE sp.sale_id = s.id AND sp.payment_method = 'CREDIT'
                       ))
                     GROUP BY s.customer_id, s.customer_name_snapshot
                     ORDER BY SUM(s.total_minor) DESC",
                )?;
                let r = stmt
                    .query_map(
                        rusqlite::params![df, dt, branch_id, if credit_only { 1 } else { 0 }],
                        |row| {
                            Ok(vec![
                                ReportCellDto::Text(row.get(0)?),
                                ReportCellDto::Integer(row.get(1)?),
                                ReportCellDto::Money(row.get(2)?),
                                ReportCellDto::Money(row.get(3)?),
                                ReportCellDto::Money(row.get(4)?),
                            ])
                        },
                    )?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    if credit_only { "Credit Sales Report" } else { "Sales by Customer" },
                    vec![
                        col("cust", "Customer", "TEXT"),
                        col("cnt", "Invoices", "INTEGER"),
                        col("tot", "Total Billed", "MONEY"),
                        col("paid", "Paid", "MONEY"),
                        col("due", "Balance Due", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "sales_by_payment_method" => {
                let mut stmt = conn.prepare(
                    "SELECT sp.payment_method, COUNT(*), COALESCE(SUM(sp.amount_minor), 0)
                     FROM sale_payments sp
                     JOIN sales s ON s.id = sp.sale_id
                     WHERE s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND sp.status = 'POSTED'
                       AND (?1 IS NULL OR s.sale_date >= ?1)
                       AND (?2 IS NULL OR s.sale_date <= ?2)
                       AND (?3 IS NULL OR s.branch_id = ?3)
                     GROUP BY sp.payment_method
                     ORDER BY SUM(sp.amount_minor) DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Integer(row.get(1)?),
                            ReportCellDto::Money(row.get(2)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Sales by Payment Method",
                    vec![
                        col("method", "Payment Method", "TEXT"),
                        col("cnt", "Allocations", "INTEGER"),
                        col("amt", "Tendered Amount", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "sales_returns" => {
                let mut stmt = conn.prepare(
                    "SELECT sr.return_number, sr.return_date, s.invoice_number, sr.refund_method,
                            sr.reason, sr.total_refund_minor
                     FROM sales_returns sr
                     JOIN sales s ON s.id = sr.original_sale_id
                     WHERE sr.status = 'POSTED'
                       AND (?1 IS NULL OR sr.return_date >= ?1)
                       AND (?2 IS NULL OR sr.return_date <= ?2)
                       AND (?3 IS NULL OR sr.branch_id = ?3)
                     ORDER BY sr.return_date DESC, sr.created_at DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Text(row.get(4)?),
                            ReportCellDto::Money(row.get(5)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Sales Returns & Refunds",
                    vec![
                        col("ret", "Return #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("inv", "Original Invoice", "TEXT"),
                        col("method", "Refund Method", "TEXT"),
                        col("reason", "Reason", "TEXT"),
                        col("amt", "Refund Total", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "sales_discounts" => {
                let mut stmt = conn.prepare(
                    "SELECT invoice_number, sale_date, COALESCE(customer_name_snapshot, 'Walk-in'),
                            subtotal_minor, discount_minor, total_minor
                     FROM sales
                     WHERE status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND discount_minor > 0
                       AND (?1 IS NULL OR sale_date >= ?1)
                       AND (?2 IS NULL OR sale_date <= ?2)
                       AND (?3 IS NULL OR branch_id = ?3)
                     ORDER BY sale_date DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Money(row.get(3)?),
                            ReportCellDto::Money(row.get(4)?),
                            ReportCellDto::Money(row.get(5)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Discounts Report",
                    vec![
                        col("inv", "Invoice #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("cust", "Customer", "TEXT"),
                        col("sub", "Subtotal", "MONEY"),
                        col("disc", "Discount", "MONEY"),
                        col("tot", "Net Total", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "purchases_daily" | "purchases_monthly" | "purchases_grn" => {
                let mut stmt = conn.prepare(
                    "SELECT gr.grn_number, gr.received_date, s.name, COALESCE(gr.supplier_invoice_no, '—'),
                            gr.total_minor
                     FROM goods_receipts gr
                     JOIN suppliers s ON s.id = gr.supplier_id
                     WHERE gr.status = 'POSTED'
                       AND (?1 IS NULL OR gr.received_date >= ?1)
                       AND (?2 IS NULL OR gr.received_date <= ?2)
                       AND (?3 IS NULL OR gr.branch_id = ?3)
                     ORDER BY gr.received_date DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Money(row.get(4)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Goods Receipts & Purchases",
                    vec![
                        col("grn", "GRN #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("sup", "Supplier", "TEXT"),
                        col("sinv", "Supplier Inv #", "TEXT"),
                        col("tot", "Total", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "purchases_by_supplier" => {
                let mut stmt = conn.prepare(
                    "SELECT s.name, COUNT(gr.id), COALESCE(SUM(gr.total_minor), 0)
                     FROM goods_receipts gr
                     JOIN suppliers s ON s.id = gr.supplier_id
                     WHERE gr.status = 'POSTED'
                       AND (?1 IS NULL OR gr.received_date >= ?1)
                       AND (?2 IS NULL OR gr.received_date <= ?2)
                       AND (?3 IS NULL OR gr.branch_id = ?3)
                     GROUP BY s.id
                     ORDER BY SUM(gr.total_minor) DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Integer(row.get(1)?),
                            ReportCellDto::Money(row.get(2)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Supplier-Wise Purchases",
                    vec![
                        col("sup", "Supplier", "TEXT"),
                        col("cnt", "GRNs", "INTEGER"),
                        col("tot", "Total Purchased", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "purchases_by_medicine" => {
                let mut stmt = conn.prepare(
                    "SELECT m.name, COALESCE(SUM(gri.quantity_received + gri.bonus_quantity), 0),
                            COALESCE(SUM(gri.line_total_minor), 0)
                     FROM goods_receipt_items gri
                     JOIN goods_receipts gr ON gr.id = gri.grn_id
                     JOIN medicines m ON m.id = gri.medicine_id
                     WHERE gr.status = 'POSTED'
                       AND (?1 IS NULL OR gr.received_date >= ?1)
                       AND (?2 IS NULL OR gr.received_date <= ?2)
                       AND (?3 IS NULL OR gr.branch_id = ?3)
                     GROUP BY m.id
                     ORDER BY SUM(gri.line_total_minor) DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Integer(row.get(1)?),
                            ReportCellDto::Money(row.get(2)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Medicine-Wise Purchases",
                    vec![
                        col("med", "Medicine", "TEXT"),
                        col("qty", "Qty Received", "INTEGER"),
                        col("tot", "Total Cost", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "purchase_returns" => {
                let mut stmt = conn.prepare(
                    "SELECT pr.return_number, pr.return_date, s.name, pr.reason, pr.total_minor
                     FROM purchase_returns pr
                     JOIN suppliers s ON s.id = pr.supplier_id
                     WHERE (?1 IS NULL OR pr.return_date >= ?1)
                       AND (?2 IS NULL OR pr.return_date <= ?2)
                       AND (?3 IS NULL OR pr.branch_id = ?3)
                     ORDER BY pr.return_date DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Money(row.get(4)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Purchase Returns",
                    vec![
                        col("ret", "Return #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("sup", "Supplier", "TEXT"),
                        col("reason", "Reason", "TEXT"),
                        col("tot", "Total", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "purchases_unpaid" | "purchases_overdue" => {
                let overdue_only = key == "purchases_overdue";
                let mut stmt = conn.prepare(
                    "SELECT pi.invoice_number, s.name, pi.invoice_date, COALESCE(pi.due_date, '—'),
                            pi.total_minor, pi.paid_minor, pi.balance_due_minor, pi.status
                     FROM purchase_invoices pi
                     JOIN suppliers s ON s.id = pi.supplier_id
                     WHERE pi.status != 'PAID' AND pi.balance_due_minor > 0
                       AND (?1 = 0 OR (pi.due_date IS NOT NULL AND pi.due_date < ?2))
                     ORDER BY pi.invoice_date ASC",
                )?;
                let r = stmt
                    .query_map(
                        rusqlite::params![if overdue_only { 1 } else { 0 }, today_str],
                        |row| {
                            Ok(vec![
                                ReportCellDto::Text(row.get(0)?),
                                ReportCellDto::Text(row.get(1)?),
                                ReportCellDto::Date(row.get(2)?),
                                ReportCellDto::Date(row.get(3)?),
                                ReportCellDto::Money(row.get(4)?),
                                ReportCellDto::Money(row.get(5)?),
                                ReportCellDto::Money(row.get(6)?),
                                ReportCellDto::Text(row.get(7)?),
                            ])
                        },
                    )?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    if overdue_only { "Overdue Supplier Invoices" } else { "Unpaid Supplier Invoices" },
                    vec![
                        col("inv", "Invoice #", "TEXT"),
                        col("sup", "Supplier", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("due", "Due Date", "DATE"),
                        col("tot", "Total", "MONEY"),
                        col("paid", "Paid", "MONEY"),
                        col("bal", "Balance Due", "MONEY"),
                        col("st", "Status", "TEXT"),
                    ],
                    r,
                    None,
                )
            }
            "supplier_payments" | "suppliers_payments" => {
                let mut stmt = conn.prepare(
                    "SELECT sp.payment_no, sp.payment_date, s.name, sp.payment_method,
                            sp.amount_minor, sp.status
                     FROM supplier_payments sp
                     JOIN suppliers s ON s.id = sp.supplier_id
                     WHERE (?1 IS NULL OR sp.payment_date >= ?1)
                       AND (?2 IS NULL OR sp.payment_date <= ?2)
                     ORDER BY sp.payment_date DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Money(row.get(4)?),
                            ReportCellDto::Text(row.get(5)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Supplier Payment History",
                    vec![
                        col("pay", "Payment #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("sup", "Supplier", "TEXT"),
                        col("m", "Method", "TEXT"),
                        col("amt", "Amount", "MONEY"),
                        col("st", "Status", "TEXT"),
                    ],
                    r,
                    None,
                )
            }
            "inventory_current" | "inventory_low_stock" | "inventory_out_of_stock" => {
                let filter_mode = match key {
                    "inventory_low_stock" => 1,
                    "inventory_out_of_stock" => 2,
                    _ => 0,
                };
                let mut stmt = conn.prepare(
                    "SELECT m.sku, m.name, m.reorder_level,
                            COALESCE(SUM(CASE WHEN mb.status='ACTIVE' AND mb.expiry_date >= ?1 THEN MAX(0, bi.quantity_on_hand - bi.reserved_quantity) ELSE 0 END), 0) AS qty,
                            COALESCE(SUM(CASE WHEN mb.status='ACTIVE' AND mb.expiry_date >= ?1 THEN bi.quantity_on_hand * mb.purchase_cost_minor ELSE 0 END), 0) AS val
                     FROM medicines m
                     LEFT JOIN medicine_batches mb ON mb.medicine_id = m.id
                     LEFT JOIN batch_inventory bi ON bi.batch_id = mb.id AND (?2 IS NULL OR bi.branch_id = ?2)
                     WHERE m.is_active = 1
                     GROUP BY m.id
                     HAVING (?3 = 0) OR (?3 = 1 AND qty <= m.reorder_level) OR (?3 = 2 AND qty <= 0)
                     ORDER BY m.name ASC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![today_str, branch_id, filter_mode], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Integer(row.get(2)?),
                            ReportCellDto::Integer(row.get(3)?),
                            ReportCellDto::Money(row.get(4)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    match filter_mode {
                        1 => "Low-Stock Medicines",
                        2 => "Out-of-Stock Medicines",
                        _ => "Current Medicine Stock",
                    },
                    vec![
                        col("sku", "SKU", "TEXT"),
                        col("med", "Medicine", "TEXT"),
                        col("reord", "Reorder Level", "INTEGER"),
                        col("qty", "Sellable Qty", "INTEGER"),
                        col("val", "Cost Valuation", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "inventory_fast_moving" => {
                let mut stmt = conn.prepare(
                    "SELECT m.name,
                            COALESCE(m.rack_location, '—'),
                            COALESCE(SUM(si.quantity), 0) AS qty_sold,
                            COALESCE(SUM(si.line_total_minor), 0) AS revenue,
                            COALESCE((
                                SELECT SUM(CASE WHEN mb.status='ACTIVE' AND mb.expiry_date >= ?1 THEN MAX(0, bi.quantity_on_hand - bi.reserved_quantity) ELSE 0 END)
                                FROM medicine_batches mb
                                JOIN batch_inventory bi ON bi.batch_id = mb.id AND (?4 IS NULL OR bi.branch_id = ?4)
                                WHERE mb.medicine_id = m.id
                            ), 0) AS current_stock
                     FROM sale_items si
                     JOIN sales s ON s.id = si.sale_id
                     JOIN medicines m ON m.id = si.medicine_id
                     WHERE s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                       AND (?2 IS NULL OR s.sale_date >= ?2)
                       AND (?3 IS NULL OR s.sale_date <= ?3)
                       AND (?4 IS NULL OR s.branch_id = ?4)
                     GROUP BY m.id
                     ORDER BY qty_sold DESC, revenue DESC
                     LIMIT 50",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![today_str, df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Integer(row.get(2)?),
                            ReportCellDto::Money(row.get(3)?),
                            ReportCellDto::Integer(row.get(4)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Fast-Moving Medicines",
                    vec![
                        col("med", "Medicine", "TEXT"),
                        col("rack", "Rack / Shelf", "TEXT"),
                        col("sold", "Qty Sold", "INTEGER"),
                        col("rev", "Sales Revenue", "MONEY"),
                        col("stock", "Current Stock", "INTEGER"),
                    ],
                    r,
                    None,
                )
            }
            "inventory_dead_stock" => {
                let mut stmt = conn.prepare(
                    "SELECT m.name,
                            COALESCE(m.rack_location, '—'),
                            COALESCE(SUM(CASE WHEN mb.status='ACTIVE' AND mb.expiry_date >= ?1 THEN MAX(0, bi.quantity_on_hand - bi.reserved_quantity) ELSE 0 END), 0) AS qty,
                            COALESCE(SUM(CASE WHEN mb.status='ACTIVE' AND mb.expiry_date >= ?1 THEN MAX(0, bi.quantity_on_hand - bi.reserved_quantity) * mb.purchase_cost_minor ELSE 0 END), 0) AS cost_val,
                            COALESCE((
                                SELECT MAX(s2.sale_date)
                                FROM sale_items si2
                                JOIN sales s2 ON s2.id = si2.sale_id
                                WHERE si2.medicine_id = m.id AND s2.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                            ), 'Never') AS last_sold
                     FROM medicines m
                     JOIN medicine_batches mb ON mb.medicine_id = m.id
                     JOIN batch_inventory bi ON bi.batch_id = mb.id AND (?4 IS NULL OR bi.branch_id = ?4)
                     WHERE m.is_active = 1
                       AND NOT EXISTS (
                           SELECT 1
                           FROM sale_items si
                           JOIN sales s ON s.id = si.sale_id
                           WHERE si.medicine_id = m.id
                             AND s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
                             AND (?2 IS NULL OR s.sale_date >= ?2)
                             AND (?3 IS NULL OR s.sale_date <= ?3)
                             AND (?4 IS NULL OR s.branch_id = ?4)
                       )
                     GROUP BY m.id
                     HAVING qty > 0
                     ORDER BY cost_val DESC, m.name ASC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![today_str, df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Integer(row.get(2)?),
                            ReportCellDto::Money(row.get(3)?),
                            ReportCellDto::Text(row.get(4)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Dead Stock (No Sales in Period)",
                    vec![
                        col("med", "Medicine", "TEXT"),
                        col("rack", "Rack / Shelf", "TEXT"),
                        col("qty", "Sellable Stock", "INTEGER"),
                        col("cost", "Trapped Cost Value", "MONEY"),
                        col("last", "Last Sold Date", "TEXT"),
                    ],
                    r,
                    None,
                )
            }
            "inventory_batches" | "inventory_valuation" | "inventory_expiring" | "inventory_expired" | "inventory_quarantined" => {
                let mode = match key {
                    "inventory_expiring" => 1,
                    "inventory_expired" => 2,
                    "inventory_quarantined" => 3,
                    _ => 0,
                };
                let mut stmt = conn.prepare(
                    "SELECT m.name, mb.batch_number, mb.expiry_date, mb.status,
                            bi.quantity_on_hand, mb.purchase_cost_minor,
                            (bi.quantity_on_hand * mb.purchase_cost_minor) AS val
                     FROM batch_inventory bi
                     JOIN medicine_batches mb ON mb.id = bi.batch_id
                     JOIN medicines m ON m.id = mb.medicine_id
                     WHERE bi.quantity_on_hand > 0
                       AND (?1 IS NULL OR bi.branch_id = ?1)
                       AND (
                         (?2 = 0)
                         OR (?2 = 1 AND mb.status = 'ACTIVE' AND mb.expiry_date >= ?3 AND mb.expiry_date <= ?4)
                         OR (?2 = 2 AND mb.status IN ('ACTIVE','EXPIRED') AND mb.expiry_date < ?3)
                         OR (?2 = 3 AND mb.status = 'QUARANTINED')
                       )
                     ORDER BY mb.expiry_date ASC, m.name ASC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![branch_id, mode, today_str, near_cutoff], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Date(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Integer(row.get(4)?),
                            ReportCellDto::Money(row.get(5)?),
                            ReportCellDto::Money(row.get(6)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    match mode {
                        1 => "Expiring Batches",
                        2 => "Expired Batches",
                        3 => "Quarantined Batches",
                        _ => "Batch-Wise Stock & Valuation",
                    },
                    vec![
                        col("med", "Medicine", "TEXT"),
                        col("batch", "Batch #", "TEXT"),
                        col("exp", "Expiry", "DATE"),
                        col("st", "Status", "TEXT"),
                        col("qty", "On Hand", "INTEGER"),
                        col("cost", "Unit Cost", "MONEY"),
                        col("val", "Total Value", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "inventory_adjustments" => {
                let mut stmt = conn.prepare(
                    "SELECT sa.adjustment_no, substr(sa.created_at, 1, 10), m.name, mb.batch_number,
                            sa.quantity_delta, sa.reason_code, COALESCE(sa.notes, '—')
                     FROM stock_adjustments sa
                     JOIN medicines m ON m.id = sa.medicine_id
                     JOIN medicine_batches mb ON mb.id = sa.batch_id
                     WHERE (?1 IS NULL OR substr(sa.created_at, 1, 10) >= ?1)
                       AND (?2 IS NULL OR substr(sa.created_at, 1, 10) <= ?2)
                       AND (?3 IS NULL OR sa.branch_id = ?3)
                     ORDER BY sa.created_at DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Integer(row.get(4)?),
                            ReportCellDto::Text(row.get(5)?),
                            ReportCellDto::Text(row.get(6)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Stock Adjustments",
                    vec![
                        col("no", "Adjustment #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("med", "Medicine", "TEXT"),
                        col("batch", "Batch #", "TEXT"),
                        col("delta", "Delta", "INTEGER"),
                        col("code", "Reason", "TEXT"),
                        col("notes", "Notes", "TEXT"),
                    ],
                    r,
                    None,
                )
            }
            "inventory_movements" => {
                let mut stmt = conn.prepare(
                    "SELECT substr(sm.created_at, 1, 10), m.name, mb.batch_number, sm.movement_type,
                            sm.quantity_delta, sm.balance_after, sm.reason
                     FROM stock_movements sm
                     JOIN medicines m ON m.id = sm.medicine_id
                     JOIN medicine_batches mb ON mb.id = sm.batch_id
                     WHERE (?1 IS NULL OR substr(sm.created_at, 1, 10) >= ?1)
                       AND (?2 IS NULL OR substr(sm.created_at, 1, 10) <= ?2)
                       AND (?3 IS NULL OR sm.branch_id = ?3)
                     ORDER BY sm.created_at DESC, sm.rowid DESC LIMIT 500",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt, branch_id], |row| {
                        Ok(vec![
                            ReportCellDto::Date(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Integer(row.get(4)?),
                            ReportCellDto::Integer(row.get(5)?),
                            ReportCellDto::Text(row.get(6)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Stock Movement History",
                    vec![
                        col("dt", "Date", "DATE"),
                        col("med", "Medicine", "TEXT"),
                        col("batch", "Batch #", "TEXT"),
                        col("type", "Type", "TEXT"),
                        col("delta", "Delta", "INTEGER"),
                        col("bal", "Balance", "INTEGER"),
                        col("reason", "Reason", "TEXT"),
                    ],
                    r,
                    None,
                )
            }
            "inventory_transfers" => {
                let mut stmt = conn.prepare(
                    "SELECT st.transfer_no, substr(st.created_at, 1, 10), fb.name, tb.name, st.status
                     FROM stock_transfers st
                     JOIN branches fb ON fb.id = st.from_branch_id
                     JOIN branches tb ON tb.id = st.to_branch_id
                     ORDER BY st.created_at DESC",
                )?;
                let r = stmt
                    .query_map([], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Text(row.get(4)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Stock Transfer History",
                    vec![
                        col("no", "Transfer #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("from", "From Branch", "TEXT"),
                        col("to", "To Branch", "TEXT"),
                        col("st", "Status", "TEXT"),
                    ],
                    r,
                    None,
                )
            }
            "customers_balances" | "customers_credit" => {
                let mut stmt = conn.prepare(
                    "SELECT c.code, c.name, COALESCE(c.phone, '—'), c.credit_limit_minor,
                            COALESCE((
                                SELECT cl.balance_after_minor FROM customer_ledger cl
                                WHERE cl.customer_id = c.id ORDER BY cl.created_at DESC, cl.rowid DESC LIMIT 1
                            ), c.opening_balance_minor) AS bal
                     FROM customers c
                     WHERE c.is_walk_in = 0
                     ORDER BY bal DESC, c.name ASC",
                )?;
                let r = stmt
                    .query_map([], |row| {
                        let lim: i64 = row.get(3)?;
                        let bal: i64 = row.get(4)?;
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Money(lim),
                            ReportCellDto::Money(bal),
                            ReportCellDto::Money((lim - bal).max(0)),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Customer Balances & Credit Limits",
                    vec![
                        col("code", "Code", "TEXT"),
                        col("name", "Customer", "TEXT"),
                        col("ph", "Phone", "TEXT"),
                        col("lim", "Credit Limit", "MONEY"),
                        col("bal", "Outstanding", "MONEY"),
                        col("avail", "Available Credit", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "customers_payments" => {
                let mut stmt = conn.prepare(
                    "SELECT cp.payment_no, cp.payment_date, c.name, cp.payment_method, cp.amount_minor, cp.status
                     FROM customer_payments cp
                     JOIN customers c ON c.id = cp.customer_id
                     WHERE (?1 IS NULL OR cp.payment_date >= ?1)
                       AND (?2 IS NULL OR cp.payment_date <= ?2)
                     ORDER BY cp.payment_date DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Date(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Money(row.get(4)?),
                            ReportCellDto::Text(row.get(5)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Customer Payments",
                    vec![
                        col("no", "Payment #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("cust", "Customer", "TEXT"),
                        col("m", "Method", "TEXT"),
                        col("amt", "Amount", "MONEY"),
                        col("st", "Status", "TEXT"),
                    ],
                    r,
                    None,
                )
            }
            "suppliers_balances" => {
                let mut stmt = conn.prepare(
                    "SELECT s.code, s.name, COALESCE(s.phone, '—'),
                            COALESCE((
                                SELECT sl.balance_after_minor FROM supplier_ledger sl
                                WHERE sl.supplier_id = s.id ORDER BY sl.created_at DESC, sl.rowid DESC LIMIT 1
                            ), s.opening_balance_minor) AS bal
                     FROM suppliers s
                     ORDER BY bal DESC, s.name ASC",
                )?;
                let r = stmt
                    .query_map([], |row| {
                        Ok(vec![
                            ReportCellDto::Text(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Money(row.get(3)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Supplier Outstanding Balances",
                    vec![
                        col("code", "Code", "TEXT"),
                        col("name", "Supplier", "TEXT"),
                        col("ph", "Phone", "TEXT"),
                        col("bal", "Payable Balance", "MONEY"),
                    ],
                    r,
                    None,
                )
            }
            "prescriptions_register" | "prescriptions_pending" | "prescriptions_verified" | "prescriptions_partial" | "prescriptions_dispensed" | "prescriptions_expired" => {
                let st_filter = match key {
                    "prescriptions_pending" => Some("PENDING_REVIEW"),
                    "prescriptions_verified" => Some("VERIFIED"),
                    "prescriptions_partial" => Some("PARTIAL"),
                    "prescriptions_dispensed" => Some("DISPENSED"),
                    _ => None,
                };
                let exp_only = key == "prescriptions_expired";
                // Deliberately omit clinical dosage instructions from general register reports
                let mut stmt = conn.prepare(
                    "SELECT p.prescription_no, p.prescription_date, COALESCE(p.expiry_date, '—'),
                            p.prescriber_name, p.status,
                            (SELECT COUNT(*) FROM prescription_items pi WHERE pi.prescription_id = p.id)
                     FROM prescriptions p
                     WHERE (?1 IS NULL OR p.status = ?1)
                       AND (?2 = 0 OR (p.expiry_date IS NOT NULL AND p.expiry_date < ?3))
                       AND (?4 IS NULL OR p.prescription_date >= ?4)
                       AND (?5 IS NULL OR p.prescription_date <= ?5)
                     ORDER BY p.prescription_date DESC",
                )?;
                let r = stmt
                    .query_map(
                        rusqlite::params![st_filter, if exp_only { 1 } else { 0 }, today_str, df, dt],
                        |row| {
                            Ok(vec![
                                ReportCellDto::Text(row.get(0)?),
                                ReportCellDto::Date(row.get(1)?),
                                ReportCellDto::Date(row.get(2)?),
                                ReportCellDto::Text(row.get(3)?),
                                ReportCellDto::Text(row.get(4)?),
                                ReportCellDto::Integer(row.get(5)?),
                            ])
                        },
                    )?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Prescription Register",
                    vec![
                        col("rx", "Rx #", "TEXT"),
                        col("dt", "Date", "DATE"),
                        col("exp", "Expiry", "DATE"),
                        col("doc", "Prescriber", "TEXT"),
                        col("st", "Status", "TEXT"),
                        col("items", "Item Count", "INTEGER"),
                    ],
                    r,
                    None,
                )
            }
            "prescriptions_dispensings" => {
                let mut stmt = conn.prepare(
                    "SELECT substr(pd.dispensed_at, 1, 10), p.prescription_no, s.invoice_number,
                            m.name, mb.batch_number, pd.quantity
                     FROM prescription_dispensings pd
                     JOIN prescriptions p ON p.id = pd.prescription_id
                     JOIN sales s ON s.id = pd.sale_id
                     JOIN sale_items si ON si.id = pd.sale_item_id
                     JOIN medicines m ON m.id = si.medicine_id
                     JOIN medicine_batches mb ON mb.id = pd.batch_id
                     WHERE (?1 IS NULL OR substr(pd.dispensed_at, 1, 10) >= ?1)
                       AND (?2 IS NULL OR substr(pd.dispensed_at, 1, 10) <= ?2)
                     ORDER BY pd.dispensed_at DESC",
                )?;
                let r = stmt
                    .query_map(rusqlite::params![df, dt], |row| {
                        Ok(vec![
                            ReportCellDto::Date(row.get(0)?),
                            ReportCellDto::Text(row.get(1)?),
                            ReportCellDto::Text(row.get(2)?),
                            ReportCellDto::Text(row.get(3)?),
                            ReportCellDto::Text(row.get(4)?),
                            ReportCellDto::Integer(row.get(5)?),
                        ])
                    })?
                    .collect::<Result<Vec<_>, _>>()?;
                (
                    "Prescription Dispensing History",
                    vec![
                        col("dt", "Date", "DATE"),
                        col("rx", "Rx #", "TEXT"),
                        col("inv", "Invoice #", "TEXT"),
                        col("med", "Medicine", "TEXT"),
                        col("batch", "Batch #", "TEXT"),
                        col("qty", "Qty Dispensed", "INTEGER"),
                    ],
                    r,
                    None,
                )
            }
            _ => {
                return Err(CoreError::Validation(format!(
                    "Unsupported report key '{key}'."
                )));
            }
        }
    };

    if let Some(ref q) = search {
        rows.retain(|row| {
            row.iter().any(|cell| match cell {
                ReportCellDto::Text(s) | ReportCellDto::Date(s) => s.to_lowercase().contains(q),
                _ => false,
            })
        });
    }

    let total_rows = rows.len();
    let offset = query.offset.unwrap_or(0).max(0) as usize;
    let limit = query.limit.unwrap_or(500).clamp(1, 5000) as usize;
    let sliced = rows.into_iter().skip(offset).take(limit).collect();

    Ok(ReportResultDto {
        report_key: key.to_string(),
        title: title.to_string(),
        date_range,
        columns,
        rows: sliced,
        totals,
        total_rows,
    })
}

pub fn run_report(ctx: &AppContext, query: ReportQuery) -> CoreResult<ReportResultDto> {
    build_report(ctx, &query)
}

fn to_export_cell(c: &ReportCellDto) -> ExportCell {
    match c {
        ReportCellDto::Text(s) => ExportCell::Text(s.clone()),
        ReportCellDto::Money(m) => ExportCell::Money(*m),
        ReportCellDto::Integer(i) => ExportCell::Integer(*i),
        ReportCellDto::Date(d) => ExportCell::Date(d.clone()),
    }
}

pub fn export_report(
    ctx: &AppContext,
    mut query: ReportQuery,
    format: &str,
) -> CoreResult<ExportFileResultDto> {
    let key = query.report_key.trim().to_string();
    let user = check_report_permission(ctx, &key)?;
    if !user.has_permission("reports.export") && !user.has_permission("reports.view") {
        return Err(CoreError::PermissionDenied("reports.export".to_string()));
    }
    let fmt = format.trim().to_lowercase();
    if !matches!(fmt.as_str(), "csv" | "xlsx" | "pdf") {
        return Err(CoreError::Validation(
            "Export format must be csv, xlsx, or pdf.".to_string(),
        ));
    }

    // Export full filtered dataset (up to 5000 rows safely)
    query.offset = Some(0);
    query.limit = Some(5000);
    let report = build_report(ctx, &query)?;

    let (pharmacy_name, currency_symbol): (String, String) = {
        let conn = ctx.db.lock_conn()?;
        conn.query_row(
            "SELECT p.name, COALESCE(s.currency_symbol, 'Rs.')
             FROM pharmacies p LEFT JOIN pharmacy_settings s ON s.pharmacy_id = p.id
             WHERE p.is_active = 1 LIMIT 1",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .optional()?
        .unwrap_or_else(|| ("PharmaDesk".to_string(), "Rs.".to_string()))
    };

    let export_data = ReportExportData {
        title: report.title.clone(),
        pharmacy_name,
        currency_symbol,
        date_range: report.date_range.clone(),
        generated_at: Utc::now().format("%Y-%m-%d %H:%M UTC").to_string(),
        columns: report
            .columns
            .iter()
            .map(|c| ExportColumn {
                header: c.header.clone(),
                kind: match c.kind.as_str() {
                    "MONEY" => ExportColumnKind::Money,
                    "INTEGER" => ExportColumnKind::Integer,
                    "DATE" => ExportColumnKind::Date,
                    _ => ExportColumnKind::Text,
                },
            })
            .collect(),
        rows: report
            .rows
            .iter()
            .map(|r| r.iter().map(to_export_cell).collect())
            .collect(),
        totals: report
            .totals
            .as_ref()
            .map(|t| t.iter().map(to_export_cell).collect()),
    };

    let bytes = match fmt.as_str() {
        "csv" => render_csv(&export_data),
        "xlsx" => render_xlsx(&export_data),
        "pdf" => render_pdf(&export_data),
        _ => unreachable!(),
    };

    let path = write_export_file(&ctx.data_dir, &key, &fmt, &bytes)?;
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("export")
        .to_string();

    {
        let conn = ctx.db.lock_conn()?;
        record_audit(
            &conn,
            Some(&user.user_id),
            &user.username,
            "REPORT_EXPORTED",
            "reports",
            Some("report"),
            Some(&key),
            &format!("Exported {key} ({}) as {fmt}", report.rows.len()),
            Some(&json!({ "format": fmt, "rowCount": report.rows.len(), "fileName": file_name })),
        )?;
    }

    Ok(ExportFileResultDto {
        file_path: path.to_string_lossy().to_string(),
        file_name,
        format: fmt,
        row_count: report.rows.len(),
        bytes,
    })
}

pub fn get_accounting_reconciliation(ctx: &AppContext) -> CoreResult<AccountingReconciliationDto> {
    ctx.session.require_any_permission(&[
        "reports.accounting.view",
        "accounting.reports.view",
        "accounting.view",
        "reports.view",
    ])?;

    let tb = get_trial_balance(ctx, None, None)?;
    let bs = get_balance_sheet(ctx, None)?;
    let ar = get_ar_aging(ctx, None)?;
    let ap = get_ap_summary(ctx)?;

    let conn = ctx.db.lock_conn()?;
    let (inv_stock_minor, inv_gl_minor, cash_open): (i64, i64, i64) = conn.query_row(
        "SELECT
            COALESCE((
                SELECT SUM(bi.quantity_on_hand * mb.purchase_cost_minor)
                FROM batch_inventory bi
                JOIN medicine_batches mb ON mb.id = bi.batch_id
                WHERE bi.quantity_on_hand > 0 AND mb.status IN ('ACTIVE', 'QUARANTINED')
            ), 0),
            COALESCE((
                SELECT SUM(CASE WHEN entry_type='DEBIT' THEN amount_minor ELSE -amount_minor END)
                FROM financial_transactions WHERE account_id = 'acct-inv'
            ), 0),
            (SELECT COUNT(*) FROM cash_sessions WHERE status = 'OPEN')",
        [],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
    )?;

    Ok(AccountingReconciliationDto {
        trial_balance_reconciles: tb.reconciles,
        balance_sheet_balances: bs.equation_balances,
        ar_reconciles: ar.reconciles_with_gl,
        ar_ledger_minor: ar.total_outstanding_minor,
        ar_gl_minor: ar.gl_ar_balance_minor,
        ap_reconciles: ap.reconciles_with_gl,
        ap_ledger_minor: ap.total_payable_minor,
        ap_gl_minor: ap.gl_ap_balance_minor,
        inventory_stock_minor: inv_stock_minor,
        inventory_gl_minor: inv_gl_minor,
        inventory_variance_minor: inv_stock_minor - inv_gl_minor,
        cash_sessions_open_count: cash_open,
        source_of_truth_note: "financial_transactions is the single GL source of truth; posted journal_entries write into financial_transactions without double-counting. Operational AR/AP reconcile to acct-ar (1100) and acct-ap (2010)."
            .to_string(),
    })
}
