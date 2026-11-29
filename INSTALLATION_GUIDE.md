# PharmaDesk — Windows Installation & Deployment Guide

## 1. System Requirements (Target Windows PC)

- **Operating System:** Windows 10 (64-bit, build 1903+) or Windows 11 (64-bit)
- **RAM:** 4 GB minimum (8 GB recommended)
- **Disk Space:** 250 MB for application + space for SQLite database and local backups
- **Network:** None required (100% offline operation)
- **Runtime:** Microsoft Edge WebView2 Runtime (automatically bootstrapped by the PharmaDesk installer if not already present)
- **Hardware (Optional):** USB HID barcode scanner and 58mm/80mm thermal or A4 printer

---

## 2. Building the Windows Installers (NSIS & MSI)

On a Windows build machine with Rust (`x86_64-pc-windows-msvc`), Node.js LTS, and WebView2/WiX/NSIS tools installed:

```powershell
npm ci
npm run tauri build
```

Tauri outputs installers under `src-tauri/target/release/bundle/`:
- **NSIS Setup Executable:** `nsis/PharmaDesk_0.1.0_x64-setup.exe` (creates Start Menu & Desktop shortcuts, installs per-machine)
- **MSI Enterprise Installer:** `msi/PharmaDesk_0.1.0_x64_en-US.msi`

---

## 3. Data Directory & Data-Preserving Upgrades / Uninstall

- **Application Binaries:** Installed under `C:\Program Files\PharmaDesk\`
- **Pharmacy Data Directory:** Stored separately in the Windows user application data directory (`%APPDATA%\com.pharmadesk.app\`), containing:
  - `data\pharmadesk.db` (and `-wal` / `-shm` files while running)
  - `backups\` (SQLite hot backups and `.sha256.json` manifests)
  - `exports\` (CSV / XLSX / PDF reports and audit exports)
- **Upgrading:** Run the new `.exe` or `.msi` installer. Existing pharmacy data in `%APPDATA%\com.pharmadesk.app\` is preserved and pending SQL migrations (`_schema_migrations`) apply automatically on first launch. Always create a manual backup before upgrading.
- **Uninstalling:** Uninstalling removes the application binaries from `Program Files` while **preserving** `%APPDATA%\com.pharmadesk.app\` so pharmacy financial, inventory, and audit records are never accidentally deleted.

---

## 4. First-Time Launch Checklist

1. Launch **PharmaDesk** from the Desktop or Start Menu shortcut.
2. Complete the **Setup Wizard** (Pharmacy Name, Owner, License No., Currency, Timezone, and initial Owner credentials).
3. Configure **Settings → Tax Rates**, **Printer & Receipt Preferences**, and **Backup & Security** (retention count and auto-backup on close).
4. Create staff accounts (`manager`, `pharmacist`, `cashier`) with least-privilege roles.
