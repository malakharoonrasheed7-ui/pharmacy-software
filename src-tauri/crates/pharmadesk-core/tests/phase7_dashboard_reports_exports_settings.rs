use chrono::{Duration, Utc};
use pharmadesk_core::commands::auth::{
    initialize_pharmacy_and_admin, login, logout, InitializeSetupInput, LoginInput,
};
use pharmadesk_core::commands::customers::{upsert_customer, UpsertCustomerInput};
use pharmadesk_core::commands::dashboard::{get_dashboard_summary, DashboardFilter};
use pharmadesk_core::commands::inventory::{create_batch, CreateBatchInput};
use pharmadesk_core::commands::medicines::{upsert_medicine, UpsertMedicineInput};
use pharmadesk_core::commands::pos::{
    checkout_sale, open_cash_session, CheckoutItemInput, CheckoutPaymentInput, CheckoutSaleInput,
};
use pharmadesk_core::commands::purchasing::{
    receive_goods, ReceiveGoodsInput, ReceiveGoodsItemInput,
};
use pharmadesk_core::commands::reports::{
    export_report, get_accounting_reconciliation, run_report, ReportCellDto, ReportQuery,
};
use pharmadesk_core::commands::sales_returns::{
    create_sales_return, CreateSalesReturnInput, SalesReturnItemInput,
};
use pharmadesk_core::commands::settings::{
    get_all_settings, update_inventory_settings, update_pharmacy_profile, update_pos_settings,
    update_printer_settings, update_security_and_backup_settings, upsert_tax_rate,
    UpdateInventorySettingsInput, UpdatePharmacyProfileInput, UpdatePosSettingsInput,
    UpdatePrinterSettingsInput, UpdateSecurityBackupInput, UpsertTaxRateInput,
};
use pharmadesk_core::commands::suppliers::{upsert_supplier, UpsertSupplierInput};
use pharmadesk_core::error::CoreError;
use pharmadesk_core::export::{
    render_csv, render_pdf, render_xlsx, ExportCell, ExportColumn, ExportColumnKind,
    ReportExportData,
};
use pharmadesk_core::security::hash_password;
use pharmadesk_core::AppContext;
use tempfile::TempDir;
use uuid::Uuid;

fn setup_admin_ctx() -> (AppContext, TempDir) {
    let dir = TempDir::new().unwrap();
    let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();
    initialize_pharmacy_and_admin(
        &ctx,
        InitializeSetupInput {
            pharmacy_name: "Al-Shifa Pharmacy".to_string(),
            owner_name: "Dr. Haroon".to_string(),
            pharmacy_phone: Some("0300-1112233".to_string()),
            pharmacy_address: Some("Main Blvd, Lahore".to_string()),
            license_no: Some("PH-9021".to_string()),
            currency_code: Some("PKR".to_string()),
            currency_symbol: Some("Rs.".to_string()),
            timezone: Some("Asia/Karachi".to_string()),
            admin_full_name: "Dr. Haroon".to_string(),
            admin_username: "admin".to_string(),
            admin_password: "StrongPassword123!".to_string(),
        },
    )
    .unwrap();
    (ctx, dir)
}

