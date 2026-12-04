use chrono::{Duration, Utc};
use pharmadesk_core::commands::auth::{
    initialize_pharmacy_and_admin, login, logout, InitializeSetupInput, LoginInput,
};
use pharmadesk_core::commands::inventory::{
    apply_batch_delta_tx, create_batch, create_stock_adjustment, create_stock_transfer,
    get_fefo_suggestions, get_inventory_valuation, list_batches, list_stock_adjustments,
    list_stock_movements, quarantine_batch, restore_quarantined_batch, transition_stock_transfer,
    write_off_batch, BatchFilter, CreateBatchInput, CreateStockAdjustmentInput,
    CreateStockTransferInput, MovementFilter, TransferItemInput,
};
use pharmadesk_core::commands::medicines::{
    commit_medicine_csv, export_medicines_csv, list_medicines, preview_medicine_csv,
    set_medicine_active, upsert_medicine, CommitCsvImportInput, MedicineFilter, UpsertMedicineInput,
};
use pharmadesk_core::commands::taxonomy::{
    delete_taxonomy_record, upsert_category, upsert_generic, upsert_manufacturer, upsert_unit,
    UpsertCategoryInput, UpsertGenericInput, UpsertManufacturerInput, UpsertUnitInput,
};
use pharmadesk_core::domain::inventory::ExpiryState;
use pharmadesk_core::error::CoreError;
use pharmadesk_core::security::hash_password;
use pharmadesk_core::AppContext;
use uuid::Uuid;

