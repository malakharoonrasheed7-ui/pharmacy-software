use chrono::Local;
use lettre::message::header::ContentType;
use lettre::message::{Attachment, MultiPart, SinglePart};
use lettre::transport::smtp::authentication::Credentials;
use lettre::{Message, SmtpTransport, Transport};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyEmailSettingsDto {
    pub enabled: bool,
    pub recipient_email: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
    pub last_sent_date: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveDailyEmailSettingsInput {
    pub enabled: bool,
    pub recipient_email: String,
    pub smtp_host: String,
    pub smtp_port: u16,
    pub smtp_username: String,
    pub smtp_password: String,
}

fn get_setting(conn: &rusqlite::Connection, key: &str) -> CoreResult<Option<String>> {
    conn.query_row(
        "SELECT value_json FROM app_settings WHERE key = ?1",
        rusqlite::params![key],
        |r| r.get(0),
    )
    .optional()
    .map_err(Into::into)
}

fn set_setting(conn: &rusqlite::Connection, key: &str, val: &str) -> CoreResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO app_settings (key, value_json, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
        rusqlite::params![key, val, now],
    )?;
    Ok(())
}

pub fn get_daily_email_settings(ctx: &AppContext) -> CoreResult<DailyEmailSettingsDto> {
    ctx.session
        .require_any_permission(&["settings.view", "settings.manage", "pos.sale.view"])?;
    let conn = ctx.db.lock_conn()?;
    Ok(DailyEmailSettingsDto {
        enabled: get_setting(&conn, "daily_email_enabled")?.as_deref() == Some("true"),
        recipient_email: get_setting(&conn, "daily_email_recipient")?.unwrap_or_default(),
        smtp_host: get_setting(&conn, "daily_email_smtp_host")?.unwrap_or_else(|| "smtp.gmail.com".to_string()),
        smtp_port: get_setting(&conn, "daily_email_smtp_port")?
            .and_then(|s| s.parse::<u16>().ok())
            .unwrap_or(587),
        smtp_username: get_setting(&conn, "daily_email_smtp_user")?.unwrap_or_default(),
        smtp_password: get_setting(&conn, "daily_email_smtp_pass")?.unwrap_or_default(),
        last_sent_date: get_setting(&conn, "daily_email_last_sent_date")?,
    })
}

pub fn save_daily_email_settings(
    ctx: &AppContext,
    input: SaveDailyEmailSettingsInput,
) -> CoreResult<DailyEmailSettingsDto> {
    ctx.session.require_any_permission(&["settings.manage"])?;
    let conn = ctx.db.lock_conn()?;
    set_setting(
        &conn,
        "daily_email_enabled",
        if input.enabled { "true" } else { "false" },
    )?;
    set_setting(&conn, "daily_email_recipient", input.recipient_email.trim())?;
    set_setting(&conn, "daily_email_smtp_host", input.smtp_host.trim())?;
    set_setting(&conn, "daily_email_smtp_port", &input.smtp_port.to_string())?;
    set_setting(&conn, "daily_email_smtp_user", input.smtp_username.trim())?;
    set_setting(&conn, "daily_email_smtp_pass", input.smtp_password.trim())?;
    drop(conn);
    get_daily_email_settings(ctx)
}