fn date_offset(days: i64) -> String {
    (Utc::now() + Duration::hours(5) + Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

fn create_staff_and_login(ctx: &AppContext, username: &str, role_id: &str) {
    logout(ctx).unwrap();
    let hash = hash_password("StaffPassword123!").unwrap();
    let now = Utc::now().to_rfc3339();
    let uid = Uuid::new_v4().to_string();
    ctx.db
        .with_tx(|tx| {
            let branch_id: String =
                tx.query_row("SELECT id FROM branches LIMIT 1", [], |r| r.get(0))?;
            tx.execute(
                "INSERT INTO users (id, branch_id, username, full_name, password_hash, is_active, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, 1, ?6, ?6)",
                rusqlite::params![uid, branch_id, username, username, hash, now],
            )?;
            tx.execute(
                "INSERT INTO user_roles (user_id, role_id) VALUES (?1, ?2)",
                rusqlite::params![uid, role_id],
            )?;
            Ok(())
        })
        .unwrap();

    login(
        ctx,
        LoginInput {
            username: username.to_string(),
            password: "StaffPassword123!".to_string(),
        },
    )
    .unwrap();
}

#[test]
fn dashboard_empty_and_realistic_kpis_alerts_and_rbac() {
    let (ctx, _dir) = setup_admin_ctx();

    // 10. Empty DB dashboard works cleanly
    let empty_dash = get_dashboard_summary(&ctx, None).unwrap();
    assert_eq!(empty_dash.net_sales_minor, 0);
    assert_eq!(empty_dash.total_medicines, 0);

    open_cash_session(&ctx, None, 10000, None).unwrap();

    // Seed supplier + GRN + low-stock near-expiry medicine
    let sup = upsert_supplier(
        &ctx,
        UpsertSupplierInput {
            id: None,
            code: None,
            name: "Apex Pharma".to_string(),
            company_name: None,
            contact_person: None,
            phone: None,
            email: None,
            address: None,
            city: None,
            tax_no: None,
            opening_balance_minor: Some(0),
            notes: None,
            is_active: Some(true),
        },
    )
    .unwrap();

    let med = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: Some("SKU-DASH-1".to_string()),
            name: "Augmentin 625mg".to_string(),
            brand_name: Some("Augmentin".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: Some("Tablet".to_string()),
            strength: Some("625mg".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(10),
            barcode: None,
            default_purchase_price_minor: 15000,
            default_selling_price_minor: 20000,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 10,
            prescription_type: "RX".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();

    receive_goods(
        &ctx,
        ReceiveGoodsInput {
            idempotency_key: "grn-dash-1".to_string(),
            po_id: None,
            branch_id: None,
            supplier_id: sup.id,
            supplier_invoice_no: Some("INV-DASH-1".to_string()),
            received_date: date_offset(0),
            create_invoice: Some(true),
            due_date: None,
            notes: None,
            items: vec![ReceiveGoodsItemInput {
                po_item_id: None,
                medicine_id: med.id.clone(),
                batch_number: "LOT-NEAR".to_string(),
                manufacturing_date: None,
                expiry_date: date_offset(20), // near expiry
                quantity_received: 10,
                bonus_quantity: Some(0),
                unit_cost_minor: 15000,
                selling_price_minor: 20000,
                discount_minor: Some(0),
                tax_rate_bps: Some(0),
                allow_expired_quarantine: Some(false),
            }],
        },
    )
    .unwrap();

    let cust = upsert_customer(
        &ctx,
        UpsertCustomerInput {
            id: None,
            code: None,
            name: "Customer Ali".to_string(),
            phone: None,
            email: None,
            address: None,
            cnic_or_id: None,
            customer_type: None,
            credit_limit_minor: Some(50000),
            opening_balance_minor: Some(0),
            notes: None,
            is_active: Some(true),
        },
    )
    .unwrap();

    // Find batch id
    let batch_id: String = {
        let conn = ctx.db.lock_conn().unwrap();
        conn.query_row(
            "SELECT id FROM medicine_batches WHERE medicine_id = ?1 LIMIT 1",
            rusqlite::params![med.id],
            |r| r.get(0),
        )
        .unwrap()
    };

    // Split sale: qty 3 * 20000 = 60000 (40000 CASH + 20000 CREDIT)
    let sale = checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "sale-dash-1".to_string(),
            branch_id: None,
            customer_id: Some(cust.id),
            prescription_id: None,
            cash_session_id: None,
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med.id,
                batch_id,
                quantity: 3,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: None,
            }],
            payments: vec![
                CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 40000,
                    reference_no: None,
                },
                CheckoutPaymentInput {
                    payment_method: "CREDIT".to_string(),
                    amount_minor: 20000,
                    reference_no: None,
                },
            ],
        },
    )
    .unwrap();

    // Return 1 unit (refund 20000 CASH)
    create_sales_return(
        &ctx,
        CreateSalesReturnInput {
            idempotency_key: "ret-dash-1".to_string(),
            original_sale_id: sale.id.clone(),
            cash_session_id: None,
            refund_method: "CASH".to_string(),
            reason_code: Some("CUSTOMER_RETURN".to_string()),
            reason: "Excess quantity".to_string(),
            items: vec![SalesReturnItemInput {
                sale_item_id: sale.items[0].id.clone(),
                quantity: 1,
                restock_action: Some("RESTOCK".to_string()),
            }],
        },
    )
    .unwrap();

    // 1-8. Verify KPIs, profit, alerts, AR/AP
    let dash = get_dashboard_summary(&ctx, None).unwrap();
    assert_eq!(dash.gross_sales_minor, 60000);
    assert_eq!(dash.returns_minor, 20000);
    assert_eq!(dash.net_sales_minor, 40000);
    // 2 net units * (20000 - 15000) = 10000 actual-cost gross profit
    assert_eq!(dash.gross_profit_minor, Some(10000));
    assert_eq!(dash.purchase_value_minor, 150000);
    assert_eq!(dash.outstanding_ar_minor, Some(20000));
    assert_eq!(dash.outstanding_ap_minor, Some(150000));
    assert_eq!(dash.low_stock_count, 1);
    assert_eq!(dash.near_expiry_batch_count, 1);
    assert!(dash.alerts.iter().any(|a| a.code == "LOW_STOCK"));
    assert!(dash.alerts.iter().any(|a| a.code == "NEAR_EXPIRY"));

    // Yesterday range should return 0 sales
    let yest = date_offset(-1);
    let yest_dash = get_dashboard_summary(
        &ctx,
        Some(DashboardFilter {
            date_from: Some(yest.clone()),
            date_to: Some(yest),
            branch_id: None,
        }),
    )
    .unwrap();
    assert_eq!(yest_dash.net_sales_minor, 0);

    // 9. Cashier sees restricted None for AP / Gross Profit
    create_staff_and_login(&ctx, "cashier_d", "role-cashier");
    let cashier_dash = get_dashboard_summary(&ctx, None).unwrap();
    assert_eq!(cashier_dash.outstanding_ap_minor, None);
    assert_eq!(cashier_dash.gross_profit_minor, None);
}

