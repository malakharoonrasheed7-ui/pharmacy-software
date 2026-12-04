use chrono::{Duration, Utc};
use pharmadesk_core::commands::audit_logs::verify_audit_chain;
use pharmadesk_core::commands::auth::{
    initialize_pharmacy_and_admin, login, logout, InitializeSetupInput, LoginInput,
};
use pharmadesk_core::commands::backup::{
    create_backup, restore_backup, CreateBackupInput, RestoreBackupInput,
};
use pharmadesk_core::commands::customers::{
    collect_customer_payment, reconcile_customer_ledger, upsert_customer,
    CollectCustomerPaymentInput, UpsertCustomerInput,
};
use pharmadesk_core::commands::dashboard::get_dashboard_summary;
use pharmadesk_core::commands::inventory::{list_batches, BatchFilter};
use pharmadesk_core::commands::medicines::{list_medicines, upsert_medicine, MedicineFilter, UpsertMedicineInput};
use pharmadesk_core::commands::pos::{
    checkout_sale, close_cash_session, open_cash_session, search_pos_medicines, CheckoutItemInput,
    CheckoutPaymentInput, CheckoutSaleInput,
};
use pharmadesk_core::commands::reference_catalog::{
    auto_import_bundled_reference_csv_if_empty, clear_reference_catalog,
    get_reference_catalog_stats, import_reference_csv, search_reference_medicines,
};
use pharmadesk_core::commands::purchasing::{
    receive_goods, ReceiveGoodsInput, ReceiveGoodsItemInput,
};
use pharmadesk_core::commands::reports::{export_report, get_accounting_reconciliation, ReportQuery};
use pharmadesk_core::commands::sales_returns::{
    create_sales_return, CreateSalesReturnInput, SalesReturnItemInput,
};
use pharmadesk_core::commands::suppliers::{upsert_supplier, UpsertSupplierInput};
use pharmadesk_core::error::CoreError;
use pharmadesk_core::security::hash_password;
use pharmadesk_core::AppContext;
use tempfile::TempDir;
use uuid::Uuid;

fn date_offset(days: i64) -> String {
    (Utc::now() + Duration::hours(5) + Duration::days(days))
        .format("%Y-%m-%d")
        .to_string()
}

