use std::fs;
use std::io::Write;
use std::process::{Command, Stdio};

use chrono::Utc;
use rusqlite::OptionalExtension;
use serde::Serialize;

use crate::commands::sales_returns::{get_sale_receipt, ReceiptPayloadDto};
use crate::error::{CoreError, CoreResult};
use crate::AppContext;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedPrinterDto {
    pub name: String,
    pub port_or_uri: Option<String>,
    pub kind: String, // THERMAL | USB_RAW | STANDARD
    pub is_default: bool,
    pub status: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DetectedScannerDto {
    pub name: String,
    pub device_path: String,
    pub connection_type: String, // USB_HID | USB_SERIAL
    pub is_likely_scanner: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HardwareDetectionDto {
    pub platform: String,
    pub printers: Vec<DetectedPrinterDto>,
    pub scanners: Vec<DetectedScannerDto>,
    pub hid_keyboard_wedge_ready: bool,
    pub checked_at: String,
}

fn classify_printer_kind(name: &str, port: Option<&str>) -> String {
    let hay = format!(
        "{} {}",
        name.to_ascii_lowercase(),
        port.unwrap_or("").to_ascii_lowercase()
    );
    if hay.contains("58mm")
        || hay.contains("80mm")
        || hay.contains("thermal")
        || hay.contains("receipt")
        || hay.contains("pos")
        || hay.contains("epson")
        || hay.contains("xprinter")
        || hay.contains("star")
        || hay.contains("bixolon")
        || hay.contains("rongta")
    {
        "THERMAL".to_string()
    } else if hay.contains("/dev/usb/lp") || hay.contains("usb") {
        "USB_RAW".to_string()
    } else {
        "STANDARD".to_string()
    }
}

pub fn parse_cups_printers(lpstat_p: &str, lpstat_d: &str) -> Vec<DetectedPrinterDto> {
    let default_name = lpstat_d
        .lines()
        .find_map(|line| {
            let trimmed = line.trim();
            trimmed
                .split(':')
                .nth(1)
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
        });

    let mut out = Vec::new();
    for line in lpstat_p.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("printer ") {
            if let Some(name) = rest.split_whitespace().next() {
                let status = if trimmed.contains("disabled") {
                    "DISABLED"
                } else if trimmed.contains("printing") {
                    "BUSY"
                } else {
                    "READY"
                };
                out.push(DetectedPrinterDto {
                    name: name.to_string(),
                    port_or_uri: Some(format!("cups://{name}")),
                    kind: classify_printer_kind(name, None),
                    is_default: default_name.as_deref() == Some(name),
                    status: status.to_string(),
                });
            }
        }
    }
    out
}

#[cfg(target_os = "linux")]
fn detect_linux_printers() -> Vec<DetectedPrinterDto> {
    let lp_p = Command::new("lpstat")
        .arg("-p")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();
    let lp_d = Command::new("lpstat")
        .arg("-d")
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).to_string())
        .unwrap_or_default();

    let mut printers = parse_cups_printers(&lp_p, &lp_d);

    // Also probe raw USB thermal printer nodes (/dev/usb/lp0..)
    if let Ok(entries) = fs::read_dir("/dev/usb") {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with("lp") {
                let path = entry.path().to_string_lossy().to_string();
                printers.push(DetectedPrinterDto {
                    name: format!("USB Thermal Printer ({fname})"),
                    port_or_uri: Some(path),
                    kind: "USB_RAW".to_string(),
                    is_default: printers.is_empty(),
                    status: "CONNECTED".to_string(),
                });
            }
        }
    }

    printers
}

