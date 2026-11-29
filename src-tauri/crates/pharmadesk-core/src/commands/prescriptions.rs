use std::fs;
use std::path::PathBuf;

use chrono::{NaiveDate, Utc};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};
use serde_json::json;
use uuid::Uuid;

use crate::audit::record_audit;
use crate::commands::pos::business_today_and_warning;
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

fn clean_opt(s: Option<&str>) -> Option<String> {
    s.map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

fn sha256_hex(data: &[u8]) -> String {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];
    let mut padded = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        let vals = [a, b, c, d, e, f, g, hh];
        for i in 0..8 {
            h[i] = h[i].wrapping_add(vals[i]);
        }
    }
    h.iter().map(|v| format!("{v:08x}")).collect()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionItemInput {
    pub medicine_id: String,
    pub medicine_name_written: Option<String>,
    pub strength: Option<String>,
    pub dosage_instructions: Option<String>,
    pub frequency: Option<String>,
    pub duration: Option<String>,
    pub prescribed_qty: i64,
    pub item_notes: Option<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreatePrescriptionInput {
    pub prescription_no: Option<String>,
    pub customer_id: Option<String>,
    pub patient_name: String,
    pub patient_age: Option<String>,
    pub prescriber_name: String,
    pub prescriber_license: Option<String>,
    pub prescription_date: Option<String>,
    pub expiry_date: Option<String>,
    pub notes: Option<String>,
    pub items: Vec<PrescriptionItemInput>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AmendPrescriptionInput {
    pub prescription_id: String,
    pub customer_id: Option<String>,
    pub patient_name: String,
    pub patient_age: Option<String>,
    pub prescriber_name: String,
    pub prescriber_license: Option<String>,
    pub expiry_date: Option<String>,
    pub notes: Option<String>,
    pub reason: String,
    pub items: Vec<PrescriptionItemInput>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionFilter {
    pub search: Option<String>,
    pub customer_id: Option<String>,
    pub status: Option<String>,
    pub include_expired: Option<bool>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionItemDto {
    pub id: String,
    pub medicine_id: String,
    pub matched_medicine_name: String,
    pub medicine_name_written: String,
    pub strength: Option<String>,
    pub dosage_instructions: Option<String>,
    pub frequency: Option<String>,
    pub duration: Option<String>,
    pub prescribed_qty: i64,
    pub dispensed_qty: i64,
    pub remaining_qty: i64,
    pub item_notes: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionAmendmentDto {
    pub id: String,
    pub amendment_type: String,
    pub summary: String,
    pub reason: String,
    pub amended_by_username: String,
    pub amended_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionDispensingDto {
    pub id: String,
    pub prescription_item_id: String,
    pub sale_id: String,
    pub invoice_number: String,
    pub medicine_name: String,
    pub batch_number: String,
    pub quantity: i64,
    pub dispensed_by_username: String,
    pub dispensed_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionAttachmentDto {
    pub id: String,
    pub original_filename: String,
    pub mime_type: String,
    pub size_bytes: i64,
    pub sha256_checksum: String,
    pub uploaded_by_username: String,
    pub uploaded_at: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionDto {
    pub id: String,
    pub prescription_no: String,
    pub customer_id: Option<String>,
    pub customer_name: Option<String>,
    pub patient_name: String,
    pub patient_age: Option<String>,
    pub prescriber_name: String,
    pub prescriber_license: Option<String>,
    pub prescription_date: String,
    pub expiry_date: Option<String>,
    pub is_expired: bool,
    pub status: String,
    pub requires_review: bool,
    pub verified_by_username: Option<String>,
    pub verified_at: Option<String>,
    pub notes: Option<String>,
    pub created_by_username: String,
    pub created_at: String,
    pub updated_at: Option<String>,
    pub items: Vec<PrescriptionItemDto>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PrescriptionDetailDto {
    pub prescription: PrescriptionDto,
    pub amendments: Vec<PrescriptionAmendmentDto>,
    pub dispensings: Vec<PrescriptionDispensingDto>,
    pub attachments: Vec<PrescriptionAttachmentDto>,
}

fn fetch_prescription_by_id(
    conn: &rusqlite::Connection,
    id: &str,
    today: NaiveDate,
) -> CoreResult<PrescriptionDto> {
    let mut dto = conn
        .query_row(
            "SELECT p.id, p.prescription_no, p.customer_id, c.name, p.patient_name, p.patient_age,
                    p.prescriber_name, p.prescriber_license, p.prescription_date, p.expiry_date,
                    p.status, p.requires_review, uv.username, p.verified_at, p.notes,
                    uc.username, p.created_at, p.updated_at
             FROM prescriptions p
             LEFT JOIN customers c ON c.id = p.customer_id
             LEFT JOIN users uv ON uv.id = p.verified_by
             JOIN users uc ON uc.id = p.created_by
             WHERE p.id = ?1",
            rusqlite::params![id],
            |r| {
                let exp_str: Option<String> = r.get(9)?;
                let is_expired = exp_str
                    .as_deref()
                    .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
                    .is_some_and(|d| d < today);
                Ok(PrescriptionDto {
                    id: r.get(0)?,
                    prescription_no: r.get(1)?,
                    customer_id: r.get(2)?,
                    customer_name: r.get(3)?,
                    patient_name: r.get(4)?,
                    patient_age: r.get(5)?,
                    prescriber_name: r.get(6)?,
                    prescriber_license: r.get(7)?,
                    prescription_date: r.get(8)?,
                    expiry_date: exp_str,
                    is_expired,
                    status: r.get(10)?,
                    requires_review: r.get::<_, i64>(11)? == 1,
                    verified_by_username: r.get(12)?,
                    verified_at: r.get(13)?,
                    notes: r.get(14)?,
                    created_by_username: r.get(15)?,
                    created_at: r.get(16)?,
                    updated_at: r.get(17)?,
                    items: Vec::new(),
                })
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Prescription not found".to_string()))?;

    let mut stmt = conn.prepare(
        "SELECT pi.id, pi.medicine_id, m.name, pi.medicine_name_written, pi.strength,
                pi.dosage_instructions, pi.frequency, pi.duration,
                pi.prescribed_qty, pi.dispensed_qty, pi.item_notes
         FROM prescription_items pi
         JOIN medicines m ON m.id = pi.medicine_id
         WHERE pi.prescription_id = ?1
         ORDER BY pi.rowid ASC",
    )?;
    dto.items = stmt
        .query_map(rusqlite::params![id], |r| {
            let prescribed: i64 = r.get(8)?;
            let dispensed: i64 = r.get(9)?;
            let written: String = r.get(3)?;
            let matched: String = r.get(2)?;
            Ok(PrescriptionItemDto {
                id: r.get(0)?,
                medicine_id: r.get(1)?,
                matched_medicine_name: matched.clone(),
                medicine_name_written: if written.is_empty() { matched } else { written },
                strength: r.get(4)?,
                dosage_instructions: r.get(5)?,
                frequency: r.get(6)?,
                duration: r.get(7)?,
                prescribed_qty: prescribed,
                dispensed_qty: dispensed,
                remaining_qty: (prescribed - dispensed).max(0),
                item_notes: r.get(10)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(dto)
}

pub fn list_prescriptions(
    ctx: &AppContext,
    filter: Option<PrescriptionFilter>,
) -> CoreResult<Vec<PrescriptionDto>> {
    ctx.session
        .require_any_permission(&["prescription.view", "prescription.manage"])?;
    let f = filter.unwrap_or_default();
    let conn = ctx.db.lock_conn()?;
    let (today, _) = business_today_and_warning(&conn);

    let mut stmt = conn.prepare(
        "SELECT id FROM prescriptions
         WHERE (?1 IS NULL OR customer_id = ?1)
           AND (?2 IS NULL OR status = ?2)
         ORDER BY prescription_date DESC, created_at DESC LIMIT 300",
    )?;
    let ids = stmt
        .query_map(
            rusqlite::params![
                clean_opt(f.customer_id.as_deref()),
                clean_opt(f.status.as_deref()),
            ],
            |r| r.get::<_, String>(0),
        )?
        .collect::<Result<Vec<_>, _>>()?;

    let search = clean_opt(f.search.as_deref()).map(|s| s.to_lowercase());
    let include_expired = f.include_expired.unwrap_or(true);
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        let dto = fetch_prescription_by_id(&conn, &id, today)?;
        if !include_expired && dto.is_expired {
            continue;
        }
        if let Some(ref q) = search {
            let hay = format!(
                "{} {} {} {} {}",
                dto.prescription_no,
                dto.patient_name,
                dto.customer_name.as_deref().unwrap_or(""),
                dto.prescriber_name,
                dto.prescriber_license.as_deref().unwrap_or("")
            )
            .to_lowercase();
            if !hay.contains(q) {
                continue;
            }
        }
        out.push(dto);
    }
    Ok(out)
}

pub fn get_prescription_detail(
    ctx: &AppContext,
    id: &str,
) -> CoreResult<PrescriptionDetailDto> {
    ctx.session
        .require_any_permission(&["prescription.view", "prescription.manage"])?;
    let conn = ctx.db.lock_conn()?;
    let (today, _) = business_today_and_warning(&conn);
    let prescription = fetch_prescription_by_id(&conn, id, today)?;

    let mut a_stmt = conn.prepare(
        "SELECT pa.id, pa.amendment_type, pa.summary, pa.reason, u.username, pa.amended_at
         FROM prescription_amendments pa
         JOIN users u ON u.id = pa.amended_by
         WHERE pa.prescription_id = ?1
         ORDER BY pa.amended_at DESC",
    )?;
    let amendments = a_stmt
        .query_map(rusqlite::params![id], |r| {
            Ok(PrescriptionAmendmentDto {
                id: r.get(0)?,
                amendment_type: r.get(1)?,
                summary: r.get(2)?,
                reason: r.get(3)?,
                amended_by_username: r.get(4)?,
                amended_at: r.get(5)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut d_stmt = conn.prepare(
        "SELECT pd.id, pd.prescription_item_id, pd.sale_id, s.invoice_number,
                m.name, mb.batch_number, pd.quantity, u.username, pd.dispensed_at
         FROM prescription_dispensings pd
         JOIN sales s ON s.id = pd.sale_id
         JOIN sale_items si ON si.id = pd.sale_item_id
         JOIN medicines m ON m.id = si.medicine_id
         JOIN medicine_batches mb ON mb.id = pd.batch_id
         JOIN users u ON u.id = pd.dispensed_by
         WHERE pd.prescription_id = ?1
         ORDER BY pd.dispensed_at DESC",
    )?;
    let dispensings = d_stmt
        .query_map(rusqlite::params![id], |r| {
            Ok(PrescriptionDispensingDto {
                id: r.get(0)?,
                prescription_item_id: r.get(1)?,
                sale_id: r.get(2)?,
                invoice_number: r.get(3)?,
                medicine_name: r.get(4)?,
                batch_number: r.get(5)?,
                quantity: r.get(6)?,
                dispensed_by_username: r.get(7)?,
                dispensed_at: r.get(8)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    let mut att_stmt = conn.prepare(
        "SELECT pa.id, pa.original_filename, pa.mime_type, pa.size_bytes,
                pa.sha256_checksum, u.username, pa.uploaded_at
         FROM prescription_attachments pa
         JOIN users u ON u.id = pa.uploaded_by
         WHERE pa.prescription_id = ?1
         ORDER BY pa.uploaded_at DESC",
    )?;
    let attachments = att_stmt
        .query_map(rusqlite::params![id], |r| {
            Ok(PrescriptionAttachmentDto {
                id: r.get(0)?,
                original_filename: r.get(1)?,
                mime_type: r.get(2)?,
                size_bytes: r.get(3)?,
                sha256_checksum: r.get(4)?,
                uploaded_by_username: r.get(5)?,
                uploaded_at: r.get(6)?,
            })
        })?
        .collect::<Result<Vec<_>, _>>()?;

    Ok(PrescriptionDetailDto {
        prescription,
        amendments,
        dispensings,
        attachments,
    })
}

pub fn create_prescription(
    ctx: &AppContext,
    input: CreatePrescriptionInput,
) -> CoreResult<PrescriptionDto> {
    let user = ctx
        .session
        .require_any_permission(&["prescription.create", "prescription.manage"])?;

    let patient_name = input.patient_name.trim().to_string();
    let prescriber_name = input.prescriber_name.trim().to_string();
    if patient_name.len() < 2 {
        return Err(CoreError::Validation(
            "Patient name is required.".to_string(),
        ));
    }
    if prescriber_name.len() < 2 {
        return Err(CoreError::Validation(
            "Prescribing doctor's name is required.".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation(
            "At least one prescription item is required.".to_string(),
        ));
    }

    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let today_str = today.format("%Y-%m-%d").to_string();
    let rx_date = clean_opt(input.prescription_date.as_deref()).unwrap_or(today_str);
    let expiry_date = clean_opt(input.expiry_date.as_deref());
    let now = Utc::now().to_rfc3339();
    let rx_id = Uuid::new_v4().to_string();
    let rx_no = clean_opt(input.prescription_no.as_deref())
        .unwrap_or_else(|| format!("RX-{}", &rx_id[..8].to_uppercase()));
    let customer_id = clean_opt(input.customer_id.as_deref());

    ctx.db.with_tx(|tx| {
        if let Some(ref cid) = customer_id {
            let exists: Option<String> = tx
                .query_row(
                    "SELECT id FROM customers WHERE id = ?1",
                    rusqlite::params![cid],
                    |r| r.get(0),
                )
                .optional()?;
            if exists.is_none() {
                return Err(CoreError::NotFound("Linked customer not found".to_string()));
            }
        }

        let dup: Option<String> = tx
            .query_row(
                "SELECT id FROM prescriptions WHERE LOWER(prescription_no) = LOWER(?1)",
                rusqlite::params![rx_no],
                |r| r.get(0),
            )
            .optional()?;
        if dup.is_some() {
            return Err(CoreError::Conflict(format!(
                "Prescription reference '{rx_no}' already exists."
            )));
        }

        // Never auto-approve: always starts as PENDING_REVIEW + requires_review = 1
        tx.execute(
            "INSERT INTO prescriptions (
                id, prescription_no, customer_id, patient_name, patient_age,
                prescriber_name, prescriber_license, prescription_date, expiry_date,
                notes, status, requires_review, created_by, created_at, updated_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, 'PENDING_REVIEW', 1, ?11, ?12, ?12)",
            rusqlite::params![
                rx_id,
                rx_no,
                customer_id,
                patient_name,
                clean_opt(input.patient_age.as_deref()),
                prescriber_name,
                clean_opt(input.prescriber_license.as_deref()),
                rx_date,
                expiry_date,
                clean_opt(input.notes.as_deref()),
                user.user_id,
                now,
            ],
        )?;

        for item in &input.items {
            if item.prescribed_qty <= 0 {
                return Err(CoreError::Validation(
                    "Prescribed quantity must be positive.".to_string(),
                ));
            }
            let (med_name, med_strength): (String, Option<String>) = tx
                .query_row(
                    "SELECT name, strength FROM medicines WHERE id = ?1",
                    rusqlite::params![item.medicine_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?
                .ok_or_else(|| CoreError::NotFound("Matched medicine not found".to_string()))?;

            let written = clean_opt(item.medicine_name_written.as_deref()).unwrap_or(med_name);
            tx.execute(
                "INSERT INTO prescription_items (
                    id, prescription_id, medicine_id, medicine_name_written, strength,
                    dosage_instructions, frequency, duration, prescribed_qty, dispensed_qty, item_notes
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10)",
                rusqlite::params![
                    Uuid::new_v4().to_string(),
                    rx_id,
                    item.medicine_id,
                    written,
                    clean_opt(item.strength.as_deref()).or(med_strength),
                    clean_opt(item.dosage_instructions.as_deref()),
                    clean_opt(item.frequency.as_deref()),
                    clean_opt(item.duration.as_deref()),
                    item.prescribed_qty,
                    clean_opt(item.item_notes.as_deref()),
                ],
            )?;
        }

        // Do not log clinical dosage details in audit summary
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "PRESCRIPTION_CREATED",
            "prescriptions",
            Some("prescription"),
            Some(&rx_id),
            &format!("Created prescription record {rx_no}"),
            Some(&json!({ "itemCount": input.items.len(), "status": "PENDING_REVIEW" })),
        )?;

        fetch_prescription_by_id(tx, &rx_id, today)
    })
}

pub fn amend_prescription(
    ctx: &AppContext,
    input: AmendPrescriptionInput,
) -> CoreResult<PrescriptionDto> {
    let user = ctx
        .session
        .require_any_permission(&["prescription.update", "prescription.manage"])?;
    let reason = input.reason.trim().to_string();
    if reason.len() < 3 {
        return Err(CoreError::Validation(
            "Amendment reason (at least 3 characters) is required.".to_string(),
        ));
    }
    if input.items.is_empty() {
        return Err(CoreError::Validation(
            "Prescription must retain at least one item.".to_string(),
        ));
    }

    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let prev = fetch_prescription_by_id(tx, &input.prescription_id, today)?;
        if prev.status == "CANCELLED" {
            return Err(CoreError::Conflict(
                "Cancelled prescription cannot be amended.".to_string(),
            ));
        }

        // Preserve already-dispensed quantities by matching medicine_id when rebuilding items
        let mut dispensed_by_med: std::collections::HashMap<String, i64> =
            std::collections::HashMap::new();
        for it in &prev.items {
            if it.dispensed_qty > 0 {
                *dispensed_by_med.entry(it.medicine_id.clone()).or_insert(0) += it.dispensed_qty;
            }
        }
        // Ensure any medicine with existing dispensed_qty remains present with prescribed_qty >= dispensed_qty
        for (med_id, disp_qty) in &dispensed_by_med {
            let total_new: i64 = input
                .items
                .iter()
                .filter(|i| &i.medicine_id == med_id)
                .map(|i| i.prescribed_qty)
                .sum();
            if total_new < *disp_qty {
                return Err(CoreError::Validation(format!(
                    "Cannot reduce prescribed quantity below already dispensed quantity ({disp_qty})."
                )));
            }
        }

        let prev_json = serde_json::to_string(&prev)
            .map_err(|e| CoreError::Internal(e.to_string()))?;

        // Replace non-dispensed items cleanly only if no prescription_dispensings FK exists;
        // otherwise update existing rows in place for dispensed meds so FKs remain intact!
        let has_dispensings: i64 = tx.query_row(
            "SELECT COUNT(*) FROM prescription_dispensings WHERE prescription_id = ?1",
            rusqlite::params![input.prescription_id],
            |r| r.get(0),
        )?;
        if has_dispensings > 0 {
            // Update header + notes/expiry only when dispensings already exist to protect FK audit integrity
            tx.execute(
                "UPDATE prescriptions
                 SET customer_id = ?1, patient_name = ?2, patient_age = ?3,
                     prescriber_name = ?4, prescriber_license = ?5, expiry_date = ?6,
                     notes = ?7, requires_review = 1, updated_at = ?8
                 WHERE id = ?9",
                rusqlite::params![
                    clean_opt(input.customer_id.as_deref()),
                    input.patient_name.trim(),
                    clean_opt(input.patient_age.as_deref()),
                    input.prescriber_name.trim(),
                    clean_opt(input.prescriber_license.as_deref()),
                    clean_opt(input.expiry_date.as_deref()),
                    clean_opt(input.notes.as_deref()),
                    now,
                    input.prescription_id,
                ],
            )?;
        } else {
            tx.execute(
                "UPDATE prescriptions
                 SET customer_id = ?1, patient_name = ?2, patient_age = ?3,
                     prescriber_name = ?4, prescriber_license = ?5, expiry_date = ?6,
                     notes = ?7, status = 'PENDING_REVIEW', requires_review = 1,
                     verified_by = NULL, verified_at = NULL, updated_at = ?8
                 WHERE id = ?9",
                rusqlite::params![
                    clean_opt(input.customer_id.as_deref()),
                    input.patient_name.trim(),
                    clean_opt(input.patient_age.as_deref()),
                    input.prescriber_name.trim(),
                    clean_opt(input.prescriber_license.as_deref()),
                    clean_opt(input.expiry_date.as_deref()),
                    clean_opt(input.notes.as_deref()),
                    now,
                    input.prescription_id,
                ],
            )?;
            tx.execute(
                "DELETE FROM prescription_items WHERE prescription_id = ?1",
                rusqlite::params![input.prescription_id],
            )?;
            for item in &input.items {
                if item.prescribed_qty <= 0 {
                    return Err(CoreError::Validation(
                        "Prescribed quantity must be positive.".to_string(),
                    ));
                }
                let (med_name, med_strength): (String, Option<String>) = tx
                    .query_row(
                        "SELECT name, strength FROM medicines WHERE id = ?1",
                        rusqlite::params![item.medicine_id],
                        |r| Ok((r.get(0)?, r.get(1)?)),
                    )
                    .optional()?
                    .ok_or_else(|| CoreError::NotFound("Matched medicine not found".to_string()))?;
                let written = clean_opt(item.medicine_name_written.as_deref()).unwrap_or(med_name);
                tx.execute(
                    "INSERT INTO prescription_items (
                        id, prescription_id, medicine_id, medicine_name_written, strength,
                        dosage_instructions, frequency, duration, prescribed_qty, dispensed_qty, item_notes
                     ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, 0, ?10)",
                    rusqlite::params![
                        Uuid::new_v4().to_string(),
                        input.prescription_id,
                        item.medicine_id,
                        written,
                        clean_opt(item.strength.as_deref()).or(med_strength),
                        clean_opt(item.dosage_instructions.as_deref()),
                        clean_opt(item.frequency.as_deref()),
                        clean_opt(item.duration.as_deref()),
                        item.prescribed_qty,
                        clean_opt(item.item_notes.as_deref()),
                    ],
                )?;
            }
        }

        let updated = fetch_prescription_by_id(tx, &input.prescription_id, today)?;
        let new_json = serde_json::to_string(&updated)
            .map_err(|e| CoreError::Internal(e.to_string()))?;

        tx.execute(
            "INSERT INTO prescription_amendments (
                id, prescription_id, amendment_type, summary, previous_json, new_json,
                reason, amended_by, amended_at
             ) VALUES (?1, ?2, 'AMENDMENT', ?3, ?4, ?5, ?6, ?7, ?8)",
            rusqlite::params![
                Uuid::new_v4().to_string(),
                input.prescription_id,
                format!("Amended prescription {}", updated.prescription_no),
                prev_json,
                new_json,
                reason,
                user.user_id,
                now,
            ],
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "PRESCRIPTION_AMENDED",
            "prescriptions",
            Some("prescription"),
            Some(&input.prescription_id),
            &format!("Amended prescription {}", updated.prescription_no),
            Some(&json!({ "reason": reason })),
        )?;

        Ok(updated)
    })
}

pub fn verify_prescription(
    ctx: &AppContext,
    prescription_id: &str,
    notes: Option<&str>,
) -> CoreResult<PrescriptionDto> {
    let user = ctx
        .session
        .require_any_permission(&["prescription.verify", "prescription.manage"])?;
    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let rx = fetch_prescription_by_id(tx, prescription_id, today)?;
        if rx.status == "CANCELLED" {
            return Err(CoreError::Conflict(
                "Cancelled prescription cannot be verified.".to_string(),
            ));
        }
        let next_status = match rx.status.as_str() {
            "PARTIAL" | "DISPENSED" => rx.status.clone(),
            _ => "VERIFIED".to_string(),
        };
        let merged_notes = match (rx.notes, clean_opt(notes)) {
            (Some(old), Some(n)) => Some(format!("{old}\n[Verified] {n}")),
            (None, Some(n)) => Some(format!("[Verified] {n}")),
            (old, None) => old,
        };
        tx.execute(
            "UPDATE prescriptions
             SET status = ?1, requires_review = 0, verified_by = ?2, verified_at = ?3,
                 notes = ?4, updated_at = ?3
             WHERE id = ?5",
            rusqlite::params![next_status, user.user_id, now, merged_notes, prescription_id],
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "PRESCRIPTION_VERIFIED",
            "prescriptions",
            Some("prescription"),
            Some(prescription_id),
            &format!("Verified prescription {}", rx.prescription_no),
            None,
        )?;

        fetch_prescription_by_id(tx, prescription_id, today)
    })
}

pub fn cancel_prescription(
    ctx: &AppContext,
    prescription_id: &str,
    reason: &str,
) -> CoreResult<PrescriptionDto> {
    let user = ctx
        .session
        .require_any_permission(&["prescription.update", "prescription.manage"])?;
    let clean_reason = reason.trim();
    if clean_reason.len() < 3 {
        return Err(CoreError::Validation(
            "Cancellation reason (at least 3 characters) is required.".to_string(),
        ));
    }
    let (today, _) = { let conn = ctx.db.lock_conn()?; business_today_and_warning(&conn) };
    let now = Utc::now().to_rfc3339();

    ctx.db.with_tx(|tx| {
        let rx = fetch_prescription_by_id(tx, prescription_id, today)?;
        if matches!(rx.status.as_str(), "PARTIAL" | "DISPENSED") {
            return Err(CoreError::Conflict(
                "Prescription with dispensed items cannot be cancelled.".to_string(),
            ));
        }
        tx.execute(
            "UPDATE prescriptions SET status = 'CANCELLED', requires_review = 0, updated_at = ?1 WHERE id = ?2",
            rusqlite::params![now, prescription_id],
        )?;
        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "PRESCRIPTION_CANCELLED",
            "prescriptions",
            Some("prescription"),
            Some(prescription_id),
            &format!("Cancelled prescription {}", rx.prescription_no),
            Some(&json!({ "reason": clean_reason })),
        )?;
        fetch_prescription_by_id(tx, prescription_id, today)
    })
}

fn attachments_dir(ctx: &AppContext) -> CoreResult<PathBuf> {
    let dir = ctx.data_dir.join("attachments").join("prescriptions");
    fs::create_dir_all(&dir)
        .map_err(|e| CoreError::Internal(format!("Failed to prepare attachments dir: {e}")))?;
    Ok(dir)
}

pub fn attach_prescription_file(
    ctx: &AppContext,
    prescription_id: &str,
    original_filename: &str,
    mime_type: &str,
    bytes: Vec<u8>,
) -> CoreResult<PrescriptionAttachmentDto> {
    let user = ctx.session.require_any_permission(&[
        "prescription.create",
        "prescription.update",
        "prescription.manage",
    ])?;
    const MAX_BYTES: usize = 10 * 1024 * 1024;
    if bytes.is_empty() || bytes.len() > MAX_BYTES {
        return Err(CoreError::Validation(
            "Attachment must be between 1 byte and 10 MB.".to_string(),
        ));
    }
    let mime = mime_type.trim().to_lowercase();
    let ext = match mime.as_str() {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/png" => "png",
        "image/webp" => "webp",
        "application/pdf" => "pdf",
        _ => {
            return Err(CoreError::Validation(
                "Unsupported attachment type. Allowed: JPEG, PNG, WebP, PDF.".to_string(),
            ));
        }
    };

    let att_id = Uuid::new_v4().to_string();
    let stored_filename = format!("{att_id}.{ext}");
    let checksum = sha256_hex(&bytes);
    let dest = attachments_dir(ctx)?.join(&stored_filename);
    fs::write(&dest, &bytes)
        .map_err(|e| CoreError::Internal(format!("Failed to store attachment: {e}")))?;

    let now = Utc::now().to_rfc3339();
    let orig_name = PathBuf::from(original_filename)
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("attachment")
        .to_string();

    let res = ctx.db.with_tx(|tx| {
        let rx_exists: Option<String> = tx
            .query_row(
                "SELECT prescription_no FROM prescriptions WHERE id = ?1",
                rusqlite::params![prescription_id],
                |r| r.get(0),
            )
            .optional()?;
        let rx_no = rx_exists.ok_or_else(|| CoreError::NotFound("Prescription not found".to_string()))?;

        tx.execute(
            "INSERT INTO prescription_attachments (
                id, prescription_id, stored_filename, original_filename, mime_type,
                size_bytes, sha256_checksum, uploaded_by, uploaded_at
             ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            rusqlite::params![
                att_id,
                prescription_id,
                stored_filename,
                orig_name,
                mime,
                bytes.len() as i64,
                checksum,
                user.user_id,
                now,
            ],
        )?;

        record_audit(
            tx,
            Some(&user.user_id),
            &user.username,
            "PRESCRIPTION_ATTACHMENT_ADDED",
            "prescriptions",
            Some("prescription_attachment"),
            Some(&att_id),
            &format!("Attached document to prescription {rx_no}"),
            Some(&json!({ "mimeType": mime, "sizeBytes": bytes.len() })),
        )?;

        Ok(PrescriptionAttachmentDto {
            id: att_id.clone(),
            original_filename: orig_name,
            mime_type: mime,
            size_bytes: bytes.len() as i64,
            sha256_checksum: checksum,
            uploaded_by_username: user.username.clone(),
            uploaded_at: now,
        })
    });

    if res.is_err() {
        let _ = fs::remove_file(&dest);
    }
    res
}

pub fn read_prescription_attachment(
    ctx: &AppContext,
    attachment_id: &str,
) -> CoreResult<(PrescriptionAttachmentDto, Vec<u8>)> {
    ctx.session
        .require_any_permission(&["prescription.view", "prescription.manage"])?;
    let conn = ctx.db.lock_conn()?;
    let (dto, stored): (PrescriptionAttachmentDto, String) = conn
        .query_row(
            "SELECT pa.id, pa.original_filename, pa.mime_type, pa.size_bytes,
                    pa.sha256_checksum, u.username, pa.uploaded_at, pa.stored_filename
             FROM prescription_attachments pa
             JOIN users u ON u.id = pa.uploaded_by
             WHERE pa.id = ?1",
            rusqlite::params![attachment_id],
            |r| {
                Ok((
                    PrescriptionAttachmentDto {
                        id: r.get(0)?,
                        original_filename: r.get(1)?,
                        mime_type: r.get(2)?,
                        size_bytes: r.get(3)?,
                        sha256_checksum: r.get(4)?,
                        uploaded_by_username: r.get(5)?,
                        uploaded_at: r.get(6)?,
                    },
                    r.get(7)?,
                ))
            },
        )
        .optional()?
        .ok_or_else(|| CoreError::NotFound("Attachment not found".to_string()))?;

    let path = attachments_dir(ctx)?.join(&stored);
    let bytes = fs::read(&path)
        .map_err(|e| CoreError::NotFound(format!("Attachment file unavailable: {e}")))?;
    Ok((dto, bytes))
}