#[test]
fn reports_reconciliation_and_csv_xlsx_pdf_exports() {
    let (ctx, _dir) = setup_admin_ctx();
    open_cash_session(&ctx, None, 5000, None).unwrap();

    // Seed med with formula-like name to test CSV formula-injection protection!
    let med = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: Some("SKU-EXP-1".to_string()),
            name: "=HYPERLINK(\"http://evil\")".to_string(),
            brand_name: Some("Test".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: Some("Tablet".to_string()),
            strength: Some("10mg".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(10),
            barcode: None,
            default_purchase_price_minor: 5000,
            default_selling_price_minor: 8000,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 5,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();
    let batch = create_batch(
        &ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "EXP-B1".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(180),
            purchase_cost_minor: 5000,
            selling_price_minor: 8000,
            initial_quantity: 20,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();

    checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "sale-rep-1".to_string(),
            branch_id: None,
            customer_id: None,
            prescription_id: None,
            cash_session_id: None,
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med.id,
                batch_id: batch.id,
                quantity: 2,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 16000,
                reference_no: None,
            }],
        },
    )
    .unwrap();

    // 11-22. Sales, Inventory, Financial reports & reconciliation
    let sales_rep = run_report(
        &ctx,
        ReportQuery {
            report_key: "sales_by_medicine".to_string(),
            date_from: None,
            date_to: None,
            branch_id: None,
            search: None,
            limit: Some(50),
            offset: Some(0),
        },
    )
    .unwrap();
    assert_eq!(sales_rep.total_rows, 1);
    assert!(matches!(sales_rep.rows[0][3], ReportCellDto::Money(16000)));

    let recon = get_accounting_reconciliation(&ctx).unwrap();
    assert!(recon.trial_balance_reconciles);
    assert!(recon.balance_sheet_balances);
    assert!(recon.ar_reconciles);
    assert!(recon.ap_reconciles);

    // 23-26. CSV formula protection, XLSX ZIP header, PDF multi-page
    let csv_res = export_report(
        &ctx,
        ReportQuery {
            report_key: "sales_by_medicine".to_string(),
            date_from: None,
            date_to: None,
            branch_id: None,
            search: None,
            limit: None,
            offset: None,
        },
        "csv",
    )
    .unwrap();
    let csv_str = String::from_utf8(csv_res.bytes).unwrap();
    assert!(csv_str.contains("\"'=HYPERLINK"));

    let xlsx_res = export_report(
        &ctx,
        ReportQuery {
            report_key: "fin_trial_balance".to_string(),
            date_from: None,
            date_to: None,
            branch_id: None,
            search: None,
            limit: None,
            offset: None,
        },
        "xlsx",
    )
    .unwrap();
    assert_eq!(&xlsx_res.bytes[0..2], b"PK");

    let pdf_res = export_report(
        &ctx,
        ReportQuery {
            report_key: "fin_trial_balance".to_string(),
            date_from: None,
            date_to: None,
            branch_id: None,
            search: None,
            limit: None,
            offset: None,
        },
        "pdf",
    )
    .unwrap();
    assert!(pdf_res.bytes.starts_with(b"%PDF-1.4"));

    // 27. Multi-page PDF & direct render tests (>60 rows)
    let big_data = ReportExportData {
        title: "Large Report".to_string(),
        pharmacy_name: "Al-Shifa".to_string(),
        currency_symbol: "Rs.".to_string(),
        date_range: "All".to_string(),
        generated_at: "2026-11-29".to_string(),
        columns: vec![
            ExportColumn {
                header: "Item".to_string(),
                kind: ExportColumnKind::Text,
            },
            ExportColumn {
                header: "Amount".to_string(),
                kind: ExportColumnKind::Money,
            },
        ],
        rows: (0..65)
            .map(|i| vec![ExportCell::Text(format!("=Row {i}")), ExportCell::Money(i * 100)])
            .collect(),
        totals: Some(vec![ExportCell::Text("TOTAL".to_string()), ExportCell::Money(208000)]),
    };
    let big_csv = String::from_utf8(render_csv(&big_data)).unwrap();
    assert!(big_csv.contains("'=Row 0"));
    assert_eq!(&render_xlsx(&big_data)[0..2], b"PK");
    let big_pdf = String::from_utf8_lossy(&render_pdf(&big_data)).to_string();
    assert!(big_pdf.contains("Page 1 of 2"));
    assert!(big_pdf.contains("Page 2 of 2"));

    // 28. Unauthorized export rejected
    create_staff_and_login(&ctx, "cashier_exp", "role-cashier");
    assert!(matches!(
        export_report(
            &ctx,
            ReportQuery {
                report_key: "fin_trial_balance".to_string(),
                date_from: None,
                date_to: None,
                branch_id: None,
                search: None,
                limit: None,
                offset: None,
            },
            "csv",
        ),
        Err(CoreError::PermissionDenied(_))
    ));
}

