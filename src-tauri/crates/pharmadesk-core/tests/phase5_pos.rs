use chrono::{Duration, Utc};
use pharmadesk_core::commands::auth::{
    initialize_pharmacy_and_admin, login, logout, InitializeSetupInput, LoginInput,
};
use pharmadesk_core::commands::inventory::{
    apply_batch_delta_tx, create_batch, quarantine_batch, BatchFilter, CreateBatchInput,
    list_batches,
};
use pharmadesk_core::commands::medicines::{upsert_medicine, UpsertMedicineInput};
use pharmadesk_core::commands::pos::{
    cancel_held_sale, checkout_sale, close_cash_session, create_quick_customer, hold_sale,
    list_held_sales, lookup_pos_barcode, open_cash_session, resume_held_sale, search_pos_medicines,
    CheckoutItemInput, CheckoutPaymentInput, CheckoutSaleInput, HoldSaleInput,
};
use pharmadesk_core::commands::sales_returns::{
    create_sales_return, get_sale_detail, get_sale_receipt, list_sales, list_sales_returns,
    reprint_sale_receipt, CreateSalesReturnInput, EscPosPrinterTransport, LocalPrinterGateway,
    SalesHistoryFilter, SalesReturnItemInput,
};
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

fn seed_medicine_with_batches(ctx: &AppContext) -> (String, String, String, String, String) {
    let med = upsert_medicine(
        ctx,
        UpsertMedicineInput {
            id: None,
            sku: Some("SKU-PAN-500".to_string()),
            name: "Panadol".to_string(),
            brand_name: Some("Panadol".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: Some("cat-tablets".to_string()),
            dosage_form: Some("Tablet".to_string()),
            strength: Some("500mg".to_string()),
            packaging: None,
            base_unit_id: Some("unit-tablet".to_string()),
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8964001001001".to_string()),
            default_purchase_price_minor: 3_000,
            default_selling_price_minor: 5_000,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 10,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();

    let b_expired = create_batch(
        ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "PAN-EXP".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(-5),
            purchase_cost_minor: 2_800,
            selling_price_minor: 5_000,
            initial_quantity: 10,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();

    let b_quar = create_batch(
        ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "PAN-QUAR".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(30),
            purchase_cost_minor: 2_900,
            selling_price_minor: 5_000,
            initial_quantity: 10,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();
    quarantine_batch(ctx, &b_quar.id, "Damaged seal").unwrap();

    let b_fefo = create_batch(
        ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "PAN-FEFO".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(45),
            purchase_cost_minor: 3_000,
            selling_price_minor: 5_000,
            initial_quantity: 10,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();

    let b_later = create_batch(
        ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: "PAN-LATE".to_string(),
            manufacturing_date: None,
            expiry_date: date_offset(200),
            purchase_cost_minor: 3_200,
            selling_price_minor: 5_000,
            initial_quantity: 20,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();

    (med.id, b_expired.id, b_quar.id, b_fefo.id, b_later.id)
}

#[test]
fn pos_search_barcode_fefo_eligibility_and_stock_guards() {
    let ctx = setup_admin_ctx();
    let (med_id, b_exp, b_quar, b_fefo, b_later) = seed_medicine_with_batches(&ctx);

    // 1. Barcode & medicine lookup
    let by_bc = lookup_pos_barcode(&ctx, "8964001001001", None).unwrap();
    assert_eq!(by_bc.medicine_id, med_id);
    // 2. FEFO batch selection excludes expired & quarantined and puts PAN-FEFO first
    assert_eq!(by_bc.eligible_batches.len(), 2);
    assert_eq!(by_bc.eligible_batches[0].batch_id, b_fefo);
    assert!(by_bc.eligible_batches[0].is_fefo_recommended);
    assert_eq!(by_bc.eligible_batches[1].batch_id, b_later);
    assert!(!by_bc.eligible_batches[1].is_fefo_recommended);
    assert_eq!(by_bc.total_available_qty, 30);

    let search_res = search_pos_medicines(&ctx, "Pan", None).unwrap();
    assert_eq!(search_res.len(), 1);
    assert!(lookup_pos_barcode(&ctx, "0000000000", None).is_err());

    let cs = open_cash_session(&ctx, None, 10_000, None).unwrap();

    // 3. Expired batch rejection
    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                prescription_id: None,
                idempotency_key: "sale-exp".to_string(),
                branch_id: None,
customer_id: None,
                cash_session_id: Some(cs.id.clone()),
                held_sale_id: None,
                invoice_discount_minor: None,
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                    medicine_id: med_id.clone(),
                    batch_id: b_exp,
                    quantity: 1,
                    discount_minor: None,
                    discount_bps: None,
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 5_000,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // 4. Quarantined batch rejection
    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                prescription_id: None,
                idempotency_key: "sale-quar".to_string(),
                branch_id: None,
customer_id: None,
                cash_session_id: Some(cs.id.clone()),
                held_sale_id: None,
                invoice_discount_minor: None,
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                    medicine_id: med_id.clone(),
                    batch_id: b_quar,
                    quantity: 1,
                    discount_minor: None,
                    discount_bps: None,
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 5_000,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // 5. Insufficient stock rejection (PAN-FEFO has 10; request 11)
    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                prescription_id: None,
                idempotency_key: "sale-insuff".to_string(),
                branch_id: None,
customer_id: None,
                cash_session_id: Some(cs.id),
                held_sale_id: None,
                invoice_discount_minor: None,
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                    medicine_id: med_id,
                    batch_id: b_fefo,
                    quantity: 11,
                    discount_minor: None,
                    discount_bps: None,
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 55_000,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::Validation(_))
    ));
}

#[test]
fn pos_payments_split_credit_idempotency_rollback_and_accounting_balance() {
    let ctx = setup_admin_ctx();
    let (med_id, _, _, b_fefo, b_later) = seed_medicine_with_batches(&ctx);
    let cs = open_cash_session(&ctx, None, 100_000, Some("Morning shift")).unwrap();
    let cust = create_quick_customer(&ctx, "Tariq Khan", Some("0300-9998877"), 20_000).unwrap();

    // 6. Successful cash sale (2 units @ 5_000 = 10_000, tendered 12_000 -> change 2_000)
    let cash_sale = checkout_sale(
        &ctx,
        CheckoutSaleInput {
                prescription_id: None,
            idempotency_key: "sale-cash-1".to_string(),
            branch_id: None,
            customer_id: None,
            cash_session_id: Some(cs.id.clone()),
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_fefo.clone(),
                quantity: 2,
                discount_minor: None,
                discount_bps: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 12_000,
                reference_no: None,
            }],
        },
    )
    .unwrap();
    assert_eq!(cash_sale.total_minor, 10_000);
    assert_eq!(cash_sale.change_minor, 2_000);
    assert_eq!(cash_sale.total_cost_minor, 6_000);
    assert_eq!(cash_sale.items[0].medicine_name, "Panadol");
    assert_eq!(cash_sale.items[0].batch_number, "PAN-FEFO");

    // 11. Duplicate idempotency request blocked without deducting stock
    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                prescription_id: None,
                idempotency_key: "sale-cash-1".to_string(),
                branch_id: None,
customer_id: None,
                cash_session_id: Some(cs.id.clone()),
                held_sale_id: None,
                invoice_discount_minor: None,
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                    medicine_id: med_id.clone(),
                    batch_id: b_fefo.clone(),
                    quantity: 2,
                    discount_minor: None,
                    discount_bps: None,
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 10_000,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::Conflict(_))
    ));

    // 7. Successful card sale (1 unit = 5_000)
    let card_sale = checkout_sale(
        &ctx,
        CheckoutSaleInput {
                prescription_id: None,
            idempotency_key: "sale-card-1".to_string(),
            branch_id: None,
            customer_id: None,
            cash_session_id: Some(cs.id.clone()),
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_fefo.clone(),
                quantity: 1,
                discount_minor: None,
                discount_bps: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CARD".to_string(),
                amount_minor: 5_000,
                reference_no: Some("POS-AUTH-77".to_string()),
            }],
        },
    )
    .unwrap();
    assert_eq!(card_sale.paid_minor, 5_000);

    // 8 & 9. Split payment + Authorized credit sale (4 units = 20_000: 10_000 Cash + 5_000 Card + 5_000 Credit)
    let split_sale = checkout_sale(
        &ctx,
        CheckoutSaleInput {
                prescription_id: None,
            idempotency_key: "sale-split-1".to_string(),
            branch_id: None,
            customer_id: Some(cust.id.clone()),
            cash_session_id: Some(cs.id.clone()),
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_fefo.clone(),
                quantity: 4,
                discount_minor: None,
                discount_bps: None,
            }],
            payments: vec![
                CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 10_000,
                    reference_no: None,
                },
                CheckoutPaymentInput {
                    payment_method: "CARD".to_string(),
                    amount_minor: 5_000,
                    reference_no: Some("TXN-22".to_string()),
                },
                CheckoutPaymentInput {
                    payment_method: "CREDIT".to_string(),
                    amount_minor: 5_000,
                    reference_no: None,
                },
            ],
        },
    )
    .unwrap();
    assert_eq!(split_sale.total_minor, 20_000);
    assert_eq!(split_sale.paid_minor, 15_000);
    assert_eq!(split_sale.balance_due_minor, 5_000);

    // 13. Rollback on payment failure after valid stock check (2 units = 10_000, only 5_000 paid -> full rollback!)
    let batches_before = list_batches(&ctx, BatchFilter { medicine_id: Some(med_id.clone()), ..Default::default() }).unwrap();
    let fefo_before = batches_before.iter().find(|b| b.id == b_fefo).unwrap().quantity_on_hand;
    assert_eq!(fefo_before, 3); // 10 - 2 - 1 - 4 = 3 left

    assert!(checkout_sale(
        &ctx,
        CheckoutSaleInput {
                prescription_id: None,
            idempotency_key: "sale-rollback".to_string(),
            branch_id: None,
            customer_id: None,
            cash_session_id: Some(cs.id.clone()),
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_fefo.clone(),
                quantity: 2,
                discount_minor: None,
                discount_bps: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 5_000, // insufficient
                reference_no: None,
            }],
        },
    )
    .is_err());

    let batches_after = list_batches(&ctx, BatchFilter { medicine_id: Some(med_id.clone()), ..Default::default() }).unwrap();
    let fefo_after = batches_after.iter().find(|b| b.id == b_fefo).unwrap().quantity_on_hand;
    assert_eq!(fefo_after, 3); // rolled back cleanly!

    // 12. Concurrent stock deduction protection: 3 left in b_fefo; sell 2, then attempting 2 fails
    let branch_id = ctx.session.require_authenticated().unwrap().branch_id;
    ctx.db
        .with_tx(|tx| apply_batch_delta_tx(tx, &b_fefo, &branch_id, -2, false))
        .unwrap();
    assert!(ctx
        .db
        .with_tx(|tx| apply_batch_delta_tx(tx, &b_fefo, &branch_id, -2, false))
        .is_err());

    // Verify historical sale snapshot does NOT mutate when medicine name changes!
    upsert_medicine(
        &ctx,
        UpsertMedicineInput {
            id: Some(med_id.clone()),
            sku: Some("SKU-PAN-500".to_string()),
            name: "Panadol Renamed".to_string(),
            brand_name: Some("Panadol".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: Some("cat-tablets".to_string()),
            dosage_form: Some("Tablet".to_string()),
            strength: Some("500mg".to_string()),
            packaging: None,
            base_unit_id: Some("unit-tablet".to_string()),
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8964001001001".to_string()),
            default_purchase_price_minor: 4_000,
            default_selling_price_minor: 6_000,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 10,
            prescription_type: "OTC".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();
    let historical = get_sale_detail(&ctx, &cash_sale.id).unwrap();
    assert_eq!(historical.items[0].medicine_name, "Panadol");
    assert_eq!(historical.items[0].unit_price_minor, 5_000);

    // 25. Receipt generation (58mm, 80mm, A4) & local printer abstraction failure check
    let rec58 = get_sale_receipt(&ctx, &split_sale.id, Some("58mm")).unwrap();
    assert_eq!(rec58.format, "58mm");
    assert!(rec58.thermal_text.contains(&split_sale.invoice_number));
    assert!(rec58.thermal_text.contains("Due:"));
    let reprinted = reprint_sale_receipt(&ctx, &split_sale.id, Some("A4")).unwrap();
    assert_eq!(reprinted.format, "A4");

    let printer = LocalPrinterGateway;
    assert!(matches!(
        printer.write_bytes("COM9", rec58.thermal_text.as_bytes()),
        Err(CoreError::NotFound(_))
    ));

    // 22 & 23. Cash session closing & cash variance calculation
    // Opening: 100_000 + net cash sales (10_000 + 10_000 = 20_000) = 120_000 expected
    // Count 119_500 -> variance -500
    let closed = close_cash_session(&ctx, &cs.id, 119_500, Some("Short Rs. 5.00")).unwrap();
    assert_eq!(closed.status, "CLOSED");
    assert_eq!(closed.expected_cash_minor, 120_000);
    assert_eq!(closed.variance_minor, Some(-500));

    // 10 & 24. RBAC: Cashier cannot authorize credit, apply discount, or issue refunds
    create_staff_and_login(&ctx, "cashier_p5", "role-cashier");
    open_cash_session(&ctx, None, 10_000, None).unwrap();

    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                prescription_id: None,
                idempotency_key: "cashier-credit-deny".to_string(),
                branch_id: None,
customer_id: Some(cust.id),
                cash_session_id: None,
                held_sale_id: None,
                invoice_discount_minor: None,
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                    medicine_id: med_id.clone(),
                    batch_id: b_later.clone(),
                    quantity: 1,
                    discount_minor: None,
                    discount_bps: None,
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CREDIT".to_string(),
                    amount_minor: 5_000,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::PermissionDenied(_))
    ));

    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                prescription_id: None,
                idempotency_key: "cashier-disc-deny".to_string(),
                branch_id: None,
