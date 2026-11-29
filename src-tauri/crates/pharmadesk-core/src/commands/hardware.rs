use std::fs;
use std::process::Command;

use chrono::Utc;
use serde::Serialize;

use crate::error::CoreResult;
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
}