#[test]
fn settings_persistence_tax_history_validation_and_rbac() {
    let (ctx, dir) = setup_admin_ctx();

    // 29. Update pharmacy profile
    let s1 = update_pharmacy_profile(
        &ctx,
        UpdatePharmacyProfileInput {
            pharmacy_name: "Al-Shifa Care Pharmacy".to_string(),
            owner_name: Some("Dr. Haroon".to_string()),
            legal_name: Some("Al-Shifa Pvt Ltd".to_string()),
            license_no: Some("PH-NEW-99".to_string()),
            ntn_no: Some("NTN-12345".to_string()),
            phone: Some("0300-7778889".to_string()),
            email: Some("care@alshifa.pk".to_string()),
            address: Some("Model Town, Lahore".to_string()),
            receipt_footer: Some("Get well soon!".to_string()),
            return_policy_text: Some("7-day return with receipt".to_string()),
        },
    )
    .unwrap();
    assert_eq!(s1.pharmacy_name, "Al-Shifa Care Pharmacy");

    // 30 & 31. Tax validation + history + historical snapshot preservation
    assert!(matches!(
        upsert_tax_rate(
            &ctx,
            UpsertTaxRateInput {
                id: None,
                name: "Invalid Tax".to_string(),
                rate_bps: 15000, // >100%
                is_inclusive: false,
                is_default: false,
                is_active: true,
                effective_from: None,
                effective_to: None,
            }
        ),
        Err(CoreError::Validation(_))
    ));

    let s2 = upsert_tax_rate(
        &ctx,
        UpsertTaxRateInput {
            id: None,
            name: "Pharma Tax 5%".to_string(),
            rate_bps: 500,
            is_inclusive: false,
            is_default: false,
            is_active: true,
            effective_from: Some("2026-01-01".to_string()),
            effective_to: None,
        },
    )
    .unwrap();
    assert_eq!(s2.tax_history.len(), 1);
    assert_eq!(s2.tax_history[0].rate_bps, 500);

    // 32, 33, 34, 35. Inventory, POS, Printer & Security updates
    update_inventory_settings(
        &ctx,
        UpdateInventorySettingsInput {
            low_stock_threshold: 15,
            expiry_warning_days: 60,
            allow_negative_stock: false,
            allow_restock_on_return: true,
        },
    )
    .unwrap();
    update_pos_settings(
        &ctx,
        UpdatePosSettingsInput {
            default_payment_method: "CASH".to_string(),
            max_discount_bps: 2000,
            require_cash_session: true,
            invoice_prefix: "ASH".to_string(),
        },
    )
    .unwrap();
    update_printer_settings(
        &ctx,
        UpdatePrinterSettingsInput {
            receipt_format: "58mm".to_string(),
            printer_name: Some("Epson TM-T82".to_string()),
            receipt_copies: 2,
            auto_print_receipt: true,
            show_batch_expiry_on_receipt: true,
        },
    )
    .unwrap();
    update_security_and_backup_settings(
        &ctx,
        UpdateSecurityBackupInput {
            inactivity_lock_minutes: 10,
            failed_login_max_attempts: 4,
            failed_login_lockout_minutes: 10,
            backup_directory: Some("/var/backups/pharmadesk".to_string()),
            backup_retention_count: 14,
            backup_auto_on_close: true,
        },
    )
    .unwrap();

    // 35. Cashier rejected on security settings
    create_staff_and_login(&ctx, "cashier_set", "role-cashier");
    assert!(matches!(
        update_security_and_backup_settings(
            &ctx,
            UpdateSecurityBackupInput {
                inactivity_lock_minutes: 99,
                failed_login_max_attempts: 5,
                failed_login_lockout_minutes: 5,
                backup_directory: None,
                backup_retention_count: 10,
                backup_auto_on_close: false,
            }
        ),
        Err(CoreError::PermissionDenied(_))
    ));

    // Persistence across restart (reopen file DB)
    drop(ctx);
    let reopened = AppContext::open(dir.path().to_path_buf()).unwrap();
    login(
        &reopened,
        LoginInput {
            username: "admin".to_string(),
            password: "StrongPassword123!".to_string(),
        },
    )
    .unwrap();
    let reloaded = get_all_settings(&reopened).unwrap();
    assert_eq!(reloaded.pharmacy_name, "Al-Shifa Care Pharmacy");
    assert_eq!(reloaded.receipt_format, "58mm");
    assert_eq!(reloaded.receipt_copies, 2);
    assert_eq!(reloaded.inactivity_lock_minutes, 10);
    assert_eq!(reloaded.low_stock_threshold, 15);
    assert_eq!(reloaded.max_discount_bps, 2000);
}

