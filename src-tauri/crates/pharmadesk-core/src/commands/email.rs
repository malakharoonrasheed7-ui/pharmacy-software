use chrono::Local;
use lettre::message::header::ContentType;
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
        "SELECT value_json FROM app_settings WHERE setting_key = ?1",
        rusqlite::params![key],
        |r| r.get(0),
    )
    .optional()
    .map_err(Into::into)
}

fn set_setting(conn: &rusqlite::Connection, key: &str, val: &str) -> CoreResult<()> {
    let now = chrono::Utc::now().to_rfc3339();
    conn.execute(
        "INSERT INTO app_settings (setting_key, value_json, updated_at)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(setting_key) DO UPDATE SET value_json = excluded.value_json, updated_at = excluded.updated_at",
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

    let (pharmacy_name, currency_sym, bill_count, total_minor, cash_minor, card_minor, return_minor, top_items) = {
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
             ORDER BY amt DESC
             LIMIT 10",
        )?;
        let items: Vec<(String, i64, i64)> = stmt
            .query_map(rusqlite::params![like_date], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<Result<Vec<_>, _>>()?;

        (pname, sym, cnt, tot, cash, card, ret, items)
    };

    let fmt = |m: i64| format!("{currency_sym} {:.2}", m as f64 / 100.0);
    let mut body = format!(
        "{pharmacy_name} — Daily Sales Report ({date_str})\n\
         ================================================\n\
         Total Bills:        {bill_count}\n\
         Gross Sales:        {}\n\
         Cash Collected:     {}\n\
         Card/Bank/Credit:   {}\n\
         Returns / Refunds:  {}\n\
         Net Sales:          {}\n\n\
         Top Medicines Sold:\n\
         ------------------------------------------------\n",
        fmt(total_minor),
        fmt(cash_minor),
        fmt(card_minor),
        fmt(return_minor),
        fmt(total_minor - return_minor),
    );
    if top_items.is_empty() {
        body.push_str("No medicines sold on this date.\n");
    } else {
        for (idx, (mname, qty, amt)) in top_items.iter().enumerate() {
            body.push_str(&format!("{}. {} (Qty: {}) — {}\n", idx + 1, mname, qty, fmt(*amt)));
        }
    }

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
        .header(ContentType::TEXT_PLAIN)
        .body(body)
        .map_err(|e| CoreError::Internal(format!("Failed building email: {e}")))?;

    let creds = Credentials::new(settings.smtp_username.clone(), settings.smtp_password.clone());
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