#[test]
fn end_to_end_commercial_pharmacy_lifecycle_offline() {
    let dir = TempDir::new().unwrap();
    let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();

    // 1. Setup pharmacy & owner
    initialize_pharmacy_and_admin(
        &ctx,
        InitializeSetupInput {
            pharmacy_name: "CarePlus Pharmacy".to_string(),
            owner_name: "Dr. Ayesha".to_string(),
            pharmacy_phone: Some("0321-5550101".to_string()),
            pharmacy_address: Some("Gulberg III, Lahore".to_string()),
            license_no: Some("PH-2026-99".to_string()),
            currency_code: Some("PKR".to_string()),
            currency_symbol: Some("Rs.".to_string()),
            timezone: Some("Asia/Karachi".to_string()),
            admin_full_name: "Dr. Ayesha".to_string(),
            admin_username: "owner".to_string(),
            admin_password: "OwnerStrongPassword!1".to_string(),
        },
    )
    .unwrap();

    // 2. Seed Supplier & Medicine
    let supplier = upsert_supplier(
        &ctx,
        UpsertSupplierInput {
            id: None,
            code: None,
            name: "MediLine Distributors".to_string(),
            company_name: None,
            contact_person: None,
            phone: Some("042-35761234".to_string()),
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
            sku: Some("E2E-AMOX-500".to_string()),
            name: "Amoxil 500mg".to_string(),
            brand_name: Some("Amoxil".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: Some("Capsule".to_string()),
            strength: Some("500mg".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8909990001".to_string()),
            default_purchase_price_minor: 1000,
            default_selling_price_minor: 1500,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 5,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();

    // 3. Receive 2 valid batches at different cost/expiry + 1 expired quarantined batch
    receive_goods(
        &ctx,
        ReceiveGoodsInput {
            idempotency_key: "e2e-grn-1".to_string(),
            po_id: None,
            branch_id: None,
            supplier_id: supplier.id,
            supplier_invoice_no: Some("SUP-E2E-1".to_string()),
            received_date: date_offset(0),
            create_invoice: Some(true),
            due_date: None,
            notes: None,
            items: vec![
                ReceiveGoodsItemInput {
                    po_item_id: None,
                    medicine_id: med.id.clone(),
                    batch_number: "EXP-OLD".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(-10), // expired -> quarantined
                    quantity_received: 5,
                    bonus_quantity: Some(0),
                    unit_cost_minor: 900,
                    selling_price_minor: 1500,
                    discount_minor: Some(0),
                    tax_rate_bps: Some(0),
                    allow_expired_quarantine: Some(true),
                },
                ReceiveGoodsItemInput {
                    po_item_id: None,
                    medicine_id: med.id.clone(),
                    batch_number: "FEFO-EARLY".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(45),
                    quantity_received: 4,
                    bonus_quantity: Some(0),
                    unit_cost_minor: 1000,
                    selling_price_minor: 1500,
                    discount_minor: Some(0),
                    tax_rate_bps: Some(0),
                    allow_expired_quarantine: Some(false),
                },
                ReceiveGoodsItemInput {
                    po_item_id: None,
                    medicine_id: med.id.clone(),
                    batch_number: "FEFO-LATER".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(180),
                    quantity_received: 6,
                    bonus_quantity: Some(0),
                    unit_cost_minor: 1200,
                    selling_price_minor: 1500,
                    discount_minor: Some(0),
                    tax_rate_bps: Some(0),
                    allow_expired_quarantine: Some(false),
                },
            ],
        },
    )
    .unwrap();

    let batches = list_batches(
        &ctx,
        BatchFilter {
            medicine_id: Some(med.id.clone()),
            branch_id: None,
            expiry_filter: None,
            search: None,
            warning_days: None,
        },
    )
    .unwrap();
    let expired_batch = batches.iter().find(|b| b.batch_number == "EXP-OLD").unwrap();
    let early_batch = batches.iter().find(|b| b.batch_number == "FEFO-EARLY").unwrap();
    let later_batch = batches.iter().find(|b| b.batch_number == "FEFO-LATER").unwrap();

    // 4. Create Credit Customer + Open Cash Session
    let customer = upsert_customer(
        &ctx,
        UpsertCustomerInput {
            id: None,
            code: None,
            name: "Mr. Bilal".to_string(),
            phone: Some("0300-4445566".to_string()),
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

    let session1 = open_cash_session(&ctx, None, 5000, Some("Morning shift")).unwrap();

    // 5. Expired batch must be blocked at POS
    let expired_err = checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "e2e-expired-attempt".to_string(),
            branch_id: None,
            customer_id: None,
            prescription_id: None,
            cash_session_id: Some(session1.id.clone()),
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med.id.clone(),
                batch_id: expired_batch.id.clone(),
                quantity: 1,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 1500,
                reference_no: None,
            }],
        },
    )
    .unwrap_err();
    assert!(matches!(expired_err, CoreError::Validation(_)));

    // 6. Sale spanning FEFO-EARLY (4 @ cost 1000) + FEFO-LATER (2 @ cost 1200)
    // Total revenue = 6 * 1500 = 9000 (6000 CASH + 3000 CREDIT)
    // Actual COGS = (4 * 1000) + (2 * 1200) = 6400 -> Gross Profit = 2600
    let sale_input = CheckoutSaleInput {
        idempotency_key: "e2e-sale-1".to_string(),
        branch_id: None,
        customer_id: Some(customer.id.clone()),
        prescription_id: None,
        cash_session_id: Some(session1.id.clone()),
        held_sale_id: None,
        invoice_discount_minor: None,
        invoice_discount_bps: None,
        notes: None,
        items: vec![
            CheckoutItemInput {
                medicine_id: med.id.clone(),
                batch_id: early_batch.id.clone(),
                quantity: 4,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: None,
            },
            CheckoutItemInput {
                medicine_id: med.id.clone(),
                batch_id: later_batch.id.clone(),
                quantity: 2,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: None,
            },
        ],
        payments: vec![
            CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 6000,
                reference_no: None,
            },
            CheckoutPaymentInput {
                payment_method: "CREDIT".to_string(),
                amount_minor: 3000,
                reference_no: None,
            },
        ],
    };
    let sale = checkout_sale(&ctx, sale_input.clone()).unwrap();

    // Duplicate idempotency_key is blocked without double-deducting stock
    let dup_err = checkout_sale(&ctx, sale_input).unwrap_err();
    assert!(matches!(dup_err, CoreError::Conflict(_)));

    let dash_before_return = get_dashboard_summary(&ctx, None).unwrap();
    assert_eq!(dash_before_return.net_sales_minor, 9000);
    assert_eq!(dash_before_return.gross_profit_minor, Some(2600));

    // 7. Partial Sales Return of 1 unit from FEFO-LATER (refund 1500 CASH, restock 1 unit @ cost 1200)
    create_sales_return(
        &ctx,
        CreateSalesReturnInput {
            idempotency_key: "e2e-ret-1".to_string(),
            original_sale_id: sale.id.clone(),
            cash_session_id: Some(session1.id.clone()),
            refund_method: "CASH".to_string(),
            reason_code: Some("CUSTOMER_RETURN".to_string()),
            reason: "Returned 1 strip".to_string(),
            items: vec![SalesReturnItemInput {
                sale_item_id: sale.items[1].id.clone(),
                quantity: 1,
                restock_action: Some("RESTOCK".to_string()),
            }],
        },
    )
    .unwrap();

    // 8. Close Cash Session (expected cash = 5000 + 6000 - 1500 = 9500) and open a second session
    let closed = close_cash_session(&ctx, &session1.id, 9500, Some("Balanced close")).unwrap();
    assert_eq!(closed.status, "CLOSED");
    assert_eq!(closed.expected_cash_minor, 9500);
    assert_eq!(closed.variance_minor, Some(0));

    let session2 = open_cash_session(&ctx, None, 2000, Some("Evening shift")).unwrap();
    assert_eq!(session2.status, "OPEN");

    // 9. Collect full AR balance (3000) and verify customer ledger + GL accounting reconciliation
    collect_customer_payment(
        &ctx,
        CollectCustomerPaymentInput {
            idempotency_key: "e2e-cust-pay-1".to_string(),
            customer_id: customer.id.clone(),
            payment_date: Some(date_offset(0)),
            payment_method: "CASH".to_string(),
            amount_minor: 3000,
            reference_no: Some("RCPT-3000".to_string()),
            notes: None,
            auto_allocate: Some(true),
            allocations: None,
        },
    )
    .unwrap();

    let cust_recon = reconcile_customer_ledger(&ctx, &customer.id).unwrap();
    assert!(cust_recon.reconciles);
    assert_eq!(cust_recon.ledger_net_balance_minor, 0);

    let acct_recon = get_accounting_reconciliation(&ctx).unwrap();
    assert!(acct_recon.trial_balance_reconciles);
    assert!(acct_recon.balance_sheet_balances);
    assert!(acct_recon.ar_reconciles);
    assert!(acct_recon.ap_reconciles);
    assert_eq!(acct_recon.inventory_variance_minor, 0);

    // Offline CSV export works without network
    let csv_exp = export_report(
        &ctx,
        ReportQuery {
            report_key: "sales_daily".to_string(),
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
    assert!(csv_exp.row_count >= 1);

    // 10. Create Backup -> Mutate DB -> Restore -> Verify Exact Pre-Mutation State & Audit Chain
    let backup = create_backup(
        &ctx,
        Some(CreateBackupInput {
            file_name: Some("e2e_golden.db".to_string()),
            ..Default::default()
        }),
    )
    .unwrap();

    upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: Some("POST-BACKUP-SKU".to_string()),
            name: "Should Disappear After Restore".to_string(),
            brand_name: None,
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: Some("Tablet".to_string()),
            strength: None,
            packaging: None,
            base_unit_id: None,
            pack_size: Some(1),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: None,
            default_purchase_price_minor: 100,
            default_selling_price_minor: 200,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 1,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();

    let restored = restore_backup(
        &ctx,
        RestoreBackupInput {
            backup_path: backup.file_path,
            manifest_path: backup.manifest_path,
            confirm: true,
        },
    )
    .unwrap();
    assert!(restored.restored);

    let post_sku_count: i64 = ctx
        .db
        .with_tx(|tx| {
            let count: i64 = tx.query_row(
                "SELECT COUNT(*) FROM medicines WHERE sku = 'POST-BACKUP-SKU'",
                [],
                |r| r.get(0),
            )?;
            Ok(count)
        })
        .unwrap();
    assert_eq!(post_sku_count, 0);

    let chain = verify_audit_chain(&ctx).unwrap();
    assert!(chain.valid);
    assert!(chain.checked_count >= 5);

    // 11. RBAC Denial Check for Cashier
    logout(&ctx).unwrap();
    let cashier_id = Uuid::new_v4().to_string();
    let hash = hash_password("CashierPass!99").unwrap();
    let now = Utc::now().to_rfc3339();
    ctx.db
        .with_tx(|tx| {
            let branch_id: String =
                tx.query_row("SELECT id FROM branches LIMIT 1", [], |r| r.get(0))?;
            tx.execute(
                "INSERT INTO users (id, branch_id, username, full_name, password_hash, is_active, created_at, updated_at)
                 VALUES (?1, ?2, 'e2e_cashier', 'E2E Cashier', ?3, 1, ?4, ?4)",
                rusqlite::params![cashier_id, branch_id, hash, now],
            )?;
            tx.execute(
                "INSERT INTO user_roles (user_id, role_id) VALUES (?1, 'role-cashier')",
                rusqlite::params![cashier_id],
            )?;
            Ok(())
        })
        .unwrap();

    login(
        &ctx,
        LoginInput {
            username: "e2e_cashier".to_string(),
            password: "CashierPass!99".to_string(),
        },
    )
    .unwrap();
    assert!(matches!(
        create_backup(&ctx, None),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        get_accounting_reconciliation(&ctx),
        Err(CoreError::PermissionDenied(_))
    ));
}

#[test]
fn reference_csv_catalog_stays_isolated_from_pos_and_shop_catalog() {
    let dir = TempDir::new().unwrap();
    let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();
    initialize_pharmacy_and_admin(
        &ctx,
        InitializeSetupInput {
            pharmacy_name: "RefTest Pharmacy".to_string(),
            owner_name: "Dr. Ali".to_string(),
            pharmacy_phone: None,
            pharmacy_address: None,
            license_no: None,
            currency_code: Some("PKR".to_string()),
            currency_symbol: Some("Rs.".to_string()),
            timezone: Some("Asia/Karachi".to_string()),
            admin_full_name: "Dr. Ali".to_string(),
            admin_username: "owner".to_string(),
            admin_password: "StrongPassword!1".to_string(),
        },
    )
    .unwrap();

    let csv = "name,barcode,category,generic_name,dosage_form,strength,pack_size,purchase_price,selling_price,prescription_type\n\
               Global Cefspan 400mg,890555111,Antibiotic,Cefixime,Capsule,400mg,5,320.00,400.00,RX\n\
               Global Zyrtec 10mg,890555222,Antihistamine,Cetirizine,Tablet,10mg,10,90.00,120.00,OTC\n";

    let summary = import_reference_csv(&ctx, csv, false).unwrap();
    assert_eq!(summary.total_rows, 2);
    assert_eq!(summary.inserted_count, 2);

    let stats = get_reference_catalog_stats(&ctx).unwrap();
    assert_eq!(stats.total_count, 2);

    // Search by barcode and by name works in reference catalog
    let by_barcode = search_reference_medicines(&ctx, "890555111").unwrap();
    assert_eq!(by_barcode.len(), 1);
    assert_eq!(by_barcode[0].name, "Global Cefspan 400mg");
    assert_eq!(by_barcode[0].default_selling_price_minor, 40000);

    let by_name = search_reference_medicines(&ctx, "Cetirizine").unwrap();
    assert_eq!(by_name.len(), 1);
    assert_eq!(by_name[0].name, "Global Zyrtec 10mg");

    // CRITICAL: Neither POS nor Shop Medicines list shows unstocked reference medicines
    let shop_meds = list_medicines(&ctx, MedicineFilter::default()).unwrap();
    assert!(shop_meds.is_empty());
    let pos_meds = search_pos_medicines(&ctx, "Cefspan", None).unwrap();
    assert!(pos_meds.is_empty());

    // Clear reference catalog
    let cleared = clear_reference_catalog(&ctx).unwrap();
    assert_eq!(cleared, 2);

    // Real-world Pakistani pharmacy CSV format (BOM, Company, Rs 1,011, Price_After, Pack_Size, duplicates, swapped Availability)
    let pk_csv = "\u{FEFF}Name,Company,Price_before,Discount,Price_After,Pack_Size,Availability\n\
                  Zestril,ICI Pakistan Limited,Rs 202,10% Off,182, 1x14's,Available\n\
                  Zestril,ICI Pakistan Limited,Rs 202,10% Off,182, 1x14's,Available\n\
                  Zocor,OBS,\"Rs 1,011\",10% Off,910, 1x10's,Available\n\
                  ,,,,,,\n\
                  Ulsanic,Highnoon,Rs 159,10% Off,143,Available, 1 x 10's\n";

    let pk_summary = import_reference_csv(&ctx, pk_csv, false).unwrap();
    assert_eq!(pk_summary.inserted_count, 3);
    assert_eq!(pk_summary.skipped_count, 1); // 1 duplicate Zestril skipped (empty row filtered by CSV parser)

    let zocor = search_reference_medicines(&ctx, "Zocor").unwrap();
    assert_eq!(zocor.len(), 1);
    assert_eq!(zocor[0].manufacturer_name.as_deref(), Some("OBS"));
    assert_eq!(zocor[0].default_selling_price_minor, 101100);
    assert_eq!(zocor[0].default_purchase_price_minor, 91000);
    assert_eq!(zocor[0].pack_size, 10);

    let ulsanic = search_reference_medicines(&ctx, "Ulsanic").unwrap();
    assert_eq!(ulsanic.len(), 1);
    assert_eq!(ulsanic[0].pack_size, 10); // extracted from swapped Availability column

    // Auto-import bundled medicines.csv (Netmeds 230MB format) when reference_medicines is empty
    clear_reference_catalog(&ctx).unwrap();
    let bundled_csv = "disease_name,disease_url,med_name,med_url,final_price,price,prescription_required,drug_varient,drug_manufacturer,drug_manufacturer_origin,drug_content,generic_name,img_urls\n\
                       ADHD (7),https://x,Atrest 25mg Tablet 10'S,https://y,₹335.68,MRP ₹381.46  Save 12 %,Rx required,*10 Tablet(s) in a Strip,* Mkt: Centaur Pharmaceuticals Pvt Ltd,* Country of Origin: India,\"Multi\nline description\",Generic Name  Tetrabenazine,https://img\n";
    std::fs::write(ctx.data_dir.join("medicines.csv"), bundled_csv).unwrap();
    let auto_res = auto_import_bundled_reference_csv_if_empty(&ctx).unwrap();
    assert!(auto_res.is_some());
    assert_eq!(auto_res.unwrap().inserted_count, 1);

    let atrest = search_reference_medicines(&ctx, "Tetrabenazine").unwrap();
    assert_eq!(atrest.len(), 1);
    assert_eq!(atrest[0].name, "Atrest 25mg Tablet 10'S");
    assert_eq!(atrest[0].category_name.as_deref(), Some("ADHD"));
    assert_eq!(
        atrest[0].manufacturer_name.as_deref(),
        Some("Centaur Pharmaceuticals Pvt Ltd")
    );
    assert_eq!(atrest[0].generic_name.as_deref(), Some("Tetrabenazine"));
    assert_eq!(atrest[0].default_selling_price_minor, 38146);
    assert_eq!(atrest[0].default_purchase_price_minor, 33568);
    assert_eq!(atrest[0].prescription_type, "RX");
    assert_eq!(atrest[0].pack_size, 10);
}