pub fn send_daily_sales_email(ctx: &AppContext, target_date: Option<String>) -> CoreResult<String> {
    ctx.session
        .require_any_permission(&["settings.manage", "pos.sale.view", "pos.cash_session.close"])?;
    let settings = get_daily_email_settings(ctx)?;
    if settings.recipient_email.is_empty()
        || settings.smtp_host.is_empty()
        || settings.smtp_username.is_empty()
        || settings.smtp_password.is_empty()
    {
        return Err(CoreError::Validation(
            "Please configure Recipient Email, SMTP Host, Username, and App Password first.".to_string(),
        ));
    }

    let date_str = target_date.unwrap_or_else(|| Local::now().format("%Y-%m-%d").to_string());
    let like_date = format!("{date_str}%");

    let (
        pharmacy_name,
        currency_sym,
        bill_count,
        total_minor,
        cash_minor,
        card_minor,
        return_minor,
        top_items,
        rem_med_count,
        rem_units,
        rem_cost_minor,
        rem_sell_minor,
    ) = {
        let conn = ctx.db.lock_conn()?;
        let (pname, sym): (String, String) = conn
            .query_row(
                "SELECT name, COALESCE(currency_symbol, 'Rs.') FROM pharmacies LIMIT 1",
                [],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap_or_else(|_| ("PharmaDesk Pharmacy".to_string(), "Rs.".to_string()));

        let (cnt, tot): (i64, i64) = conn.query_row(
            "SELECT COUNT(*), COALESCE(SUM(total_minor), 0)
             FROM sales
             WHERE sale_date LIKE ?1 AND status != 'VOIDED'",
            rusqlite::params![like_date],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        let cash: i64 = conn.query_row(
            "SELECT COALESCE(SUM(sp.amount_minor), 0)
             FROM sale_payments sp
             JOIN sales s ON s.id = sp.sale_id
             WHERE s.sale_date LIKE ?1 AND s.status != 'VOIDED' AND sp.payment_method = 'CASH'",
            rusqlite::params![like_date],
            |r| r.get(0),
        )?;

        let card: i64 = conn.query_row(
            "SELECT COALESCE(SUM(sp.amount_minor), 0)
             FROM sale_payments sp
             JOIN sales s ON s.id = sp.sale_id
             WHERE s.sale_date LIKE ?1 AND s.status != 'VOIDED' AND sp.payment_method != 'CASH'",
            rusqlite::params![like_date],
            |r| r.get(0),
        )?;

        let ret: i64 = conn.query_row(
            "SELECT COALESCE(SUM(total_refund_minor), 0)
             FROM sales_returns
             WHERE return_date LIKE ?1",
            rusqlite::params![like_date],
            |r| r.get(0),
        )?;

        let mut stmt = conn.prepare(
            "SELECT m.name, SUM(si.quantity) as qty, SUM(si.line_total_minor) as amt
             FROM sale_items si
             JOIN sales s ON s.id = si.sale_id
             JOIN medicines m ON m.id = si.medicine_id
             WHERE s.sale_date LIKE ?1 AND s.status != 'VOIDED'
             GROUP BY si.medicine_id
             ORDER BY amt DESC",
        )?;
        let items: Vec<(String, i64, i64)> = stmt
            .query_map(rusqlite::params![like_date], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        let (rmed, runits, rcost, rsell): (i64, i64, i64, i64) = conn.query_row(
            "SELECT
                COUNT(DISTINCT mb.medicine_id),
                COALESCE(SUM(bi.quantity_on_hand - bi.reserved_quantity), 0),
                COALESCE(SUM((bi.quantity_on_hand - bi.reserved_quantity) * mb.purchase_cost_minor), 0),
                COALESCE(SUM((bi.quantity_on_hand - bi.reserved_quantity) * mb.selling_price_minor), 0)
             FROM batch_inventory bi
             JOIN medicine_batches mb ON mb.id = bi.batch_id
             WHERE mb.status = 'ACTIVE' AND (bi.quantity_on_hand - bi.reserved_quantity) > 0",
            [],
            |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
        )?;

        (pname, sym, cnt, tot, cash, card, ret, items, rmed, runits, rcost, rsell)
    };

    let fmt = |m: i64| format!("{currency_sym} {:.2}", m as f64 / 100.0);
    let mut body = format!(
        "{pharmacy_name} — Daily Sales & Stock Report ({date_str})\n\
         ================================================\n\
         TODAY'S SALES:\n\
         Total Bills:        {bill_count}\n\
         Gross Sales:        {}\n\
         Cash Collected:     {}\n\
         Card/Bank/Credit:   {}\n\
         Returns / Refunds:  {}\n\
         Net Sales:          {}\n\n\
         REMAINING INVENTORY STOCK (After Today's Sales):\n\
         Medicines in Stock: {rem_med_count} ({rem_units} units)\n\
         Total Purchase Cost:{}\n\
         Total Selling Value:{}\n\
         Expected Profit:    {}\n\n\
         All Medicines Sold Today:\n\
         ------------------------------------------------\n",
        fmt(total_minor),
        fmt(cash_minor),
        fmt(card_minor),
        fmt(return_minor),
        fmt(total_minor - return_minor),
        fmt(rem_cost_minor),
        fmt(rem_sell_minor),
        fmt(rem_sell_minor - rem_cost_minor),
    );
    if top_items.is_empty() {
        body.push_str("No medicines sold on this date.\n");
    } else {
        for (idx, (mname, qty, amt)) in top_items.iter().enumerate() {
            body.push_str(&format!("{}. {} (Qty: {}) — {}\n", idx + 1, mname, qty, fmt(*amt)));
        }
    }

    let pdf_bytes = build_daily_sales_pdf(
        &pharmacy_name,
        &date_str,
        bill_count,
        &fmt(total_minor),
        &fmt(cash_minor),
        &fmt(card_minor),
        &fmt(return_minor),
        &fmt(total_minor - return_minor),
        rem_med_count,
        rem_units,
        &fmt(rem_cost_minor),
        &fmt(rem_sell_minor),
        &fmt(rem_sell_minor - rem_cost_minor),
        &top_items,
        &fmt,
    );

    let pdf_filename = format!("Daily_Sales_Report_{date_str}.pdf");
    let pdf_content_type: ContentType = "application/pdf"
        .parse()
        .map_err(|e| CoreError::Internal(format!("Invalid content type: {e}")))?;
    let attachment = Attachment::new(pdf_filename).body(pdf_bytes, pdf_content_type);

    let email = Message::builder()
        .from(
            settings
                .smtp_username
                .parse()
                .map_err(|e| CoreError::Validation(format!("Invalid sender email: {e}")))?,
        )
        .to(settings
            .recipient_email
            .parse()
            .map_err(|e| CoreError::Validation(format!("Invalid recipient email: {e}")))?)
        .subject(format!("{pharmacy_name} — Daily Sales Report ({date_str})"))
        .multipart(
            MultiPart::mixed()
                .singlepart(SinglePart::plain(body))
                .singlepart(attachment),
        )
        .map_err(|e| CoreError::Internal(format!("Failed building email: {e}")))?;

    let creds = Credentials::new(
        settings.smtp_username.clone(),
        settings.smtp_password.replace(' ', ""),
    );
    let mailer = SmtpTransport::starttls_relay(&settings.smtp_host)
        .map_err(|e| CoreError::Internal(format!("SMTP relay error: {e}")))?
        .port(settings.smtp_port)
        .credentials(creds)
        .build();

    mailer
        .send(&email)
        .map_err(|e| CoreError::Internal(format!("Failed sending email: {e}")))?;

    let conn = ctx.db.lock_conn()?;
    set_setting(&conn, "daily_email_last_sent_date", &date_str)?;

    Ok(format!("Daily sales report for {date_str} sent to {}", settings.recipient_email))
}

pub fn auto_send_daily_email_if_due(ctx: &AppContext) -> CoreResult<Option<String>> {
    let settings = get_daily_email_settings(ctx)?;
    if !settings.enabled {
        return Ok(None);
    }
    let today = Local::now().format("%Y-%m-%d").to_string();
    if settings.last_sent_date.as_deref() == Some(today.as_str()) {
        return Ok(None);
    }
    let msg = send_daily_sales_email(ctx, Some(today))?;
    Ok(Some(msg))
}

fn pdf_escape(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '\\' => "\\\\".to_string(),
            '(' => "\\(".to_string(),
            ')' => "\\)".to_string(),
            c if c.is_ascii() && !c.is_control() => c.to_string(),
            _ => " ".to_string(),
        })
        .collect()
}

#[allow(clippy::too_many_arguments)]
fn build_daily_sales_pdf<F: Fn(i64) -> String>(
    pharmacy_name: &str,
    date_str: &str,
    bill_count: i64,
    gross_str: &str,
    cash_str: &str,
    card_str: &str,
    return_str: &str,
    net_str: &str,
    rem_med_count: i64,
    rem_units: i64,
    rem_cost_str: &str,
    rem_sell_str: &str,
    rem_profit_str: &str,
    items: &[(String, i64, i64)],
    fmt: &F,
) -> Vec<u8> {
    let mut lines: Vec<(bool, String)> = vec![
        (true, format!("{pharmacy_name} - Daily Sales & Stock Report ({date_str})")),
        (false, "------------------------------------------------------------------------".to_string()),
        (true, "TODAY'S SALES SUMMARY:".to_string()),
        (false, format!("Total Bills: {bill_count}   |   Gross Sales: {gross_str}")),
        (false, format!("Cash: {cash_str}   |   Card/Bank/Credit: {card_str}")),
        (false, format!("Returns/Refunds: {return_str}   |   Net Sales: {net_str}")),
        (false, "------------------------------------------------------------------------".to_string()),
        (true, "REMAINING INVENTORY STOCK (After Today's Sales):".to_string()),
        (false, format!("Medicines in Stock: {rem_med_count}   |   Remaining Units: {rem_units}")),
        (false, format!("Total Purchase Cost: {rem_cost_str}   |   Total Selling Value: {rem_sell_str}")),
        (false, format!("Expected Profit on Remaining Stock: {rem_profit_str}")),
        (false, "------------------------------------------------------------------------".to_string()),
        (true, format!("All Medicines Sold ({} items):", items.len())),
    ];

    if items.is_empty() {
        lines.push((false, "No medicines sold on this date.".to_string()));
    } else {
        for (idx, (name, qty, amt)) in items.iter().enumerate() {
            let short_name: String = name.chars().take(42).collect();
            lines.push((false, format!("{:>3}. {:<42} Qty: {:>4}   {}", idx + 1, short_name, qty, fmt(*amt))));
        }
    }

    let lines_per_page = 46;
    let chunks: Vec<&[(bool, String)]> = lines.chunks(lines_per_page).collect();
    let page_count = chunks.len().max(1);

    // Object IDs: 1=Catalog, 2=Pages, 3=FontRegular, 4=FontBold, then per page: (Page, Content)
    let mut objects: Vec<String> = Vec::new();
    let mut page_ids = Vec::new();
    for i in 0..page_count {
        page_ids.push(5 + i * 2);
    }

    let kids = page_ids.iter().map(|id| format!("{id} 0 R")).collect::<Vec<_>>().join(" ");
    objects.push("1 0 obj\n<< /Type /Catalog /Pages 2 0 R >>\nendobj\n".to_string());
    objects.push(format!("2 0 obj\n<< /Type /Pages /Kids [ {kids} ] /Count {page_count} >>\nendobj\n"));
    objects.push("3 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Courier >>\nendobj\n".to_string());
    objects.push("4 0 obj\n<< /Type /Font /Subtype /Type1 /BaseFont /Courier-Bold >>\nendobj\n".to_string());

    for (p_idx, chunk) in chunks.iter().enumerate() {
        let page_id = 5 + p_idx * 2;
        let content_id = page_id + 1;
        let mut stream = String::from("BT\n");
        let mut y = 800;
        for (bold, text) in *chunk {
            let font = if *bold { "/F2" } else { "/F1" };
            let size = if *bold && y == 800 { 12 } else { 9 };
            stream.push_str(&format!("{font} {size} Tf\n40 {y} Td\n({}) Tj\n-40 -{y} Td\n", pdf_escape(text)));
            y -= 15;
        }
        stream.push_str("ET\n");

        objects.push(format!(
            "{page_id} 0 obj\n<< /Type /Page /Parent 2 0 R /MediaBox [0 0 595 842] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_id} 0 R >>\nendobj\n"
        ));
        objects.push(format!(
            "{content_id} 0 obj\n<< /Length {} >>\nstream\n{stream}endstream\nendobj\n",
            stream.len()
        ));
    }

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = vec![0_usize];
    for obj in &objects {
        offsets.push(pdf.len());
        pdf.push_str(obj);
    }
    let xref_pos = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    for off in offsets.iter().skip(1) {
        pdf.push_str(&format!("{off:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_pos}\n%%EOF\n",
        objects.len() + 1
    ));
    pdf.into_bytes()
}