#[cfg(target_os = "linux")]
fn detect_linux_scanners() -> Vec<DetectedScannerDto> {
    let mut scanners = Vec::new();

    if let Ok(entries) = fs::read_dir("/dev/input/by-id") {
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().to_string();
            let lower = name.to_ascii_lowercase();
            let is_scanner = lower.contains("scanner")
                || lower.contains("barcode")
                || lower.contains("honeywell")
                || lower.contains("symbol")
                || lower.contains("zebra")
                || lower.contains("datalogic")
                || lower.contains("newland");
            if is_scanner || lower.contains("event-kbd") {
                scanners.push(DetectedScannerDto {
                    name: name.replace('_', " "),
                    device_path: entry.path().to_string_lossy().to_string(),
                    connection_type: "USB_HID".to_string(),
                    is_likely_scanner: is_scanner,
                });
            }
        }
    }

    if let Ok(entries) = fs::read_dir("/dev") {
        for entry in entries.flatten() {
            let fname = entry.file_name().to_string_lossy().to_string();
            if fname.starts_with("ttyACM") || fname.starts_with("ttyUSB") {
                scanners.push(DetectedScannerDto {
                    name: format!("USB Serial Scanner ({fname})"),
                    device_path: entry.path().to_string_lossy().to_string(),
                    connection_type: "USB_SERIAL".to_string(),
                    is_likely_scanner: true,
                });
            }
        }
    }

    scanners
}

#[cfg(target_os = "windows")]
fn detect_windows_printers() -> Vec<DetectedPrinterDto> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-Printer | Select-Object Name,PortName,Default,PrinterStatus | ConvertTo-Json -Compress",
        ])
        .output();

    let Ok(out) = output else {
        return Vec::new();
    };
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if raw.is_empty() {
        return Vec::new();
    }

    let val: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };

    let arr = match val {
        serde_json::Value::Array(a) => a,
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => Vec::new(),
    };

    arr.into_iter()
        .filter_map(|item| {
            let name = item.get("Name")?.as_str()?.to_string();
            let port = item
                .get("PortName")
                .and_then(|v| v.as_str())
                .map(|s| s.to_string());
            let is_default = item.get("Default").and_then(|v| v.as_bool()).unwrap_or(false);
            let status = item
                .get("PrinterStatus")
                .and_then(|v| v.as_str())
                .unwrap_or("READY")
                .to_string();
            Some(DetectedPrinterDto {
                kind: classify_printer_kind(&name, port.as_deref()),
                name,
                port_or_uri: port,
                is_default,
                status,
            })
        })
        .collect()
}

#[cfg(target_os = "windows")]
fn detect_windows_scanners() -> Vec<DetectedScannerDto> {
    let output = Command::new("powershell")
        .args([
            "-NoProfile",
            "-Command",
            "Get-PnpDevice -PresentOnly | Where-Object { $_.Class -in @('HIDClass','Ports','Image') } | Select-Object FriendlyName,InstanceId,Class | ConvertTo-Json -Compress",
        ])
        .output();

    let Ok(out) = output else {
        return Vec::new();
    };
    let raw = String::from_utf8_lossy(&out.stdout).trim().to_string();
    if raw.is_empty() {
        return Vec::new();
    }
    let val: serde_json::Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => return Vec::new(),
    };
    let arr = match val {
        serde_json::Value::Array(a) => a,
        obj @ serde_json::Value::Object(_) => vec![obj],
        _ => Vec::new(),
    };

    arr.into_iter()
        .filter_map(|item| {
            let name = item.get("FriendlyName")?.as_str()?.to_string();
            let lower = name.to_ascii_lowercase();
            let class = item.get("Class").and_then(|v| v.as_str()).unwrap_or("");
            let is_scanner = lower.contains("scanner")
                || lower.contains("barcode")
                || lower.contains("honeywell")
                || lower.contains("symbol")
                || lower.contains("zebra")
                || lower.contains("datalogic")
                || lower.contains("pos hid");
            if is_scanner || class == "Ports" {
                Some(DetectedScannerDto {
                    name,
                    device_path: item
                        .get("InstanceId")
                        .and_then(|v| v.as_str())
                        .unwrap_or("HID")
                        .to_string(),
                    connection_type: if class == "Ports" {
                        "USB_SERIAL".to_string()
                    } else {
                        "USB_HID".to_string()
                    },
                    is_likely_scanner: is_scanner,
                })
            } else {
                None
            }
        })
        .collect()
}