fn setup_admin_ctx() -> AppContext {
    let ctx = AppContext::open_in_memory().unwrap();
    initialize_pharmacy_and_admin(
        &ctx,
        InitializeSetupInput {
            pharmacy_name: "Al-Shifa Pharmacy".to_string(),
            owner_name: "Dr. Haroon".to_string(),
            pharmacy_phone: Some("0300-1112233".to_string()),
            pharmacy_address: Some("Lahore".to_string()),
            license_no: None,
            currency_code: Some("PKR".to_string()),
            currency_symbol: Some("Rs.".to_string()),
            timezone: Some("Asia/Karachi".to_string()),
            admin_full_name: "Dr. Haroon".to_string(),
            admin_username: "admin".to_string(),
            admin_password: "StrongPassword123!".to_string(),
        },
    )
    .unwrap();
    ctx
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
fn medicine_taxonomy_crud_duplicate_validation_and_safe_deactivation() {
    let ctx = setup_admin_ctx();

    let cat = upsert_category(
        &ctx,
        UpsertCategoryInput {
            id: None,
            name: "Analgesics".to_string(),
            description: Some("Pain relief".to_string()),
            is_active: Some(true),
        },
    )
    .unwrap();
    let mfr = upsert_manufacturer(
        &ctx,
        UpsertManufacturerInput {
            id: None,
            name: "GSK Pakistan".to_string(),
            country: Some("Pakistan".to_string()),
            contact_info: Some("021-111-475".to_string()),
            address: Some("Karachi".to_string()),
            is_active: Some(true),
        },
    )
    .unwrap();
    let gen = upsert_generic(
        &ctx,
        UpsertGenericInput {
            id: None,
            name: "Paracetamol".to_string(),
            therapeutic_class: Some("Antipyretic".to_string()),
            description: Some("Acetaminophen".to_string()),
            is_active: Some(true),
        },
    )
    .unwrap();
    let unit = upsert_unit(
        &ctx,
        UpsertUnitInput {
            id: None,
            name: "Blister Strip".to_string(),
            abbreviation: "Strip".to_string(),
            conversion_factor: 10,
            is_active: Some(true),
        },
    )
    .unwrap();

    let med = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: None,
            name: "Panadol".to_string(),
            brand_name: Some("Panadol".to_string()),
            generic_id: Some(gen.id.clone()),
            manufacturer_id: Some(mfr.id.clone()),
            category_id: Some(cat.id.clone()),
            dosage_form: Some("Tablet".to_string()),
            strength: Some("500mg".to_string()),
            packaging: Some("10x10".to_string()),
            base_unit_id: Some(unit.id.clone()),
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8964001234567".to_string()),
            default_purchase_price_minor: 3_000,
            default_selling_price_minor: 3_800,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 20,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: Some("Standard tablet".to_string()),
        },
    )
    .unwrap();
    assert_eq!(med.name, "Panadol");

    // Duplicate barcode rejected
    let dup_bc = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: None,
            name: "Calpol".to_string(),
            brand_name: None,
            generic_id: Some(gen.id.clone()),
            manufacturer_id: None,
            category_id: Some(cat.id.clone()),
            dosage_form: Some("Syrup".to_string()),
            strength: Some("120mg/5ml".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(1),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8964001234567".to_string()),
            default_purchase_price_minor: 1_000,
            default_selling_price_minor: 1_200,
            tax_rate_id: None,
            reorder_level: 10,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    );
    assert!(matches!(dup_bc, Err(CoreError::Conflict(_))));

    // Duplicate name + strength rejected
    let dup_name_str = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: None,
            name: "panadol".to_string(),
            brand_name: Some("Other".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: None,
            strength: Some("500MG".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(1),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: None,
            default_purchase_price_minor: 1_000,
            default_selling_price_minor: 1_500,
            tax_rate_id: None,
            reorder_level: 10,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    );
    assert!(matches!(dup_name_str, Err(CoreError::Conflict(_))));

    // Same name with DIFFERENT strength (1000mg) is allowed
    let med_1000 = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: None,
            name: "Panadol".to_string(),
            brand_name: Some("Panadol".to_string()),
            generic_id: Some(gen.id.clone()),
            manufacturer_id: Some(mfr.id.clone()),
            category_id: Some(cat.id.clone()),
            dosage_form: Some("Tablet".to_string()),
            strength: Some("1000mg".to_string()),
            packaging: None,
            base_unit_id: Some(unit.id.clone()),
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8964001234599".to_string()),
            default_purchase_price_minor: 5_000,
            default_selling_price_minor: 6_200,
            tax_rate_id: None,
            reorder_level: 15,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();
    assert_eq!(med_1000.strength.as_deref(), Some("1000mg"));

    // Referenced category cannot be deleted, must be deactivated instead
    assert!(matches!(
        delete_taxonomy_record(&ctx, "category", &cat.id),
        Err(CoreError::Conflict(_))
    ));
    let deactivated_cat = upsert_category(
        &ctx,
        UpsertCategoryInput {
            id: Some(cat.id.clone()),
            name: cat.name,
            description: cat.description,
            is_active: Some(false),
        },
    )
    .unwrap();
    assert!(!deactivated_cat.is_active);

    // Unreferenced category CAN be deleted cleanly
    let temp_cat = upsert_category(
        &ctx,
        UpsertCategoryInput {
            id: None,
            name: "Temporary Cat".to_string(),
            description: None,
            is_active: Some(true),
        },
    )
    .unwrap();
    delete_taxonomy_record(&ctx, "category", &temp_cat.id).unwrap();

    // Medicine search & deactivate
    let deactivated_med = set_medicine_active(&ctx, &med.id, false).unwrap();
    assert!(!deactivated_med.is_active);
    let active_only = list_medicines(
        &ctx,
        MedicineFilter {
            is_active: Some(true),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(active_only.len(), 1);
    assert_eq!(active_only[0].id, med_1000.id);
}

#[test]
fn multi_batch_fefo_adjustments_valuation_and_expiry_lifecycle() {
    let ctx = setup_admin_ctx();

    let med = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: None,
            name: "Augmentin".to_string(),
            brand_name: Some("Augmentin".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: Some("cat-tablets".to_string()),
            dosage_form: Some("Tablet".to_string()),
            strength: Some("625mg".to_string()),
            packaging: None,
            base_unit_id: Some("unit-tablet".to_string()),
            pack_size: Some(6),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8964009990001".to_string()),
            default_purchase_price_minor: 20_000,
            default_selling_price_minor: 25_000,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 10,
            prescription_type: "RX".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();

    // Create 4 batches: expired, quarantined near-expiry, sellable near-expiry (20d), sellable later (180d)
    let b_expired = create_batch(
        &ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "EXP-01".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(-10),
            purchase_cost_minor: 18_000,
            selling_price_minor: 24_000,
            initial_quantity: 5,
            supplier_id: None,
            notes: Some("Expired lot found in audit".to_string()),
        },
    )
    .unwrap();

    let b_quar = create_batch(
        &ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "QUAR-01".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(15),
            purchase_cost_minor: 19_000,
            selling_price_minor: 24_000,
            initial_quantity: 8,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();
    quarantine_batch(&ctx, &b_quar.id, "Damaged outer carton").unwrap();

    let b_near = create_batch(
        &ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "NEAR-01".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(20),
            purchase_cost_minor: 20_000,
            selling_price_minor: 25_000,
            initial_quantity: 10,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();

    let b_far = create_batch(
        &ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "FAR-01".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(180),
            purchase_cost_minor: 21_000,
            selling_price_minor: 26_000,
            initial_quantity: 20,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();

    // FEFO suggestion for 15 units must exclude expired & quarantined and take 10 from NEAR-01 + 5 from FAR-01
    let fefo = get_fefo_suggestions(&ctx, &med.id, None, 15, None).unwrap();
    assert_eq!(fefo.len(), 2);
    assert_eq!(fefo[0].batch_id, b_near.id);
    assert_eq!(fefo[0].suggested_qty, 10);
    assert_eq!(fefo[1].batch_id, b_far.id);
    assert_eq!(fefo[1].suggested_qty, 5);

    // Valuation check (must use purchase_cost_minor, NOT selling_price_minor!)
    // Sellable = 10*20000 + 20*21000 = 200000 + 420000 = 620000
    // NearExpiry = 10*20000 = 200000
    // Expired = 5*18000 = 90000
    // Quarantined = 8*19000 = 152000
    let val = get_inventory_valuation(&ctx, Some(90)).unwrap();
    assert_eq!(val.total_sellable_qty, 30);
    assert_eq!(val.total_sellable_cost_minor, 620_000);
    assert_eq!(val.near_expiry_qty, 10);
    assert_eq!(val.near_expiry_cost_minor, 200_000);
    assert_eq!(val.expired_qty, 5);
    assert_eq!(val.expired_cost_minor, 90_000);
    assert_eq!(val.quarantined_qty, 8);
    assert_eq!(val.quarantined_cost_minor, 152_000);

    // Stock adjustment requires mandatory reason & prevents negative stock
    let no_reason = create_stock_adjustment(
        &ctx,
        CreateStockAdjustmentInput {
            branch_id: None,
            medicine_id: med.id.clone(),
            batch_id: b_near.id.clone(),
            quantity_delta: -2,
            reason_code: "DAMAGE".to_string(),
            notes: " ".to_string(),
        },
    );
    assert!(matches!(no_reason, Err(CoreError::Validation(_))));

    let neg_stock = create_stock_adjustment(
        &ctx,
        CreateStockAdjustmentInput {
            branch_id: None,
            medicine_id: med.id.clone(),
            batch_id: b_near.id.clone(),
            quantity_delta: -11,
            reason_code: "COUNT_VARIANCE".to_string(),
            notes: "Over-deduction test".to_string(),
        },
    );
    assert!(matches!(neg_stock, Err(CoreError::Validation(_))));

    // Valid adjustment: -3 from NEAR-01 -> 7 remaining, immutable movement recorded
    create_stock_adjustment(
        &ctx,
        CreateStockAdjustmentInput {
            branch_id: None,
            medicine_id: med.id.clone(),
            batch_id: b_near.id.clone(),
            quantity_delta: -3,
            reason_code: "DAMAGE".to_string(),
            notes: "3 tablets crushed".to_string(),
        },
    )
    .unwrap();

    let adjs = list_stock_adjustments(&ctx).unwrap();
    assert_eq!(adjs.len(), 1);
    assert_eq!(adjs[0].quantity_delta, -3);

    let movs = list_stock_movements(
        &ctx,
        MovementFilter {
            batch_id: Some(b_near.id.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(movs.len(), 2);
    assert_eq!(movs[0].movement_type, "ADJUSTMENT_OUT");
    assert_eq!(movs[0].previous_quantity, 10);
    assert_eq!(movs[0].balance_after, 7);

    // Concurrent/atomic transaction rollback check: deducting more than 7 fails
    let branch_id = ctx.session.require_authenticated().unwrap().branch_id;
    let over_deduct = ctx.db.with_tx(|tx| {
        apply_batch_delta_tx(tx, &b_near.id, &branch_id, -8, false)
    });
    assert!(over_deduct.is_err());

    // Inventory staff can release quarantine, but CANNOT write off expired stock
    create_staff_and_login(&ctx, "inv_staff", "role-inventory");
    let released = restore_quarantined_batch(&ctx, &b_quar.id, "Outer box replaced").unwrap();
    assert_eq!(released.status, "ACTIVE");
    assert_eq!(released.expiry_state, ExpiryState::NearExpiry);

    let wo_denied = write_off_batch(&ctx, &b_expired.id, None, "Expired disposal");
    assert!(matches!(wo_denied, Err(CoreError::PermissionDenied(_))));

    // Log back in as admin -> write off expired batch -> qty zeroed + EXPIRED_WRITEOFF movement
    logout(&ctx).unwrap();
    login(
        &ctx,
        LoginInput {
            username: "admin".to_string(),
            password: "StrongPassword123!".to_string(),
        },
    )
    .unwrap();

    let written_off = write_off_batch(&ctx, &b_expired.id, None, "Incineration disposal").unwrap();
    assert_eq!(written_off.status, "WRITTEN_OFF");
    assert_eq!(written_off.quantity_on_hand, 0);

    let wo_movs = list_stock_movements(
        &ctx,
        MovementFilter {
            batch_id: Some(b_expired.id.clone()),
            movement_type: Some("EXPIRED_WRITEOFF".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(wo_movs.len(), 1);
    assert_eq!(wo_movs[0].quantity_delta, -5);
    assert_eq!(wo_movs[0].balance_after, 0);

    // Cashier cannot mutate medicines or inventory
    create_staff_and_login(&ctx, "cashier_p3", "role-cashier");
    assert!(matches!(
        create_stock_adjustment(
            &ctx,
            CreateStockAdjustmentInput {
                branch_id: None,
                medicine_id: med.id,
                batch_id: b_far.id,
                quantity_delta: -1,
                reason_code: "OTHER".to_string(),
                notes: "Unauthorized".to_string(),
            },
        ),
        Err(CoreError::PermissionDenied(_))
    ));
}

#[test]
fn stock_transfer_across_branches_lifecycle() {
    let ctx = setup_admin_ctx();

    let main_branch_id = ctx.session.require_authenticated().unwrap().branch_id;
    let second_branch_id = Uuid::new_v4().to_string();
    let now = Utc::now().to_rfc3339();
    ctx.db
        .with_tx(|tx| {
            let ph_id: String =
                tx.query_row("SELECT id FROM pharmacies LIMIT 1", [], |r| r.get(0))?;
            tx.execute(
                "INSERT INTO branches (id, pharmacy_id, code, name, is_default, is_active, created_at)
                 VALUES (?1, ?2, 'BR2', 'Gulberg Branch', 0, 1, ?3)",
                rusqlite::params![second_branch_id, ph_id, now],
            )?;
            Ok(())
        })
        .unwrap();

    let med = upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: None,
            name: "Brufen".to_string(),
            brand_name: None,
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: Some("Tablet".to_string()),
            strength: Some("400mg".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: None,
            default_purchase_price_minor: 5_000,
            default_selling_price_minor: 7_000,
            tax_rate_id: None,
            reorder_level: 10,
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
            branch_id: Some(main_branch_id.clone()),
            batch_number: "BRU-100".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(365),
            purchase_cost_minor: 5_000,
            selling_price_minor: 7_000,
            initial_quantity: 50,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();

    let transfer = create_stock_transfer(
        &ctx,
        CreateStockTransferInput {
            from_branch_id: main_branch_id.clone(),
            to_branch_id: second_branch_id.clone(),
            notes: Some("Replenish Gulberg branch".to_string()),
            items: vec![TransferItemInput {
                medicine_id: med.id.clone(),
                batch_id: batch.id.clone(),
                quantity: 20,
            }],
        },
    )
    .unwrap();
    assert_eq!(transfer.status, "DRAFT");

    let approved = transition_stock_transfer(&ctx, &transfer.id, "APPROVE").unwrap();
    assert_eq!(approved.status, "APPROVED");

    let in_transit = transition_stock_transfer(&ctx, &transfer.id, "DISPATCH").unwrap();
    assert_eq!(in_transit.status, "IN_TRANSIT");

    // Source branch should now have 30 units
    let src_batches = list_batches(
        &ctx,
        BatchFilter {
            branch_id: Some(main_branch_id.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(src_batches[0].quantity_on_hand, 30);

    let received = transition_stock_transfer(&ctx, &transfer.id, "RECEIVE").unwrap();
    assert_eq!(received.status, "RECEIVED");

    // Destination branch should now have 20 units
    let dst_batches = list_batches(
        &ctx,
        BatchFilter {
            branch_id: Some(second_branch_id),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(dst_batches.len(), 1);
    assert_eq!(dst_batches[0].quantity_on_hand, 20);
}

#[test]
fn csv_import_preview_atomic_commit_and_export() {
    let ctx = setup_admin_ctx();

    // Existing medicine to test duplicate detection
    upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: None,
            sku: None,
            name: "Disprin".to_string(),
            brand_name: None,
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: Some("Tablet".to_string()),
            strength: Some("300mg".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("111222333".to_string()),
            default_purchase_price_minor: 200,
            default_selling_price_minor: 300,
            tax_rate_id: None,
            reorder_level: 10,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();

    let csv_data = "\
name,brand_name,generic_name,manufacturer_name,category_name,dosage_form,strength,unit_name,pack_size,barcode,purchase_price,selling_price,reorder_level,prescription_type
Risek,Risek,Omeprazole,Getz Pharma,Tablets & Capsules,Capsule,20mg,Capsule,14,8964007771111,180.50,230.00,15,RX
Disprin,Disprin,Aspirin,Reckitt,Tablets & Capsules,Tablet,300mg,Tablet,10,111222333,2.00,3.00,10,OTC
BadMed,,,,,,10mg,,1,999,-5.00,10.00,5,OTC
BadRx,,Test,,,,,1,998,10.00,12.00,5,INVALID";

    let preview = preview_medicine_csv(&ctx, csv_data).unwrap();
    assert_eq!(preview.total_rows, 4);
    assert_eq!(preview.valid_rows.len(), 1);
    assert_eq!(preview.duplicate_rows.len(), 1);
    assert_eq!(preview.invalid_rows.len(), 2);
    assert_eq!(preview.valid_rows[0].default_purchase_price_minor, 18_050);

    let summary = commit_medicine_csv(
        &ctx,
        CommitCsvImportInput {
            rows: preview.valid_rows,
            skip_duplicates: true,
        },
    )
    .unwrap();
    assert_eq!(summary.imported_count, 1);

    let exported = export_medicines_csv(&ctx, MedicineFilter::default()).unwrap();
    assert!(exported.contains("Risek"));
    assert!(exported.contains("180.50"));
    assert!(exported.contains("Disprin"));
}