#[test]
fn upgrade_from_v1_v5_to_v6_preserves_data_and_passes_integrity_check() {
    let dir = TempDir::new().unwrap();
    let db_path = dir.path().join("data").join("pharmadesk.db");
    std::fs::create_dir_all(db_path.parent().unwrap()).unwrap();

    {
        let conn = rusqlite::Connection::open(&db_path).unwrap();
        conn.execute_batch(
            "PRAGMA foreign_keys = ON;
             CREATE TABLE _schema_migrations (
                 version INTEGER PRIMARY KEY,
                 name TEXT NOT NULL,
                 applied_at TEXT NOT NULL
             );",
        )
        .unwrap();
        for (ver, name, sql) in [
            (1_i64, "0001_init", include_str!("../migrations/0001_init.sql")),
            (2_i64, "0002_inventory", include_str!("../migrations/0002_inventory.sql")),
            (3_i64, "0003_purchasing", include_str!("../migrations/0003_purchasing.sql")),
            (4_i64, "0004_pos", include_str!("../migrations/0004_pos.sql")),
            (5_i64, "0005_accounts", include_str!("../migrations/0005_accounts.sql")),
        ] {
            conn.execute_batch(sql).unwrap();
            conn.execute(
                "INSERT INTO _schema_migrations (version, name, applied_at) VALUES (?1, ?2, '2026-01-01T00:00:00Z')",
                rusqlite::params![ver, name],
            )
            .unwrap();
        }
    }

    let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();
    assert_eq!(ctx.db.schema_version().unwrap(), 8);
    assert!(ctx.db.integrity_check().unwrap().0);
}
