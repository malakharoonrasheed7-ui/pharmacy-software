use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::commands::pos::business_today_and_warning;
use crate::error::CoreResult;
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardFilter {
    pub date_from: Option<String>,
    pub date_to: Option<String>,
    pub branch_id: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardAlert {
    pub code: String,
    pub severity: String, // INFO | WARN | CRITICAL
    pub title: String,
    pub message: String,
    pub count: i64,
    pub target_section: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardActivityItem {
    pub kind: String, // SALE | PURCHASE | CUSTOMER_PAYMENT | SUPPLIER_PAYMENT | RETURN | EXPENSE
    pub reference: String,
    pub date: String,
    pub party: String,
    pub amount_minor: i64,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DailySalesPoint {
    pub date: String,
    pub net_sales_minor: i64,
    pub sale_count: i64,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DashboardSummaryDto {
    pub date_from: String,
    pub date_to: String,
    pub branch_id: Option<String>,
    pub gross_sales_minor: i64,
    pub returns_minor: i64,
    pub net_sales_minor: i64,
    pub sale_count: i64,
    pub purchase_value_minor: i64,
    pub gross_profit_minor: Option<i64>,
    pub inventory_valuation_minor: Option<i64>,
    pub total_medicines: i64,
    pub low_stock_count: i64,
    pub expired_batch_count: i64,
    pub near_expiry_batch_count: i64,
    pub outstanding_ar_minor: Option<i64>,
    pub outstanding_ap_minor: Option<i64>,
    pub cash_collections_minor: i64,
    pub refunds_minor: i64,
    pub daily_trend: Vec<DailySalesPoint>,
    pub alerts: Vec<DashboardAlert>,
    pub recent_activity: Vec<DashboardActivityItem>,
}

pub fn get_dashboard_summary(
    ctx: &AppContext,
    filter: Option<DashboardFilter>,
) -> CoreResult<DashboardSummaryDto> {
    let user = ctx.session.require_permission("dashboard.view")?;
    let f = filter.unwrap_or_default();
    let branch_id = clean_opt(f.branch_id.as_deref());

    let can_inv = user.has_permission("inventory.view") || user.has_permission("reports.inventory.view");
    let can_pur = user.has_permission("purchase.view")
        || user.has_permission("supplier.view")
        || user.has_permission("reports.purchase.view");
    let can_cust = user.has_permission("customer.view")
        || user.has_permission("customer.manage")
        || user.has_permission("reports.customer.view");
    let can_acct = user.has_permission("accounting.view")
        || user.has_permission("accounting.reports.view")
        || user.has_permission("reports.accounting.view");
    let can_pos = user.has_permission("pos.sale.view")
        || user.has_permission("pos.sale.create")
        || user.has_permission("reports.sales.view");

    let conn = ctx.db.lock_conn()?;
    let (today, warning_days) = business_today_and_warning(&conn);
    let today_str = today.format("%Y-%m-%d").to_string();
    let near_cutoff = (today + chrono::Duration::days(warning_days))
        .format("%Y-%m-%d")
        .to_string();
    let df = clean_opt(f.date_from.as_deref()).unwrap_or_else(|| today_str.clone());
    let dt = clean_opt(f.date_to.as_deref()).unwrap_or_else(|| today_str.clone());

    // 1. Sales, Returns, Cash Collections & Actual Batch Cost Gross Profit
    let (gross_sales_minor, sale_count, sales_ex_tax, sales_cogs): (i64, i64, i64, i64) = conn
        .query_row(
            "SELECT
                COALESCE(SUM(total_minor), 0),
                COUNT(*),
                COALESCE(SUM(total_minor - tax_minor), 0),
                COALESCE(SUM(total_cost_minor), 0)
             FROM sales
             WHERE status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
               AND sale_date >= ?1 AND sale_date <= ?2
               AND (?3 IS NULL OR branch_id = ?3)",
            rusqlite::params![df, dt, branch_id],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

    let (returns_minor, return_cogs): (i64, i64) = conn.query_row(
        "SELECT
            COALESCE(SUM(sr.total_refund_minor), 0),
            COALESCE((
                SELECT SUM(sri.quantity * sri.unit_cost_minor)
                FROM sales_return_items sri
                JOIN sales_returns sr2 ON sr2.id = sri.sales_return_id
                WHERE sr2.status = 'POSTED'
                  AND sr2.return_date >= ?1 AND sr2.return_date <= ?2
                  AND (?3 IS NULL OR sr2.branch_id = ?3)
            ), 0)
         FROM sales_returns sr
         WHERE sr.status = 'POSTED'
           AND sr.return_date >= ?1 AND sr.return_date <= ?2
           AND (?3 IS NULL OR sr.branch_id = ?3)",
        rusqlite::params![df, dt, branch_id],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;

    let net_sales_minor = gross_sales_minor - returns_minor;
    let gross_profit_minor = if can_acct || can_pur || user.has_permission("reports.sales.view") {
        Some((sales_ex_tax - returns_minor) - (sales_cogs - return_cogs))
    } else {
        None
    };

    // Cash collections (POS net cash + AR cash collections)
    let pos_cash_tendered: i64 = conn.query_row(
        "SELECT COALESCE(SUM(sp.amount_minor), 0)
         FROM sale_payments sp
         JOIN sales s ON s.id = sp.sale_id
         WHERE s.status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
           AND sp.payment_method = 'CASH' AND sp.status = 'POSTED'
           AND s.sale_date >= ?1 AND s.sale_date <= ?2
           AND (?3 IS NULL OR s.branch_id = ?3)",
        rusqlite::params![df, dt, branch_id],
        |r| r.get(0),
    )?;
    let pos_change: i64 = conn.query_row(
        "SELECT COALESCE(SUM(change_minor), 0)
         FROM sales
         WHERE status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
           AND sale_date >= ?1 AND sale_date <= ?2
           AND (?3 IS NULL OR branch_id = ?3)",
        rusqlite::params![df, dt, branch_id],
        |r| r.get(0),
    )?;
    let ar_cash: i64 = conn.query_row(
        "SELECT COALESCE(SUM(amount_minor), 0)
         FROM customer_payments
         WHERE payment_method = 'CASH' AND status = 'POSTED'
           AND payment_date >= ?1 AND payment_date <= ?2
           AND (?3 IS NULL OR branch_id = ?3)",
        rusqlite::params![df, dt, branch_id],
        |r| r.get(0),
    )?;
    let cash_collections_minor = (pos_cash_tendered - pos_change) + ar_cash;

    // 2. Purchases
    let purchase_value_minor: i64 = if can_pur {
        conn.query_row(
            "SELECT COALESCE(SUM(total_minor), 0)
             FROM goods_receipts
             WHERE status = 'POSTED'
               AND received_date >= ?1 AND received_date <= ?2
               AND (?3 IS NULL OR branch_id = ?3)",
            rusqlite::params![df, dt, branch_id],
            |r| r.get(0),
        )?
    } else {
        0
    };

    // 3. Inventory Valuation, Medicines, Low Stock, Expiry
    let default_low_threshold: i64 = conn
        .query_row(
            "SELECT COALESCE(low_stock_threshold, 10) FROM pharmacy_settings LIMIT 1",
            [],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(10);

    let total_medicines: i64 = conn.query_row(
        "SELECT COUNT(*) FROM medicines WHERE is_active = 1",
        [],
        |r| r.get(0),
    )?;

    let inventory_valuation_minor: Option<i64> = if can_inv || can_acct {
        Some(conn.query_row(
            "SELECT COALESCE(SUM(bi.quantity_on_hand * mb.purchase_cost_minor), 0)
             FROM batch_inventory bi
             JOIN medicine_batches mb ON mb.id = bi.batch_id
             WHERE bi.quantity_on_hand > 0
               AND mb.status = 'ACTIVE'
               AND mb.expiry_date >= ?1
               AND (?2 IS NULL OR bi.branch_id = ?2)",
            rusqlite::params![today_str, branch_id],
            |r| r.get(0),
        )?)
    } else {
        None
    };

    let low_stock_count: i64 = conn.query_row(
        "SELECT COUNT(*) FROM (
            SELECT m.id,
                   CASE WHEN m.reorder_level > 0 THEN m.reorder_level ELSE ?2 END AS threshold,
                   COALESCE(SUM(CASE
                       WHEN mb.status = 'ACTIVE' AND mb.expiry_date >= ?1 AND (?3 IS NULL OR bi.branch_id = ?3)
                       THEN MAX(0, bi.quantity_on_hand - bi.reserved_quantity)
                       ELSE 0
                   END), 0) AS sellable_qty
            FROM medicines m
            LEFT JOIN medicine_batches mb ON mb.medicine_id = m.id
            LEFT JOIN batch_inventory bi ON bi.batch_id = mb.id
            WHERE m.is_active = 1
            GROUP BY m.id
            HAVING sellable_qty <= threshold
        )",
        rusqlite::params![today_str, default_low_threshold, branch_id],
        |r| r.get(0),
    )?;

    let (expired_batch_count, near_expiry_batch_count, quarantined_count, negative_stock_count): (
        i64,
        i64,
        i64,
        i64,
    ) = conn.query_row(
        "SELECT
            COALESCE(SUM(CASE WHEN bi.quantity_on_hand > 0 AND mb.status IN ('ACTIVE','EXPIRED') AND mb.expiry_date < ?1 THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN bi.quantity_on_hand > 0 AND mb.status = 'ACTIVE' AND mb.expiry_date >= ?1 AND mb.expiry_date <= ?2 THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN bi.quantity_on_hand > 0 AND mb.status = 'QUARANTINED' THEN 1 ELSE 0 END), 0),
            COALESCE(SUM(CASE WHEN bi.quantity_on_hand < 0 THEN 1 ELSE 0 END), 0)
         FROM batch_inventory bi
         JOIN medicine_batches mb ON mb.id = bi.batch_id
         WHERE (?3 IS NULL OR bi.branch_id = ?3)",
        rusqlite::params![today_str, near_cutoff, branch_id],
        |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
    )?;

    // 4. AR & AP Summaries (permission-filtered)
    let outstanding_ar_minor: Option<i64> = if can_cust || can_acct {
        Some(conn.query_row(
            "SELECT COALESCE(SUM(bal), 0) FROM (
                SELECT COALESCE((
                    SELECT cl.balance_after_minor FROM customer_ledger cl
                    WHERE cl.customer_id = c.id ORDER BY cl.created_at DESC, cl.rowid DESC LIMIT 1
                ), c.opening_balance_minor) AS bal
                FROM customers c WHERE c.is_walk_in = 0
            )",
            [],
            |r| r.get(0),
        )?)
    } else {
        None
    };

    let outstanding_ap_minor: Option<i64> = if can_pur || can_acct {
        Some(conn.query_row(
            "SELECT COALESCE(SUM(bal), 0) FROM (
                SELECT COALESCE((
                    SELECT sl.balance_after_minor FROM supplier_ledger sl
                    WHERE sl.supplier_id = s.id ORDER BY sl.created_at DESC, sl.rowid DESC LIMIT 1
                ), s.opening_balance_minor) AS bal
                FROM suppliers s
            )",
            [],
            |r| r.get(0),
        )?)
    } else {
        None
    };

    // 5. Daily Sales Trend
    let trend_from = if df == dt {
        (today - chrono::Duration::days(6))
            .format("%Y-%m-%d")
            .to_string()
    } else {
        df.clone()
    };
    let mut trend_stmt = conn.prepare(
        "SELECT sale_date, COALESCE(SUM(total_minor), 0), COUNT(*)
         FROM sales
         WHERE status IN ('COMPLETED', 'PARTIAL_RETURN', 'RETURNED')
           AND sale_date >= ?1 AND sale_date <= ?2
           AND (?3 IS NULL OR branch_id = ?3)
         GROUP BY sale_date
         ORDER BY sale_date ASC
         LIMIT 31",
    )?;
    let daily_trend = trend_stmt
        .query_map(rusqlite::params![trend_from, dt, branch_id], |r| {
            Ok(DailySalesPoint {
                date: r.get(0)?,
                net_sales_minor: r.get(1)?,
                sale_count: r.get(2)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    // 6. Actionable Alerts
    let mut alerts = Vec::new();
    if low_stock_count > 0 {
        alerts.push(DashboardAlert {
            code: "LOW_STOCK".to_string(),
            severity: "WARN".to_string(),
            title: "Low Stock Medicines".to_string(),
            message: format!("{low_stock_count} active medicine(s) at or below reorder threshold."),
            count: low_stock_count,
            target_section: can_inv.then(|| "inventory".to_string()),
        });
    }
    if near_expiry_batch_count > 0 {
        alerts.push(DashboardAlert {
            code: "NEAR_EXPIRY".to_string(),
            severity: "WARN".to_string(),
            title: "Expiring Batches".to_string(),
            message: format!("{near_expiry_batch_count} batch(es) expiring within {warning_days} days."),
            count: near_expiry_batch_count,
            target_section: can_inv.then(|| "expiry".to_string()),
        });
    }
    if expired_batch_count > 0 {
        alerts.push(DashboardAlert {
            code: "EXPIRED_STOCK".to_string(),
            severity: "CRITICAL".to_string(),
            title: "Expired Batches".to_string(),
            message: format!("{expired_batch_count} expired batch(es) still carry stock and need write-off."),
            count: expired_batch_count,
            target_section: can_inv.then(|| "expiry".to_string()),
        });
    }
    if quarantined_count > 0 {
        alerts.push(DashboardAlert {
            code: "QUARANTINED_STOCK".to_string(),
            severity: "INFO".to_string(),
            title: "Quarantined Stock".to_string(),
            message: format!("{quarantined_count} batch(es) currently quarantined."),
            count: quarantined_count,
            target_section: can_inv.then(|| "expiry".to_string()),
        });
    }
    if negative_stock_count > 0 {
        alerts.push(DashboardAlert {
            code: "NEGATIVE_STOCK".to_string(),
            severity: "CRITICAL".to_string(),
            title: "Inventory Discrepancy".to_string(),
            message: format!("{negative_stock_count} batch(es) show negative stock."),
            count: negative_stock_count,
            target_section: can_inv.then(|| "inventory".to_string()),
        });
    }
    if can_cust {
        let unpaid_cust: i64 = conn.query_row(
            "SELECT COUNT(*) FROM (
                SELECT COALESCE((
                    SELECT cl.balance_after_minor FROM customer_ledger cl
                    WHERE cl.customer_id = c.id ORDER BY cl.created_at DESC, cl.rowid DESC LIMIT 1
                ), c.opening_balance_minor) AS bal
                FROM customers c WHERE c.is_walk_in = 0
            ) WHERE bal > 0",
            [],
            |r| r.get(0),
        )?;
        if unpaid_cust > 0 {
            alerts.push(DashboardAlert {
                code: "UNPAID_CUSTOMERS".to_string(),
                severity: "INFO".to_string(),
                title: "Customer Receivables".to_string(),
                message: format!("{unpaid_cust} customer account(s) carry an outstanding balance."),
                count: unpaid_cust,
                target_section: Some("customers".to_string()),
            });
        }
    }
    if can_pur {
        let overdue_sup: i64 = conn.query_row(
            "SELECT COUNT(*) FROM purchase_invoices
             WHERE status != 'PAID' AND balance_due_minor > 0
               AND due_date IS NOT NULL AND due_date < ?1",
            rusqlite::params![today_str],
            |r| r.get(0),
        )?;
        if overdue_sup > 0 {
            alerts.push(DashboardAlert {
                code: "OVERDUE_SUPPLIER_INVOICES".to_string(),
                severity: "WARN".to_string(),
                title: "Overdue Supplier Invoices".to_string(),
                message: format!("{overdue_sup} supplier invoice(s) past due date."),
                count: overdue_sup,
                target_section: Some("purchases".to_string()),
            });
        }
    }
    let open_sessions: i64 = conn.query_row(
        "SELECT COUNT(*) FROM cash_sessions WHERE status = 'OPEN'",
        [],
        |r| r.get(0),
    )?;
    if open_sessions > 0 {
        alerts.push(DashboardAlert {
            code: "OPEN_CASH_SESSIONS".to_string(),
            severity: "INFO".to_string(),
            title: "Open Cash Register Session".to_string(),
            message: format!("{open_sessions} cash drawer session(s) currently open."),
            count: open_sessions,
            target_section: can_pos.then(|| "pos".to_string()),
        });
    }
    if can_acct {
        let (tot_dr, tot_cr): (i64, i64) = conn.query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN entry_type='DEBIT' THEN amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN entry_type='CREDIT' THEN amount_minor ELSE 0 END), 0)
             FROM financial_transactions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;
        if tot_dr != tot_cr {
            alerts.push(DashboardAlert {
                code: "GL_UNBALANCED".to_string(),
                severity: "CRITICAL".to_string(),
                title: "Accounting Reconciliation Warning".to_string(),
                message: format!("GL debits ({tot_dr}) differ from credits ({tot_cr})."),
                count: 1,
                target_section: Some("accounting".to_string()),
            });
        }
    }
    let quick_check: String = conn
        .query_row("PRAGMA quick_check", [], |r| r.get(0))
        .unwrap_or_else(|_| "error".to_string());
    if quick_check.to_lowercase() != "ok" {
        alerts.push(DashboardAlert {
            code: "DB_INTEGRITY".to_string(),
            severity: "CRITICAL".to_string(),
            title: "Database Integrity Warning".to_string(),
            message: format!("PRAGMA quick_check returned: {quick_check}"),
            count: 1,
            target_section: None,
        });
    }

    // 7. Recent Activity (permission-filtered, no clinical prescription details)
    let mut recent_activity = Vec::new();
    if can_pos {
        let mut s_stmt = conn.prepare(
            "SELECT invoice_number, sale_date, COALESCE(customer_name_snapshot, 'Walk-in'), total_minor, status
             FROM sales WHERE status != 'HELD'
             ORDER BY created_at DESC LIMIT 5",
        )?;
        for row in s_stmt.query_map([], |r| {
            Ok(DashboardActivityItem {
                kind: "SALE".to_string(),
                reference: r.get(0)?,
                date: r.get(1)?,
                party: r.get(2)?,
                amount_minor: r.get(3)?,
                status: r.get(4)?,
            })
        })? {
            recent_activity.push(row?);
        }

        let mut sr_stmt = conn.prepare(
            "SELECT return_number, return_date, refund_method, total_refund_minor, status
             FROM sales_returns ORDER BY created_at DESC LIMIT 3",
        )?;
        for row in sr_stmt.query_map([], |r| {
            Ok(DashboardActivityItem {
                kind: "RETURN".to_string(),
                reference: r.get(0)?,
                date: r.get(1)?,
                party: r.get(2)?,
                amount_minor: r.get(3)?,
                status: r.get(4)?,
            })
        })? {
            recent_activity.push(row?);
        }
    }
    if can_pur {
        let mut g_stmt = conn.prepare(
            "SELECT gr.grn_number, gr.received_date, s.name, gr.total_minor, gr.status
             FROM goods_receipts gr JOIN suppliers s ON s.id = gr.supplier_id
             ORDER BY gr.created_at DESC LIMIT 4",
        )?;
        for row in g_stmt.query_map([], |r| {
            Ok(DashboardActivityItem {
                kind: "PURCHASE".to_string(),
                reference: r.get(0)?,
                date: r.get(1)?,
                party: r.get(2)?,
                amount_minor: r.get(3)?,
                status: r.get(4)?,
            })
        })? {
            recent_activity.push(row?);
        }
    }
    if can_cust {
        let mut cp_stmt = conn.prepare(
            "SELECT cp.payment_no, cp.payment_date, c.name, cp.amount_minor, cp.status
             FROM customer_payments cp JOIN customers c ON c.id = cp.customer_id
             ORDER BY cp.created_at DESC LIMIT 3",
        )?;
        for row in cp_stmt.query_map([], |r| {
            Ok(DashboardActivityItem {
                kind: "CUSTOMER_PAYMENT".to_string(),
                reference: r.get(0)?,
                date: r.get(1)?,
                party: r.get(2)?,
                amount_minor: r.get(3)?,
                status: r.get(4)?,
            })
        })? {
            recent_activity.push(row?);
        }
    }
    if can_acct {
        let mut e_stmt = conn.prepare(
            "SELECT e.expense_no, e.expense_date, ec.name, e.amount_minor, e.status
             FROM expenses e JOIN expense_categories ec ON ec.id = e.category_id
             ORDER BY e.created_at DESC LIMIT 3",
        )?;
        for row in e_stmt.query_map([], |r| {
            Ok(DashboardActivityItem {
                kind: "EXPENSE".to_string(),
                reference: r.get(0)?,
                date: r.get(1)?,
                party: r.get(2)?,
                amount_minor: r.get(3)?,
                status: r.get(4)?,
            })
        })? {
            recent_activity.push(row?);
        }
    }
    recent_activity.sort_by(|a, b| b.date.cmp(&a.date));
    recent_activity.truncate(12);

    let _ = Utc::now();
    Ok(DashboardSummaryDto {
        date_from: df,
        date_to: dt,
        branch_id,
        gross_sales_minor,
        returns_minor,
        net_sales_minor,
        sale_count,
        purchase_value_minor,
        gross_profit_minor,
        inventory_valuation_minor,
        total_medicines,
        low_stock_count,
        expired_batch_count,
        near_expiry_batch_count,
        outstanding_ar_minor,
        outstanding_ap_minor,
        cash_collections_minor,
        refunds_minor: returns_minor,
        daily_trend,
        alerts,
        recent_activity,
    })
}