customer_id: None,
                cash_session_id: None,
                held_sale_id: None,
                invoice_discount_minor: Some(500),
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                    medicine_id: med_id,
                    batch_id: b_later,
                    quantity: 1,
                    discount_minor: None,
                    discount_bps: None,
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 4_500,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::PermissionDenied(_))
    ));

    assert!(matches!(
        create_sales_return(
            &ctx,
            CreateSalesReturnInput {
                idempotency_key: "cashier-ret-deny".to_string(),
                original_sale_id: cash_sale.id,
                cash_session_id: None,
                refund_method: "CASH".to_string(),
                reason_code: None,
                reason: "Unauthorized refund".to_string(),
                items: vec![SalesReturnItemInput {
                    sale_item_id: cash_sale.items[0].id.clone(),
                    quantity: 1,
                    restock_action: Some("RESTOCK".to_string()),
                }],
            }
        ),
        Err(CoreError::PermissionDenied(_))
    ));

    // Verify full double-entry accounting balance: SUM(DEBIT) == SUM(CREDIT)
    let conn = ctx.db.lock_conn().unwrap();
    let (debits, credits): (i64, i64) = conn
        .query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN entry_type = 'DEBIT' THEN amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN entry_type = 'CREDIT' THEN amount_minor ELSE 0 END), 0)
             FROM financial_transactions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert!(debits > 0);
    assert_eq!(debits, credits);
}