pub fn detect_hardware_devices(ctx: &AppContext) -> CoreResult<HardwareDetectionDto> {
    ctx.session.require_any_permission(&[
        "pos.view",
        "pos.sale.create",
        "settings.view",
        "settings.manage",
        "settings.printer.manage",
    ])?;

    #[cfg(target_os = "linux")]
    let (printers, scanners, platform) = (
        detect_linux_printers(),
        detect_linux_scanners(),
        "linux".to_string(),
    );

    #[cfg(target_os = "windows")]
    let (printers, scanners, platform) = (
        detect_windows_printers(),
        detect_windows_scanners(),
        "windows".to_string(),
    );

    #[cfg(not(any(target_os = "linux", target_os = "windows")))]
    let (printers, scanners, platform) = (Vec::new(), Vec::new(), std::env::consts::OS.to_string());

    Ok(HardwareDetectionDto {
        platform,
        printers,
        scanners,
        hid_keyboard_wedge_ready: true,
        checked_at: Utc::now().to_rfc3339(),
    })
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EscPosPrintResultDto {
    pub printed: bool,
    pub printer_used: String,
    pub bytes_sent: usize,
    pub message: String,
}

pub fn build_escpos_bytes(receipt: &ReceiptPayloadDto, open_drawer: bool) -> Vec<u8> {
    let mut buf: Vec<u8> = Vec::with_capacity(1024);
    // ESC @ (Initialize printer)
    buf.extend_from_slice(&[0x1B, 0x40]);
    // Center + Bold Pharmacy Header
    buf.extend_from_slice(&[0x1B, 0x61, 0x01, 0x1B, 0x45, 0x01]);
    buf.extend_from_slice(receipt.pharmacy_name.as_bytes());
    buf.push(b'\n');
    // Bold off + Left align
    buf.extend_from_slice(&[0x1B, 0x45, 0x00, 0x1B, 0x61, 0x00]);
    buf.extend_from_slice(receipt.thermal_text.as_bytes());
    buf.extend_from_slice(b"\n\n\n");
    if open_drawer {
        // ESC p 0 25 250 (Cash drawer pulse on pin 2)
        buf.extend_from_slice(&[0x1B, 0x70, 0x00, 0x19, 0xFA]);
    }
    // GS V 66 0 (Feed and partial cut)
    buf.extend_from_slice(&[0x1D, 0x56, 0x42, 0x00]);
    buf
}

#[cfg(target_os = "linux")]
fn send_raw_escpos(printer: &str, bytes: &[u8]) -> CoreResult<String> {
    let resolved_usb = if printer.starts_with("/dev/usb/lp") {
        Some(printer.to_string())
    } else if let Some(start) = printer.find("(lp") {
        let rest = &printer[start + 1..];
        rest.find(')').map(|end| format!("/dev/usb/{}", &rest[..end]))
    } else {
        None
    };

    if let Some(usb_path) = resolved_usb {
        let mut f = fs::OpenOptions::new()
            .write(true)
            .open(&usb_path)
            .map_err(|e| CoreError::Internal(format!("Failed to open USB printer {usb_path}: {e}")))?;
        f.write_all(bytes)
            .map_err(|e| CoreError::Internal(format!("Failed writing ESC/POS bytes: {e}")))?;
        return Ok(usb_path);
    }

    let mut cmd = Command::new("lp");
    if !printer.is_empty() && printer != "DEFAULT" {
        cmd.arg("-d").arg(printer);
    }
    cmd.arg("-o").arg("raw");
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());

    let mut child = cmd
        .spawn()
        .map_err(|e| CoreError::Internal(format!("Failed to launch CUPS `lp` for silent print: {e}")))?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(bytes)
            .map_err(|e| CoreError::Internal(format!("Failed piping ESC/POS bytes to lp: {e}")))?;
    }
    let output = child
        .wait_with_output()
        .map_err(|e| CoreError::Internal(format!("Failed waiting for lp: {e}")))?;
    if !output.status.success() {
        let err_msg = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(CoreError::Internal(format!(
            "Thermal print failed ({}): {}",
            printer,
            if err_msg.is_empty() { "lp exited with error" } else { &err_msg }
        )));
    }
    Ok(if printer.is_empty() || printer == "DEFAULT" {
        "System Default Printer".to_string()
    } else {
        printer.to_string()
    })
}

