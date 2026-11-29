use std::fs;
use std::path::{Path, PathBuf};

use chrono::Utc;

use crate::error::{CoreError, CoreResult};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportColumnKind {
    Text,
    Money,
    Integer,
    Date,
}

#[derive(Debug, Clone)]
pub struct ExportColumn {
    pub header: String,
    pub kind: ExportColumnKind,
}

#[derive(Debug, Clone)]
pub enum ExportCell {
    Text(String),
    Money(i64),
    Integer(i64),
    Date(String),
}

#[derive(Debug, Clone)]
pub struct ReportExportData {
    pub title: String,
    pub pharmacy_name: String,
    pub currency_symbol: String,
    pub date_range: String,
    pub generated_at: String,
    pub columns: Vec<ExportColumn>,
    pub rows: Vec<Vec<ExportCell>>,
    pub totals: Option<Vec<ExportCell>>,
}

pub fn sanitize_spreadsheet_text(s: &str) -> String {
    let trimmed = s.trim_start_matches([' ', '\t']);
    if trimmed.starts_with('=')
        || trimmed.starts_with('+')
        || trimmed.starts_with('-')
        || trimmed.starts_with('@')
        || s.starts_with('\t')
        || s.starts_with('\r')
    {
        format!("'{s}")
    } else {
        s.to_string()
    }
}

fn format_minor(minor: i64, symbol: &str) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    let major = abs / 100;
    let frac = abs % 100;
    format!("{sign}{symbol} {major}.{frac:02}")
}

fn format_minor_plain(minor: i64) -> String {
    let sign = if minor < 0 { "-" } else { "" };
    let abs = minor.unsigned_abs();
    format!("{sign}{}.{:02}", abs / 100, abs % 100)
}

fn cell_display(cell: &ExportCell, currency_symbol: &str) -> String {
    match cell {
        ExportCell::Text(s) => s.clone(),
        ExportCell::Money(m) => format_minor(*m, currency_symbol),
        ExportCell::Integer(i) => i.to_string(),
        ExportCell::Date(d) => d.clone(),
    }
}

// ---------------------------------------------------------------------------
// 1. CSV Export (UTF-8, RFC-4180 escaping, Formula Injection Protection)
// ---------------------------------------------------------------------------

fn csv_escape(raw: &str) -> String {
    let safe = sanitize_spreadsheet_text(raw);
    if safe.contains(',') || safe.contains('"') || safe.contains('\n') || safe.contains('\r') {
        format!("\"{}\"", safe.replace('"', "\"\""))
    } else {
        safe
    }
}

pub fn render_csv(data: &ReportExportData) -> Vec<u8> {
    let mut out = String::new();
    let headers: Vec<String> = data.columns.iter().map(|c| csv_escape(&c.header)).collect();
    out.push_str(&headers.join(","));
    out.push('\n');

    for row in &data.rows {
        let cells: Vec<String> = row
            .iter()
            .map(|c| match c {
                ExportCell::Text(s) => csv_escape(s),
                ExportCell::Money(m) => format_minor_plain(*m),
                ExportCell::Integer(i) => i.to_string(),
                ExportCell::Date(d) => csv_escape(d),
            })
            .collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }

    if let Some(totals) = &data.totals {
        let cells: Vec<String> = totals
            .iter()
            .map(|c| match c {
                ExportCell::Text(s) => csv_escape(s),
                ExportCell::Money(m) => format_minor_plain(*m),
                ExportCell::Integer(i) => i.to_string(),
                ExportCell::Date(d) => csv_escape(d),
            })
            .collect();
        out.push_str(&cells.join(","));
        out.push('\n');
    }
    out.into_bytes()
}

// ---------------------------------------------------------------------------
// 2. XLSX Export (Pure-Rust OOXML Stored-ZIP Archive)
// ---------------------------------------------------------------------------