#[test]
fn pos_held_sales_returns_restock_quarantine_and_refund_accounting() {
    let ctx = setup_admin_ctx();
    let (med_id, _, _, b_fefo, b_later) = seed_medicine_with_batches(&ctx);
    let cs = open_cash_session(&ctx, None, 50_000, None).unwrap();

    // 14. Hold sale does NOT deduct stock
    let held = hold_sale(
        &ctx,
        HoldSaleInput {
            hold_reference: "Patient waiting at counter".to_string(),
            customer_id: None,
            invoice_discount_minor: Some(0),
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_later.clone(),
                quantity: 5,
                discount_minor: None,
                discount_bps: None,
            }],
        },
    )
    .unwrap();
    let batches_mid = list_batches(&ctx, BatchFilter { medicine_id: Some(med_id.clone()), ..Default::default() }).unwrap();
    assert_eq!(batches_mid.iter().find(|b| b.id == b_later).unwrap().quantity_on_hand, 20);

    // 15. Resume held sale revalidates stock & completes checkout, preventing duplicate resume
    let resumed = resume_held_sale(&ctx, &held.id).unwrap();
    assert!(resumed.validated_items[0].stock_ok);

    let completed = checkout_sale(
        &ctx,
        CheckoutSaleInput {
                prescription_id: None,
            idempotency_key: "from-held-1".to_string(),
            branch_id: None,
            customer_id: None,
            cash_session_id: Some(cs.id.clone()),
            held_sale_id: Some(held.id.clone()),
            invoice_discount_minor: Some(0),
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_later.clone(),
                quantity: 5,
                discount_minor: None,
                discount_bps: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 25_000,
                reference_no: None,
            }],
        },
    )
    .unwrap();
    assert!(list_held_sales(&ctx).unwrap().is_empty());
    assert!(matches!(
        resume_held_sale(&ctx, &held.id),
        Err(CoreError::Conflict(_))
    ));

    // Hold + cancel test
    let held2 = hold_sale(
        &ctx,
        HoldSaleInput {
            hold_reference: "Abandoned cart".to_string(),
            customer_id: None,
            invoice_discount_minor: None,
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_fefo.clone(),
                quantity: 1,
                discount_minor: None,
                discount_bps: None,
            }],
        },
    )
    .unwrap();
    cancel_held_sale(&ctx, &held2.id, "Customer left").unwrap();

    // 16 & 20. Partial return (2 units RESTOCKED, 1 unit QUARANTINED)
    let ret1 = create_sales_return(
        &ctx,
        CreateSalesReturnInput {
            idempotency_key: "sret-1".to_string(),
            original_sale_id: completed.id.clone(),
            cash_session_id: Some(cs.id.clone()),
            refund_method: "CASH".to_string(),
            reason_code: Some("CUSTOMER_RETURN".to_string()),
            reason: "2 good strips restocked".to_string(),
            items: vec![SalesReturnItemInput {
                sale_item_id: completed.items[0].id.clone(),
                quantity: 2,
                restock_action: Some("RESTOCK".to_string()),
            }],
        },
    )
    .unwrap();
    assert_eq!(ret1.total_refund_minor, 10_000);
    // b_later was 15 after selling 5 -> +2 restocked = 17
    let batches_after_r1 = list_batches(&ctx, BatchFilter { medicine_id: Some(med_id.clone()), ..Default::default() }).unwrap();
    assert_eq!(batches_after_r1.iter().find(|b| b.id == b_later).unwrap().quantity_on_hand, 17);

    // 19. Return of depleted batch: deplete remaining 10 of b_fefo after selling 10, then return 2 RESTOCK -> restores 2
    let full_fefo_sale = checkout_sale(
        &ctx,
        CheckoutSaleInput {
                prescription_id: None,
            idempotency_key: "sale-deplete-fefo".to_string(),
            branch_id: None,
            customer_id: None,
            cash_session_id: Some(cs.id.clone()),
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                    prescription_item_id: None,
                medicine_id: med_id.clone(),
                batch_id: b_fefo.clone(),
                quantity: 10,
                discount_minor: None,
                discount_bps: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 50_000,
                reference_no: None,
            }],
        },
    )
    .unwrap();
    assert_eq!(
        list_batches(&ctx, BatchFilter { medicine_id: Some(med_id.clone()), ..Default::default() })
            .unwrap()
            .iter()
            .find(|b| b.id == b_fefo)
            .unwrap()
            .quantity_on_hand,
        0
    );

    // Non-restocked (QUARANTINE) return on depleted batch leaves sellable qty at 0!
    create_sales_return(
        &ctx,
        CreateSalesReturnInput {
            idempotency_key: "sret-quar-depleted".to_string(),
            original_sale_id: full_fefo_sale.id.clone(),
            cash_session_id: Some(cs.id.clone()),
            refund_method: "CASH".to_string(),
            reason_code: Some("DAMAGED".to_string()),
            reason: "Crushed blister pack".to_string(),
            items: vec![SalesReturnItemInput {
                sale_item_id: full_fefo_sale.items[0].id.clone(),
                quantity: 2,
                restock_action: Some("QUARANTINE".to_string()),
            }],
        },
    )
    .unwrap();
    assert_eq!(
        list_batches(&ctx, BatchFilter { medicine_id: Some(med_id.clone()), ..Default::default() })
            .unwrap()
            .iter()
            .find(|b| b.id == b_fefo)
            .unwrap()
            .quantity_on_hand,
        0
    );

    // 17 & 18. Complete remaining return on `completed` (3 left) & excess return rejected
    let ret2 = create_sales_return(
        &ctx,
        CreateSalesReturnInput {
            idempotency_key: "sret-2".to_string(),
            original_sale_id: completed.id.clone(),
            cash_session_id: Some(cs.id.clone()),
            refund_method: "CASH".to_string(),
            reason_code: None,
            reason: "Remaining 3 returned".to_string(),
            items: vec![SalesReturnItemInput {
                sale_item_id: completed.items[0].id.clone(),
                quantity: 3,
                restock_action: Some("RESTOCK".to_string()),
            }],
        },
    )
    .unwrap();
    assert_eq!(ret2.total_refund_minor, 15_000);
    assert_eq!(get_sale_detail(&ctx, &completed.id).unwrap().status, "RETURNED");

    assert!(matches!(
        create_sales_return(
            &ctx,
            CreateSalesReturnInput {
                idempotency_key: "sret-excess".to_string(),
                original_sale_id: completed.id.clone(),
                cash_session_id: Some(cs.id.clone()),
                refund_method: "CASH".to_string(),
                reason_code: None,
                reason: "Excess attempt".to_string(),
                items: vec![SalesReturnItemInput {
                    sale_item_id: completed.items[0].id.clone(),
                    quantity: 1,
                    restock_action: Some("RESTOCK".to_string()),
                }],
            }
        ),
        Err(CoreError::Conflict(_))
    ));

    // Sales history & returns list check
    assert_eq!(list_sales(&ctx, SalesHistoryFilter::default()).unwrap().len(), 2);
    assert_eq!(list_sales_returns(&ctx, Some(&completed.id)).unwrap().len(), 2);

    // 21. Refund accounting reconciliation: SUM(DEBIT) == SUM(CREDIT) & cash session updated
    // Opening 50_000 + cash sales (25_000 + 50_000) - cash refunds (10_000 + 10_000 + 15_000 = 35_000) = 90_000
    let closed = close_cash_session(&ctx, &cs.id, 90_000, None).unwrap();
    assert_eq!(closed.expected_cash_minor, 90_000);
    assert_eq!(closed.variance_minor, Some(0));

    let conn = ctx.db.lock_conn().unwrap();
    let (debits, credits): (i64, i64) = conn
        .query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN entry_type = 'DEBIT' THEN amount_minor ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN entry_type = 'CREDIT' THEN amount_minor ELSE 0 END), 0)
             FROM financial_transactions",
            [],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )
        .unwrap();
    assert_eq!(debits, credits);
}