#[cfg(target_os = "windows")]
fn send_raw_escpos(printer: &str, bytes: &[u8]) -> CoreResult<String> {
    let tmp_path = std::env::temp_dir().join(format!("pharmadesk_escpos_{}.bin", uuid::Uuid::new_v4()));
    fs::write(&tmp_path, bytes)
        .map_err(|e| CoreError::Internal(format!("Failed writing temp ESC/POS file: {e}")))?;
    let target_printer = if printer.is_empty() || printer == "DEFAULT" {
        "(Get-Printer | Where-Object {$_.Default -eq $true} | Select-Object -First 1 -ExpandProperty Name)"
            .to_string()
    } else {
        format!("'{}'", printer.replace('\'', "''"))
    };
    let ps_script = format!(
        "$p = {target_printer}; $b = [System.IO.File]::ReadAllBytes('{}'); \
         Add-Type -TypeDefinition 'using System; using System.Runtime.InteropServices; public class RawPrinter {{ \
         [DllImport(\"winspool.Drv\", EntryPoint=\"OpenPrinterA\", SetLastError=true)] public static extern bool OpenPrinter(string szPrinter, out IntPtr hPrinter, IntPtr pd); \
         [DllImport(\"winspool.Drv\", SetLastError=true)] public static extern bool ClosePrinter(IntPtr hPrinter); \
         [DllImport(\"winspool.Drv\", EntryPoint=\"StartDocPrinterA\", SetLastError=true)] public static extern bool StartDocPrinter(IntPtr hPrinter, int level, [In] ref DOCINFOA di); \
         [DllImport(\"winspool.Drv\", SetLastError=true)] public static extern bool EndDocPrinter(IntPtr hPrinter); \
         [DllImport(\"winspool.Drv\", SetLastError=true)] public static extern bool StartPagePrinter(IntPtr hPrinter); \
         [DllImport(\"winspool.Drv\", SetLastError=true)] public static extern bool EndPagePrinter(IntPtr hPrinter); \
         [DllImport(\"winspool.Drv\", SetLastError=true)] public static extern bool WritePrinter(IntPtr hPrinter, IntPtr pBytes, int dwCount, out int dwWritten); \
         [StructLayout(LayoutKind.Sequential)] public struct DOCINFOA {{ [MarshalAs(UnmanagedType.LPStr)] public string pDocName; [MarshalAs(UnmanagedType.LPStr)] public string pOutputFile; [MarshalAs(UnmanagedType.LPStr)] public string pDataType; }} \
         public static void Send(string name, byte[] data) {{ IntPtr h; if(!OpenPrinter(name, out h, IntPtr.Zero)) throw new Exception(\"Cannot open printer \" + name); \
         var di = new DOCINFOA {{ pDocName = \"PharmaDesk Receipt\", pDataType = \"RAW\" }}; StartDocPrinter(h, 1, ref di); StartPagePrinter(h); \
         IntPtr ptr = Marshal.AllocCoTaskMem(data.Length); Marshal.Copy(data, 0, ptr, data.Length); int w; WritePrinter(h, ptr, data.Length, out w); Marshal.FreeCoTaskMem(ptr); \
         EndPagePrinter(h); EndDocPrinter(h); ClosePrinter(h); }} }}'; \
         [RawPrinter]::Send($p, $b)",
        tmp_path.to_string_lossy().replace('\'', "''")
    );
    let output = Command::new("powershell")
        .args(["-NoProfile", "-Command", &ps_script])
        .output();
    let _ = fs::remove_file(&tmp_path);
    let out = output.map_err(|e| CoreError::Internal(format!("PowerShell print failed: {e}")))?;
    if !out.status.success() {
        return Err(CoreError::Internal(format!(
            "Windows thermal print failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        )));
    }
    Ok(if printer.is_empty() || printer == "DEFAULT" {
        "Windows Default Printer".to_string()
    } else {
        printer.to_string()
    })
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
fn send_raw_escpos(_printer: &str, _bytes: &[u8]) -> CoreResult<String> {
    Err(CoreError::Validation(
        "Direct ESC/POS printing is supported on Windows and Linux.".to_string(),
    ))
}

pub fn print_receipt_escpos(
    ctx: &AppContext,
    sale_id: &str,
    printer_name: Option<&str>,
    open_drawer: bool,
) -> CoreResult<EscPosPrintResultDto> {
    ctx.session
        .require_any_permission(&["pos.view", "pos.sale.create", "pos.receipt.reprint"])?;
    let receipt = get_sale_receipt(ctx, sale_id, None)?;
    let configured_printer: Option<String> = {
        let conn = ctx.db.lock_conn()?;
        conn.query_row(
            "SELECT printer_name FROM pharmacy_settings LIMIT 1",
            [],
            |r| r.get::<_, Option<String>>(0),
        )
        .optional()?
        .flatten()
    };
    let target = printer_name
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .or(configured_printer)
        .unwrap_or_else(|| "DEFAULT".to_string());

    let bytes = build_escpos_bytes(&receipt, open_drawer);
    let bytes_sent = bytes.len();
    let printer_used = send_raw_escpos(&target, &bytes)?;

    Ok(EscPosPrintResultDto {
        printed: true,
        printer_used: printer_used.clone(),
        bytes_sent,
        message: format!("Sent {bytes_sent} ESC/POS bytes silently to {printer_used}."),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_cups_printers_and_classifies_thermal() {
        let lpstat_p = "printer Epson_TM_T88V_80mm is idle.  enabled since Mon 01 Jan 2026\nprinter HP_LaserJet is idle.  enabled since Mon 01 Jan 2026\n";
        let lpstat_d = "system default destination: Epson_TM_T88V_80mm\n";
        let list = parse_cups_printers(lpstat_p, lpstat_d);
        assert_eq!(list.len(), 2);
        assert_eq!(list[0].name, "Epson_TM_T88V_80mm");
        assert_eq!(list[0].kind, "THERMAL");
        assert!(list[0].is_default);
        assert_eq!(list[1].kind, "STANDARD");
        assert!(!list[1].is_default);
    }

    #[test]
    fn builds_valid_escpos_bytes_with_cut_and_optional_drawer() {
        let receipt = ReceiptPayloadDto {
            format: "80mm".to_string(),
            pharmacy_name: "Hari Pharmacy".to_string(),
            pharmacy_phone: None,
            pharmacy_address: None,
            pharmacy_license: None,
            currency_symbol: "Rs.".to_string(),
            invoice_number: "INV-001".to_string(),
            sale_date: "2026-12-03".to_string(),
            completed_at: "2026-12-03T12:00:00Z".to_string(),
            cashier_name: "Haroon".to_string(),
            customer_name: "Walk-in".to_string(),
            subtotal_minor: 1000,
            discount_minor: 0,
            tax_minor: 0,
            total_minor: 1000,
            paid_minor: 1000,
            change_minor: 0,
            balance_due_minor: 0,
            footer_text: "Thank you".to_string(),
            items: Vec::new(),
            payments: Vec::new(),
            thermal_text: "INV-001\nPanadol x1  10.00".to_string(),
        };
        let bytes = build_escpos_bytes(&receipt, true);
        assert!(bytes.starts_with(&[0x1B, 0x40]));
        assert!(bytes.ends_with(&[0x1D, 0x56, 0x42, 0x00]));
        assert!(bytes.windows(5).any(|w| w == [0x1B, 0x70, 0x00, 0x19, 0xFA]));
    }
}