fn crc32(bytes: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFF_u32;
    for &b in bytes {
        crc ^= b as u32;
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

fn build_stored_zip(entries: &[(&str, Vec<u8>)]) -> Vec<u8> {
    let mut archive = Vec::new();
    let mut central_dir = Vec::new();

    for (name, content) in entries {
        let offset = archive.len() as u32;
        let name_bytes = name.as_bytes();
        let crc = crc32(content);
        let size = content.len() as u32;

        // Local file header
        archive.extend_from_slice(&0x0403_4b50_u32.to_le_bytes());
        archive.extend_from_slice(&20_u16.to_le_bytes()); // version needed
        archive.extend_from_slice(&0_u16.to_le_bytes()); // flags
        archive.extend_from_slice(&0_u16.to_le_bytes()); // compression: 0 = STORED
        archive.extend_from_slice(&0_u16.to_le_bytes()); // mod time
        archive.extend_from_slice(&0_u16.to_le_bytes()); // mod date
        archive.extend_from_slice(&crc.to_le_bytes());
        archive.extend_from_slice(&size.to_le_bytes());
        archive.extend_from_slice(&size.to_le_bytes());
        archive.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        archive.extend_from_slice(&0_u16.to_le_bytes()); // extra len
        archive.extend_from_slice(name_bytes);
        archive.extend_from_slice(content);

        // Central directory header
        central_dir.extend_from_slice(&0x0201_4b50_u32.to_le_bytes());
        central_dir.extend_from_slice(&20_u16.to_le_bytes()); // version made by
        central_dir.extend_from_slice(&20_u16.to_le_bytes()); // version needed
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // flags
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // compression
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // mod time
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // mod date
        central_dir.extend_from_slice(&crc.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&size.to_le_bytes());
        central_dir.extend_from_slice(&(name_bytes.len() as u16).to_le_bytes());
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // extra len
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // comment len
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // disk number
        central_dir.extend_from_slice(&0_u16.to_le_bytes()); // internal attrs
        central_dir.extend_from_slice(&0_u32.to_le_bytes()); // external attrs
        central_dir.extend_from_slice(&offset.to_le_bytes());
        central_dir.extend_from_slice(name_bytes);
    }

    let cd_offset = archive.len() as u32;
    let cd_size = central_dir.len() as u32;
    let count = entries.len() as u16;
    archive.extend_from_slice(&central_dir);

    // End of central directory
    archive.extend_from_slice(&0x0605_4b50_u32.to_le_bytes());
    archive.extend_from_slice(&0_u16.to_le_bytes());
    archive.extend_from_slice(&0_u16.to_le_bytes());
    archive.extend_from_slice(&count.to_le_bytes());
    archive.extend_from_slice(&count.to_le_bytes());
    archive.extend_from_slice(&cd_size.to_le_bytes());
    archive.extend_from_slice(&cd_offset.to_le_bytes());
    archive.extend_from_slice(&0_u16.to_le_bytes());
    archive
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

fn col_letter(idx: usize) -> String {
    let mut n = idx + 1;
    let mut out = String::new();
    while n > 0 {
        let rem = (n - 1) % 26;
        out.insert(0, (b'A' + rem as u8) as char);
        n = (n - 1) / 26;
    }
    out
}

pub fn render_xlsx(data: &ReportExportData) -> Vec<u8> {
    let col_count = data.columns.len().max(1);
    let last_col = col_letter(col_count - 1);

    let mut widths: Vec<usize> = data.columns.iter().map(|c| c.header.len() + 4).collect();
    for row in &data.rows {
        for (i, cell) in row.iter().enumerate() {
            if let Some(w) = widths.get_mut(i) {
                let len = cell_display(cell, &data.currency_symbol).len() + 3;
                if len > *w {
                    *w = len.min(48);
                }
            }
        }
    }

    let mut sheet = String::from(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<sheetViews><sheetView workbookViewId="0"><pane ySplit="4" topLeftCell="A5" activePane="bottomLeft" state="frozen"/></sheetView></sheetViews>
<cols>"#,
    );
    for (i, w) in widths.iter().enumerate() {
        sheet.push_str(&format!(
            r#"<col min="{idx}" max="{idx}" width="{w}" customWidth="1"/>"#,
            idx = i + 1
        ));
    }
    sheet.push_str("</cols><sheetData>");

    // Row 1: Pharmacy & Report Title
    sheet.push_str(&format!(
        r#"<row r="1"><c r="A1" t="inlineStr" s="1"><is><t>{}</t></is></c></row>"#,
        xml_escape(&format!("{} — {}", data.pharmacy_name, data.title))
    ));
    // Row 2: Date Range & Generated At
    sheet.push_str(&format!(
        r#"<row r="2"><c r="A2" t="inlineStr"><is><t>{}</t></is></c></row>"#,
        xml_escape(&format!("Period: {} | Generated: {}", data.date_range, data.generated_at))
    ));
    // Row 4: Table Headers
    sheet.push_str(r#"<row r="4">"#);
    for (i, col) in data.columns.iter().enumerate() {
        let cell_ref = format!("{}4", col_letter(i));
        sheet.push_str(&format!(
            r#"<c r="{cell_ref}" t="inlineStr" s="1"><is><t>{}</t></is></c>"#,
            xml_escape(&col.header)
        ));
    }
    sheet.push_str("</row>");

    let mut row_num = 5_usize;
    let write_row = |sheet: &mut String, r_num: usize, row: &[ExportCell], bold: bool| {
        sheet.push_str(&format!(r#"<row r="{r_num}">"#));
        for (i, cell) in row.iter().enumerate() {
            let cell_ref = format!("{}{r_num}", col_letter(i));
            match cell {
                ExportCell::Text(s) => {
                    let style = if bold { r#" s="1""# } else { "" };
                    let safe = sanitize_spreadsheet_text(s);
                    sheet.push_str(&format!(
                        r#"<c r="{cell_ref}" t="inlineStr"{style}><is><t>{}</t></is></c>"#,
                        xml_escape(&safe)
                    ));
                }
                ExportCell::Date(d) => {
                    let style = if bold { r#" s="1""# } else { "" };
                    sheet.push_str(&format!(
                        r#"<c r="{cell_ref}" t="inlineStr"{style}><is><t>{}</t></is></c>"#,
                        xml_escape(d)
                    ));
                }
                ExportCell::Money(m) => {
                    let style = if bold { "3" } else { "2" };
                    sheet.push_str(&format!(
                        r#"<c r="{cell_ref}" s="{style}"><v>{}</v></c>"#,
                        format_minor_plain(*m)
                    ));
                }
                ExportCell::Integer(val) => {
                    let style = if bold { r#" s="1""# } else { "" };
                    sheet.push_str(&format!(r#"<c r="{cell_ref}"{style}><v>{val}</v></c>"#));
                }
            }
        }
        sheet.push_str("</row>");
    };

    for row in &data.rows {
        write_row(&mut sheet, row_num, row, false);
        row_num += 1;
    }
    if let Some(totals) = &data.totals {
        write_row(&mut sheet, row_num, totals, true);
    }

    sheet.push_str(&format!(
        r#"</sheetData><autoFilter ref="A4:{last_col}4"/></worksheet>"#
    ));

    let content_types = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">
<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>
<Default Extension="xml" ContentType="application/xml"/>
<Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/>
<Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/>
<Override PartName="/xl/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.styles+xml"/>
</Types>"#;

    let rels = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/>
</Relationships>"#;

    let wb_rels = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">
<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/>
<Relationship Id="rId2" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles" Target="styles.xml"/>
</Relationships>"#;

    let workbook = br#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships">
<sheets><sheet name="Report" sheetId="1" r:id="rId1"/></sheets>
</workbook>"#;

    let styles = br##"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<styleSheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main">
<numFmts count="1"><numFmt numFmtId="164" formatCode="#,##0.00"/></numFmts>
<fonts count="2">
<font><sz val="10"/><name val="Calibri"/></font>
<font><b/><sz val="10"/><name val="Calibri"/></font>
</fonts>
<fills count="2"><fill><patternFill patternType="none"/></fill><fill><patternFill patternType="gray125"/></fill></fills>
<borders count="1"><border><left/><right/><top/><bottom/><diagonal/></border></borders>
<cellStyleXfs count="1"><xf numFmtId="0" fontId="0" fillId="0" borderId="0"/></cellStyleXfs>
<cellXfs count="4">
<xf numFmtId="0" fontId="0" fillId="0" borderId="0" xfId="0"/>
<xf numFmtId="0" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1"/>
<xf numFmtId="164" fontId="0" fillId="0" borderId="0" xfId="0" applyNumberFormat="1"/>
<xf numFmtId="164" fontId="1" fillId="0" borderId="0" xfId="0" applyFont="1" applyNumberFormat="1"/>
</cellXfs>
</styleSheet>"##;

    build_stored_zip(&[
        ("[Content_Types].xml", content_types.to_vec()),
        ("_rels/.rels", rels.to_vec()),
        ("xl/_rels/workbook.xml.rels", wb_rels.to_vec()),
        ("xl/workbook.xml", workbook.to_vec()),
        ("xl/styles.xml", styles.to_vec()),
        ("xl/worksheets/sheet1.xml", sheet.into_bytes()),
    ])
}

// ---------------------------------------------------------------------------
// 3. PDF 1.4 Export (Multi-page, Repeated Headers, Page X of Y)
// ---------------------------------------------------------------------------

fn pdf_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for ch in s.chars() {
        let c = if ch.is_ascii() { ch } else { '?' };
        match c {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '\r' | '\n' => out.push(' '),
            _ => out.push(c),
        }
    }
    out
}

pub fn render_pdf(data: &ReportExportData) -> Vec<u8> {
    let landscape = data.columns.len() > 5;
    let (page_w, page_h) = if landscape { (842.0_f32, 595.0_f32) } else { (595.0_f32, 842.0_f32) };
    let margin = 36.0_f32;
    let usable_w = page_w - margin * 2.0;
    let col_count = data.columns.len().max(1);
    let col_w = usable_w / col_count as f32;
    let max_chars = ((col_w / 5.2).floor() as usize).max(8);

    let header_y = page_h - 42.0;
    let table_top_y = page_h - 86.0;
    let row_h = 15.0_f32;
    let bottom_y = 44.0_f32;
    let rows_per_page = (((table_top_y - row_h - bottom_y) / row_h).floor() as usize).max(1);

    let mut all_rows: Vec<(Vec<ExportCell>, bool)> = data
        .rows
        .iter()
        .map(|r| (r.clone(), false))
        .collect();
    if let Some(totals) = &data.totals {
        all_rows.push((totals.clone(), true));
    }
    if all_rows.is_empty() {
        all_rows.push((Vec::new(), false));
    }

    let chunks: Vec<&[(Vec<ExportCell>, bool)]> = all_rows.chunks(rows_per_page).collect();
    let total_pages = chunks.len();

    let mut page_streams: Vec<String> = Vec::with_capacity(total_pages);
    for (page_idx, chunk) in chunks.iter().enumerate() {
        let mut s = String::new();
        // Branding & Report Title
        s.push_str(&format!(
            "BT /F2 12 Tf {margin} {header_y} Td ({}) Tj ET\n",
            pdf_escape(&format!("{} - {}", data.pharmacy_name, data.title))
        ));
        s.push_str(&format!(
            "BT /F1 8.5 Tf {margin} {} Td ({}) Tj ET\n",
            header_y - 14.0,
            pdf_escape(&format!(
                "Date Range: {}   |   Generated: {}",
                data.date_range, data.generated_at
            ))
        ));

        // Repeated Table Header
        s.push_str(&format!(
            "0.93 0.95 0.97 rg {margin} {} {usable_w} {row_h} re f 0 0 0 rg\n",
            table_top_y - 3.0
        ));
        for (c_idx, col) in data.columns.iter().enumerate() {
            let x = margin + c_idx as f32 * col_w + 3.0;
            let text: String = col.header.chars().take(max_chars).collect();
            s.push_str(&format!(
                "BT /F2 8 Tf {x} {} Td ({}) Tj ET\n",
                table_top_y + 1.0,
                pdf_escape(&text)
            ));
        }

        // Data Rows
        let mut cur_y = table_top_y - row_h;
        for (row, is_bold) in *chunk {
            let font = if *is_bold { "/F2" } else { "/F1" };
            for (c_idx, cell) in row.iter().enumerate() {
                let x = margin + c_idx as f32 * col_w + 3.0;
                let disp = cell_display(cell, &data.currency_symbol);
                let text: String = disp.chars().take(max_chars).collect();
                s.push_str(&format!(
                    "BT {font} 8 Tf {x} {} Td ({}) Tj ET\n",
                    cur_y + 1.0,
                    pdf_escape(&text)
                ));
            }
            cur_y -= row_h;
        }

        // Footer Page X of Y
        s.push_str(&format!(
            "BT /F1 8 Tf {margin} 24 Td ({}) Tj ET\n",
            pdf_escape(&format!(
                "PharmaDesk Offline Report   |   Page {} of {total_pages}",
                page_idx + 1
            ))
        ));
        page_streams.push(s);
    }

    // Assemble PDF objects
    let mut objects: Vec<String> = Vec::new();
    // 1: Catalog, 2: Pages, 3: F1 Helvetica, 4: F2 Helvetica-Bold
    objects.push("<< /Type /Catalog /Pages 2 0 R >>".to_string());
    let mut kids = String::new();
    for i in 0..total_pages {
        kids.push_str(&format!("{} 0 R ", 5 + i * 2));
    }
    objects.push(format!(
        "<< /Type /Pages /Kids [ {kids}] /Count {total_pages} >>"
    ));
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_string());
    objects.push("<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica-Bold >>".to_string());

    for (i, stream) in page_streams.iter().enumerate() {
        let page_obj_num = 5 + i * 2;
        let content_obj_num = page_obj_num + 1;
        objects.push(format!(
            "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 {page_w} {page_h}] /Resources << /Font << /F1 3 0 R /F2 4 0 R >> >> /Contents {content_obj_num} 0 R >>"
        ));
        objects.push(format!(
            "<< /Length {} >>\nstream\n{stream}endstream",
            stream.len()
        ));
    }

    let mut pdf = String::from("%PDF-1.4\n");
    let mut offsets = Vec::with_capacity(objects.len());
    for (idx, body) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.push_str(&format!("{} 0 obj\n{body}\nendobj\n", idx + 1));
    }
    let xref_offset = pdf.len();
    pdf.push_str(&format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1));
    for off in offsets {
        pdf.push_str(&format!("{off:010} 00000 n \n"));
    }
    pdf.push_str(&format!(
        "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
        objects.len() + 1
    ));
    pdf.into_bytes()
}

pub fn write_export_file(
    data_dir: &Path,
    base_name: &str,
    ext: &str,
    bytes: &[u8],
) -> CoreResult<PathBuf> {
    let dir = data_dir.join("exports");
    fs::create_dir_all(&dir)
        .map_err(|e| CoreError::Internal(format!("Failed to create export dir: {e}")))?;
    let safe_base: String = base_name
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' })
        .collect();
    let stamp = Utc::now().format("%Y%m%d_%H%M%S");
    let mut candidate = dir.join(format!("{safe_base}_{stamp}.{ext}"));
    let mut counter = 1_u32;
    while candidate.exists() {
        candidate = dir.join(format!("{safe_base}_{stamp}_{counter}.{ext}"));
        counter += 1;
    }
    fs::write(&candidate, bytes)
        .map_err(|e| CoreError::Internal(format!("Failed to write export file: {e}")))?;
    Ok(candidate)
}
