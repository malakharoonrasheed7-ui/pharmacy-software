use chrono::{Duration, Utc};
use pharmadesk_core::commands::auth::{
    initialize_pharmacy_and_admin, login, logout, InitializeSetupInput, LoginInput,
};
use pharmadesk_core::commands::inventory::{
    create_stock_adjustment, get_inventory_valuation, list_batches, list_stock_movements,
    BatchFilter, CreateStockAdjustmentInput, MovementFilter,
};
use pharmadesk_core::commands::medicines::{upsert_medicine, UpsertMedicineInput};
use pharmadesk_core::commands::purchasing::{
    cancel_purchase_order, create_invoice_from_grn, create_purchase_return, list_purchase_invoices,
    list_purchase_orders, list_supplier_payments, receive_goods, record_supplier_payment,
    reverse_supplier_payment, submit_purchase_order, upsert_purchase_order,
    CreatePurchaseReturnInput, PurchaseOrderItemInput, PurchaseReturnItemInput, ReceiveGoodsInput,
    ReceiveGoodsItemInput, RecordSupplierPaymentInput, UpsertPurchaseOrderInput,
};
use pharmadesk_core::commands::suppliers::{
    create_supplier_ledger_adjustment, delete_supplier, get_supplier, list_supplier_ledger,
    reconcile_supplier_ledger, set_supplier_active, upsert_supplier,
    SupplierLedgerAdjustmentInput, UpsertSupplierInput,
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
fn supplier_crud_ledger_immutability_and_reconciliation() {
    let ctx = setup_admin_ctx();

    let supp = upsert_supplier(
        &ctx,
        UpsertSupplierInput {
            id: None,
            code: None,
            name: "MediLink Distributors".to_string(),
            company_name: Some("MediLink Pvt Ltd".to_string()),
            contact_person: Some("Tariq Mahmood".to_string()),
            phone: Some("0321-5550011".to_string()),
            email: Some("orders@medilink.pk".to_string()),
            address: Some("Plot 12, Industrial Estate".to_string()),
            city: Some("Lahore".to_string()),
            tax_no: Some("NTN-445566".to_string()),
            opening_balance_minor: Some(50_000),
            notes: Some("Primary distributor".to_string()),
            is_active: Some(true),
        },
    )
    .unwrap();
    assert_eq!(supp.outstanding_balance_minor, 50_000);

    // Ledger adjustment (debit reduces payable by 10_000)
    create_supplier_ledger_adjustment(
        &ctx,
        SupplierLedgerAdjustmentInput {
            supplier_id: supp.id.clone(),
            adjustment_type: "DEBIT_ADJUSTMENT".to_string(),
            amount_minor: 10_000,
            entry_date: Some(date_offset(0)),
            notes: "Agreed opening rebate".to_string(),
        },
    )
    .unwrap();

    let rec = reconcile_supplier_ledger(&ctx, &supp.id).unwrap();
    assert!(rec.reconciles);
    assert_eq!(rec.ledger_net_balance_minor, 40_000);

    let ledger = list_supplier_ledger(&ctx, &supp.id).unwrap();
    assert_eq!(ledger.len(), 2);

    // Supplier ledger cannot be deleted or updated (trigger enforcement)
    {
        let conn = ctx.db.lock_conn().unwrap();
        assert!(conn.execute("DELETE FROM supplier_ledger", []).is_err());
        assert!(conn
            .execute("UPDATE supplier_ledger SET debit_minor = 0", [])
            .is_err());
    }

    // Referenced supplier cannot be deleted; must deactivate instead
    assert!(matches!(
        delete_supplier(&ctx, &supp.id),
        Err(CoreError::Conflict(_))
    ));
    let deact = set_supplier_active(&ctx, &supp.id, false).unwrap();
    assert!(!deact.is_active);
}

#[test]
fn purchase_order_partial_receiving_grn_invoices_payments_and_returns() {
    let ctx = setup_admin_ctx();

    let supp = upsert_supplier(
        &ctx,
        UpsertSupplierInput {
            id: None,
            code: None,
            name: "PharmaSupply Co".to_string(),
            company_name: None,
            contact_person: None,
            phone: Some("0300-8889900".to_string()),
            email: None,
            address: None,
            city: Some("Karachi".to_string()),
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
            sku: None,
            name: "Risek".to_string(),
            brand_name: Some("Risek".to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: Some("cat-tablets".to_string()),
            dosage_form: Some("Capsule".to_string()),
            strength: Some("20mg".to_string()),
            packaging: None,
            base_unit_id: Some("unit-capsule".to_string()),
            pack_size: Some(14),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: Some("8964007778888".to_string()),
            default_purchase_price_minor: 15_000,
            default_selling_price_minor: 20_000,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 10,
            prescription_type: "RX".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();

    // 1. Create Draft PO for 20 units @ 150.00 PKR (15_000 minor)
    let draft_po = upsert_purchase_order(
        &ctx,
        UpsertPurchaseOrderInput {
            id: None,
            supplier_id: supp.id.clone(),
            branch_id: None,
            order_date: date_offset(0),
            expected_date: Some(date_offset(3)),
            notes: Some("Initial stock order".to_string()),
            items: vec![PurchaseOrderItemInput {
                medicine_id: med.id.clone(),
                unit_id: Some("unit-capsule".to_string()),
                ordered_qty: 20,
                unit_cost_minor: 15_000,
                discount_minor: Some(0),
                tax_rate_bps: Some(0),
            }],
        },
    )
    .unwrap();
    assert_eq!(draft_po.status, "DRAFT");
    assert_eq!(draft_po.total_minor, 300_000);

    // Cannot receive goods against DRAFT PO
    assert!(matches!(
        receive_goods(
            &ctx,
            ReceiveGoodsInput {
                idempotency_key: "grn-draft-fail".to_string(),
                supplier_id: supp.id.clone(),
                po_id: Some(draft_po.id.clone()),
                branch_id: None,
                supplier_invoice_no: Some("SUP-INV-001".to_string()),
                received_date: date_offset(0),
                due_date: Some(date_offset(30)),
                create_invoice: Some(true),
                notes: None,
                items: vec![ReceiveGoodsItemInput {
                    po_item_id: Some(draft_po.items[0].id.clone()),
                    medicine_id: med.id.clone(),
                    batch_number: "RSK-01".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(365),
                    quantity_received: 10,
                    bonus_quantity: Some(0),
                    unit_cost_minor: 15_000,
                    selling_price_minor: 20_000,
                    discount_minor: Some(0),
                    tax_rate_bps: Some(0),
                    allow_expired_quarantine: None,
                }],
            },
        ),
        Err(CoreError::Conflict(_))
    ));

    // Submit PO -> ORDERED
    let ordered_po = submit_purchase_order(&ctx, &draft_po.id).unwrap();
    assert_eq!(ordered_po.status, "ORDERED");

    // 2. Partial receive: 12 units (expired batch rejected unless quarantine)
    assert!(matches!(
        receive_goods(
            &ctx,
            ReceiveGoodsInput {
                idempotency_key: "grn-exp-fail".to_string(),
                supplier_id: supp.id.clone(),
                po_id: Some(ordered_po.id.clone()),
                branch_id: None,
                supplier_invoice_no: Some("SUP-INV-001".to_string()),
                received_date: date_offset(0),
                due_date: None,
                create_invoice: Some(true),
                notes: None,
                items: vec![ReceiveGoodsItemInput {
                    po_item_id: Some(ordered_po.items[0].id.clone()),
                    medicine_id: med.id.clone(),
                    batch_number: "RSK-EXP".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(-5),
                    quantity_received: 12,
                    bonus_quantity: None,
                    unit_cost_minor: 15_000,
                    selling_price_minor: 20_000,
                    discount_minor: None,
                    tax_rate_bps: None,
                    allow_expired_quarantine: Some(false),
                }],
            },
        ),
        Err(CoreError::Validation(_))
    ));

    // Valid partial GRN (12 units) -> PO becomes PARTIAL, invoice PINV created (180_000 minor)
    let grn1 = receive_goods(
        &ctx,
        ReceiveGoodsInput {
            idempotency_key: "grn-1".to_string(),
            supplier_id: supp.id.clone(),
            po_id: Some(ordered_po.id.clone()),
            branch_id: None,
            supplier_invoice_no: Some("SUP-INV-100".to_string()),
            received_date: date_offset(0),
            due_date: Some(date_offset(15)),
            create_invoice: Some(true),
            notes: Some("First delivery".to_string()),
            items: vec![ReceiveGoodsItemInput {
                po_item_id: Some(ordered_po.items[0].id.clone()),
                medicine_id: med.id.clone(),
                batch_number: "RSK-100".to_string(),
                manufacturing_date: Some(date_offset(-30)),
                expiry_date: date_offset(365),
                quantity_received: 12,
                bonus_quantity: Some(0),
                unit_cost_minor: 15_000,
                selling_price_minor: 20_000,
                discount_minor: Some(0),
                tax_rate_bps: Some(0),
                allow_expired_quarantine: None,
            }],
        },
    )
    .unwrap();
    assert_eq!(grn1.total_minor, 180_000);
    assert!(grn1.invoice_id.is_some());

    // Duplicate supplier invoice no must be rejected!
    assert!(matches!(
        receive_goods(
            &ctx,
            ReceiveGoodsInput {
                idempotency_key: "grn-dup-sup-inv".to_string(),
                supplier_id: supp.id.clone(),
                po_id: Some(ordered_po.id.clone()),
                branch_id: None,
                supplier_invoice_no: Some("sup-inv-100".to_string()),
                received_date: date_offset(0),
                due_date: None,
                create_invoice: Some(true),
                notes: None,
                items: vec![ReceiveGoodsItemInput {
                    po_item_id: Some(ordered_po.items[0].id.clone()),
                    medicine_id: med.id.clone(),
                    batch_number: "RSK-101".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(365),
                    quantity_received: 8,
                    bonus_quantity: None,
                    unit_cost_minor: 15_000,
                    selling_price_minor: 20_000,
                    discount_minor: None,
                    tax_rate_bps: None,
                    allow_expired_quarantine: None,
                }],
            },
        ),
        Err(CoreError::Conflict(_))
    ));

    // Duplicate idempotency key rejected
    assert!(matches!(
        receive_goods(
            &ctx,
            ReceiveGoodsInput {
                idempotency_key: "grn-1".to_string(),
                supplier_id: supp.id.clone(),
                po_id: None,
                branch_id: None,
                supplier_invoice_no: None,
                received_date: date_offset(0),
                due_date: None,
                create_invoice: Some(false),
                notes: None,
                items: vec![ReceiveGoodsItemInput {
                    po_item_id: None,
                    medicine_id: med.id.clone(),
                    batch_number: "RSK-X".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(365),
                    quantity_received: 1,
                    bonus_quantity: None,
                    unit_cost_minor: 15_000,
                    selling_price_minor: 20_000,
                    discount_minor: None,
                    tax_rate_bps: None,
                    allow_expired_quarantine: None,
                }],
            },
        ),
        Err(CoreError::Conflict(_))
    ));

    // PO is PARTIAL and cannot be cancelled after receiving items
    let pos = list_purchase_orders(&ctx).unwrap();
    assert_eq!(pos[0].status, "PARTIAL");
    assert_eq!(pos[0].items[0].remaining_qty, 8);
    assert!(matches!(
        cancel_purchase_order(&ctx, &ordered_po.id),
        Err(CoreError::Conflict(_))
    ));

    // Over-receiving (attempting 9 when only 8 remain) must fail & roll back cleanly!
    assert!(matches!(
        receive_goods(
            &ctx,
            ReceiveGoodsInput {
                idempotency_key: "grn-over".to_string(),
                supplier_id: supp.id.clone(),
                po_id: Some(ordered_po.id.clone()),
                branch_id: None,
                supplier_invoice_no: Some("SUP-INV-101".to_string()),
                received_date: date_offset(0),
                due_date: None,
                create_invoice: Some(true),
                notes: None,
                items: vec![ReceiveGoodsItemInput {
                    po_item_id: Some(ordered_po.items[0].id.clone()),
                    medicine_id: med.id.clone(),
                    batch_number: "RSK-102".to_string(),
                    manufacturing_date: None,
                    expiry_date: date_offset(365),
                    quantity_received: 9,
                    bonus_quantity: None,
                    unit_cost_minor: 15_000,
                    selling_price_minor: 20_000,
                    discount_minor: None,
                    tax_rate_bps: None,
                    allow_expired_quarantine: None,
                }],
            },
        ),
        Err(CoreError::Validation(_))
    ));

    // Receive remaining 8 units WITHOUT immediate invoice -> PO becomes RECEIVED; create invoice afterward
    let grn2 = receive_goods(
        &ctx,
        ReceiveGoodsInput {
            idempotency_key: "grn-2".to_string(),
            supplier_id: supp.id.clone(),
            po_id: Some(ordered_po.id.clone()),
            branch_id: None,
            supplier_invoice_no: Some("SUP-INV-102".to_string()),
            received_date: date_offset(0),
            due_date: Some(date_offset(30)),
            create_invoice: Some(false),
            notes: None,
            items: vec![ReceiveGoodsItemInput {
                po_item_id: Some(ordered_po.items[0].id.clone()),
                medicine_id: med.id.clone(),
                batch_number: "RSK-102".to_string(),
                manufacturing_date: None,
                expiry_date: date_offset(400),
                quantity_received: 8,
                bonus_quantity: None,
                unit_cost_minor: 15_000,
                selling_price_minor: 20_000,
                discount_minor: None,
                tax_rate_bps: None,
                allow_expired_quarantine: None,
            }],
        },
    )
    .unwrap();
    let pos_after = list_purchase_orders(&ctx).unwrap();
    assert_eq!(pos_after[0].status, "RECEIVED");

    // Check inventory valuation: 20 units * 15_000 = 300_000
    let val = get_inventory_valuation(&ctx, None).unwrap();
    assert_eq!(val.total_sellable_qty, 20);
    assert_eq!(val.total_sellable_cost_minor, 300_000);

    // Create invoice from GRN2, and verify duplicate invoice creation on GRN2 is blocked
    let inv2 = create_invoice_from_grn(&ctx, &grn2.id, Some(&date_offset(30))).unwrap();
    assert_eq!(inv2.total_minor, 120_000);
    assert!(matches!(
        create_invoice_from_grn(&ctx, &grn2.id, None),
        Err(CoreError::Conflict(_))
    ));

    // 3. Supplier Payments: partial payment on inv1 (180_000), overpayment check, reversal, and advance
    let inv1_id = grn1.invoice_id.clone().unwrap();
    assert!(matches!(
        record_supplier_payment(
            &ctx,
            RecordSupplierPaymentInput {
                idempotency_key: "pay-over".to_string(),
                supplier_id: supp.id.clone(),
                purchase_invoice_id: Some(inv1_id.clone()),
                payment_date: date_offset(0),
                payment_method: "BANK".to_string(),
                amount_minor: 180_001,
                is_advance: None,
                reference_no: None,
                notes: None,
            },
        ),
        Err(CoreError::Validation(_))
    ));

    let pay1 = record_supplier_payment(
        &ctx,
        RecordSupplierPaymentInput {
            idempotency_key: "pay-1".to_string(),
            supplier_id: supp.id.clone(),
            purchase_invoice_id: Some(inv1_id.clone()),
            payment_date: date_offset(0),
            payment_method: "BANK".to_string(),
            amount_minor: 100_000,
            is_advance: Some(false),
            reference_no: Some("IBFT-9901".to_string()),
            notes: Some("Partial bank payment".to_string()),
        },
    )
    .unwrap();
    assert_eq!(pay1.status, "POSTED");

    // Duplicate payment blocked
    assert!(matches!(
        record_supplier_payment(
            &ctx,
            RecordSupplierPaymentInput {
                idempotency_key: "pay-1".to_string(),
                supplier_id: supp.id.clone(),
                purchase_invoice_id: Some(inv1_id.clone()),
                payment_date: date_offset(0),
                payment_method: "BANK".to_string(),
                amount_minor: 100_000,
                is_advance: None,
                reference_no: None,
                notes: None,
            },
        ),
        Err(CoreError::Conflict(_))
    ));

    // Reverse pay1 -> invoice reverts to UNPAID (180_000 balance)
    let rev_pay = reverse_supplier_payment(&ctx, &pay1.id, "Bounced cheque/transfer").unwrap();
    assert_eq!(rev_pay.status, "REVERSED");

    let invoices_mid = list_purchase_invoices(&ctx, Some(&supp.id)).unwrap();
    let inv1_mid = invoices_mid.iter().find(|i| i.id == inv1_id).unwrap();
    assert_eq!(inv1_mid.status, "UNPAID");
    assert_eq!(inv1_mid.balance_due_minor, 180_000);

    // Re-pay 100_000 partial + 50_000 advance
    record_supplier_payment(
        &ctx,
        RecordSupplierPaymentInput {
            idempotency_key: "pay-2".to_string(),
            supplier_id: supp.id.clone(),
            purchase_invoice_id: Some(inv1_id.clone()),
            payment_date: date_offset(0),
            payment_method: "CASH".to_string(),
            amount_minor: 100_000,
            is_advance: Some(false),
            reference_no: None,
            notes: None,
        },
    )
    .unwrap();

    let adv_pay = record_supplier_payment(
        &ctx,
        RecordSupplierPaymentInput {
            idempotency_key: "pay-adv".to_string(),
            supplier_id: supp.id.clone(),
            purchase_invoice_id: None,
            payment_date: date_offset(0),
            payment_method: "BANK".to_string(),
            amount_minor: 50_000,
            is_advance: Some(true),
            reference_no: Some("ADV-1".to_string()),
            notes: Some("Unallocated supplier advance".to_string()),
        },
    )
    .unwrap();
    assert!(adv_pay.is_advance);

    // 4. Purchase Returns: return 4 units from GRN1 (12 received -> 4 returned = 60_000 credit)
    let ret1 = create_purchase_return(
        &ctx,
        CreatePurchaseReturnInput {
            idempotency_key: "pret-1".to_string(),
            supplier_id: supp.id.clone(),
            grn_id: grn1.id.clone(),
            purchase_invoice_id: Some(inv1_id.clone()),
            return_date: date_offset(0),
            reason_code: "DAMAGED".to_string(),
            reason: "4 packs crushed in transit".to_string(),
            supplier_credit_ref: Some("CN-501".to_string()),
            notes: None,
            items: vec![PurchaseReturnItemInput {
                goods_receipt_item_id: grn1.items[0].id.clone(),
                quantity: 4,
            }],
        },
    )
    .unwrap();
    assert_eq!(ret1.total_minor, 60_000);

    // Returning 9 more (4+9 = 13 > 12 received) must fail
    assert!(matches!(
        create_purchase_return(
            &ctx,
            CreatePurchaseReturnInput {
                idempotency_key: "pret-over".to_string(),
                supplier_id: supp.id.clone(),
                grn_id: grn1.id.clone(),
                purchase_invoice_id: None,
                return_date: date_offset(0),
                reason_code: "DAMAGED".to_string(),
                reason: "Over return check".to_string(),
                supplier_credit_ref: None,
                notes: None,
                items: vec![PurchaseReturnItemInput {
                    goods_receipt_item_id: grn1.items[0].id.clone(),
                    quantity: 9,
                }],
            },
        ),
        Err(CoreError::Validation(_))
    ));

    // Remove remaining 8 units of RSK-100 via stock adjustment (simulating stock sold/consumed),
    // then returning 1 unit of GRN1 must fail because physical stock is 0!
    create_stock_adjustment(
        &ctx,
        CreateStockAdjustmentInput {
            branch_id: None,
            medicine_id: med.id.clone(),
            batch_id: grn1.items[0].batch_id.clone(),
            quantity_delta: -8,
            reason_code: "COUNT_VARIANCE".to_string(),
            notes: "Deplete batch for return stock check".to_string(),
        },
    )
    .unwrap();

    assert!(matches!(
        create_purchase_return(
            &ctx,
            CreatePurchaseReturnInput {
                idempotency_key: "pret-nostock".to_string(),
                supplier_id: supp.id.clone(),
                grn_id: grn1.id.clone(),
                purchase_invoice_id: None,
                return_date: date_offset(0),
                reason_code: "OTHER".to_string(),
                reason: "Should fail when batch stock is 0".to_string(),
                supplier_credit_ref: None,
                notes: None,
                items: vec![PurchaseReturnItemInput {
                    goods_receipt_item_id: grn1.items[0].id.clone(),
                    quantity: 1,
                }],
            },
        ),
        Err(CoreError::Validation(_))
    ));

    // Verify supplier balance reconciliation:
    // Invoices: 180_000 (inv1) + 120_000 (inv2) = 300_000 credit
    // Payments net: +100_000 -100_000 (rev) +100_000 +50_000 (adv) = 150_000 debit
    // Returns: 60_000 debit
    // Expected net payable = 300_000 - 150_000 - 60_000 = 90_000
    let supp_final = get_supplier(&ctx, &supp.id).unwrap();
    assert_eq!(supp_final.outstanding_balance_minor, 90_000);
    let rec = reconcile_supplier_ledger(&ctx, &supp.id).unwrap();
    assert!(rec.reconciles);
    assert_eq!(rec.ledger_net_balance_minor, 90_000);

    let movs = list_stock_movements(
        &ctx,
        MovementFilter {
            medicine_id: Some(med.id.clone()),
            ..Default::default()
        },
    )
    .unwrap();
    assert!(movs.iter().any(|m| m.movement_type == "PURCHASE_RECEIPT"));
    assert!(movs.iter().any(|m| m.movement_type == "PURCHASE_RETURN"));

    let batches = list_batches(
        &ctx,
        BatchFilter {
            medicine_id: Some(med.id),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(batches.len(), 2);

    // 5. RBAC security checks
    create_staff_and_login(&ctx, "inv_p4", "role-inventory");
    // Inventory staff CANNOT record or reverse payments
    assert!(matches!(
        record_supplier_payment(
            &ctx,
            RecordSupplierPaymentInput {
                idempotency_key: "pay-unauth".to_string(),
                supplier_id: supp.id.clone(),
                purchase_invoice_id: None,
                payment_date: date_offset(0),
                payment_method: "CASH".to_string(),
                amount_minor: 1_000,
                is_advance: Some(true),
                reference_no: None,
                notes: None,
            },
        ),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        reverse_supplier_payment(&ctx, &pay1.id, "Unauthorized"),
        Err(CoreError::PermissionDenied(_))
    ));

    create_staff_and_login(&ctx, "cashier_p4", "role-cashier");
    assert!(matches!(
        list_supplier_payments(&ctx, None),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        create_purchase_return(
            &ctx,
            CreatePurchaseReturnInput {
                idempotency_key: "pret-unauth".to_string(),
                supplier_id: supp.id,
                grn_id: grn1.id,
                purchase_invoice_id: None,
                return_date: date_offset(0),
                reason_code: "OTHER".to_string(),
                reason: "Unauthorized".to_string(),
                supplier_credit_ref: None,
                notes: None,
                items: vec![PurchaseReturnItemInput {
                    goods_receipt_item_id: grn1.items[0].id.clone(),
                    quantity: 1,
                }],
            },
        ),
        Err(CoreError::PermissionDenied(_))
    ));
}
