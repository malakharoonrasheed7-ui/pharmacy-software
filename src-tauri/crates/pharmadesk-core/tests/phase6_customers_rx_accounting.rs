use chrono::{Duration, Utc};
use pharmadesk_core::commands::accounting::{
    approve_expense, close_accounting_period, create_accounting_period, create_expense,
    create_journal_entry, get_ap_summary, get_ar_aging, get_balance_sheet,
    get_cash_and_bank_summary, get_general_ledger, get_profit_and_loss, get_trial_balance,
    list_accounting_periods, list_accounts, list_expense_categories, post_journal_entry,
    reopen_accounting_period, reverse_expense, reverse_journal_entry, CreateAccountingPeriodInput,
    CreateExpenseInput, CreateJournalEntryInput, JournalLineInput,
};
use pharmadesk_core::commands::auth::{
    initialize_pharmacy_and_admin, login, logout, InitializeSetupInput, LoginInput,
};
use pharmadesk_core::commands::customers::{
    adjust_customer_ledger, collect_customer_payment, delete_customer, get_customer_detail,
    get_customer_statement, list_customers, reconcile_customer_ledger, reverse_customer_payment,
    set_customer_active, upsert_customer, CollectCustomerPaymentInput,
    CustomerLedgerAdjustmentInput, UpsertCustomerInput,
};
use pharmadesk_core::commands::inventory::{create_batch, CreateBatchInput};
use pharmadesk_core::commands::medicines::{upsert_medicine, UpsertMedicineInput};
use pharmadesk_core::commands::pos::{
    checkout_sale, open_cash_session, CheckoutItemInput, CheckoutPaymentInput, CheckoutSaleInput,
};
use pharmadesk_core::commands::prescriptions::{
    amend_prescription, attach_prescription_file, create_prescription, get_prescription_detail,
    list_prescriptions, read_prescription_attachment, verify_prescription, AmendPrescriptionInput,
    CreatePrescriptionInput, PrescriptionFilter, PrescriptionItemInput,
};
use pharmadesk_core::commands::purchasing::{
    receive_goods, ReceiveGoodsInput, ReceiveGoodsItemInput,
};
use pharmadesk_core::commands::suppliers::{upsert_supplier, UpsertSupplierInput};
use pharmadesk_core::error::CoreError;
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

fn seed_med_and_batch(ctx: &AppContext, name: &str, sku: &str, qty: i64) -> (String, String) {
    let med = upsert_medicine(
        ctx,
        UpsertMedicineInput {
            id: None,
            sku: Some(sku.to_string()),
            name: name.to_string(),
            brand_name: Some(name.to_string()),
            generic_id: None,
            manufacturer_id: None,
            category_id: None,
            dosage_form: Some("Tablet".to_string()),
            strength: Some("500mg".to_string()),
            packaging: None,
            base_unit_id: None,
            pack_size: Some(10),
            strips_per_box: None,
            tablets_per_strip: None,
            barcode: None,
            default_purchase_price_minor: 15000,
            default_selling_price_minor: 20000,
            tax_rate_id: Some("tax-exempt".to_string()),
            reorder_level: 5,
            prescription_type: "RX".to_string(),
            is_active: Some(true),
            description: None,
        },
    )
    .unwrap();
    let batch = create_batch(
        ctx,
        CreateBatchInput {
            medicine_id: med.id.clone(),
            branch_id: None,
            batch_number: format!("LOT-{sku}"),
            manufacturing_date: None,
            expiry_date: date_offset(365),
            purchase_cost_minor: 15000,
            selling_price_minor: 20000,
            initial_quantity: qty,
            supplier_id: None,
            notes: None,
        },
    )
    .unwrap();
    (med.id, batch.id)
}

#[test]
fn customers_ledger_payments_reversals_and_credit_limits() {
    let (ctx, _dir) = setup_admin_ctx();
    let (med_id, batch_id) = seed_med_and_batch(&ctx, "Augmentin", "AUG-1", 50);
    open_cash_session(&ctx, None, 10000, None).unwrap();

    // 1. Create customer with opening balance & credit limit
    let cust = upsert_customer(
        &ctx,
        UpsertCustomerInput {
            id: None,
            code: None,
            name: "Bilal Ahmed".to_string(),
            phone: Some("0300-9998887".to_string()),
            email: Some("bilal@example.com".to_string()),
            address: Some("Lahore".to_string()),
            cnic_or_id: Some("35202-1111111-1".to_string()),
            customer_type: Some("REGULAR".to_string()),
            credit_limit_minor: Some(50000), // Rs. 500
            opening_balance_minor: Some(10000), // Rs. 100
            notes: None,
            is_active: Some(true),
        },
    )
    .unwrap();
    assert_eq!(cust.outstanding_balance_minor, 10000);
    assert_eq!(cust.available_credit_minor, 40000);

    // 2. Update customer
    let updated = upsert_customer(
        &ctx,
        UpsertCustomerInput {
            id: Some(cust.id.clone()),
            code: None,
            name: "Bilal Ahmed Khan".to_string(),
            phone: Some("0300-9998887".to_string()),
            email: Some("bilal@example.com".to_string()),
            address: Some("Gulberg, Lahore".to_string()),
            cnic_or_id: Some("35202-1111111-1".to_string()),
            customer_type: Some("CHRONIC_CARE".to_string()),
            credit_limit_minor: Some(60000),
            opening_balance_minor: None,
            notes: Some("VIP".to_string()),
            is_active: Some(true),
        },
    )
    .unwrap();
    assert_eq!(updated.credit_limit_minor, 60000);

    // 3. Duplicate CNIC & duplicate (name+phone) rejected; shared phone with different name allowed
    assert!(matches!(
        upsert_customer(
            &ctx,
            UpsertCustomerInput {
                id: None,
                code: None,
                name: "Other Person".to_string(),
                phone: Some("0300-1110000".to_string()),
                email: None,
                address: None,
                cnic_or_id: Some("35202-1111111-1".to_string()),
                customer_type: None,
                credit_limit_minor: None,
                opening_balance_minor: None,
                notes: None,
                is_active: None,
            }
        ),
        Err(CoreError::Conflict(_))
    ));
    let family_member = upsert_customer(
        &ctx,
        UpsertCustomerInput {
            id: None,
            code: None,
            name: "Ayesha Khan".to_string(),
            phone: Some("0300-9998887".to_string()), // shared household phone
            email: None,
            address: None,
            cnic_or_id: None,
            customer_type: None,
            credit_limit_minor: Some(0),
            opening_balance_minor: Some(0),
            notes: None,
            is_active: Some(true),
        },
    )
    .unwrap();
    assert_eq!(family_member.phone.as_deref(), Some("0300-9998887"));

    // 10. Credit sale enforcement (available credit = 60000 - 10000 = 50000)
    // Try Rs. 600 credit (exceeds limit) -> rejected
    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                idempotency_key: "cr-over".to_string(),
                branch_id: None,
                customer_id: Some(cust.id.clone()),
                prescription_id: None,
                cash_session_id: None,
                held_sale_id: None,
                invoice_discount_minor: None,
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    medicine_id: med_id.clone(),
                    batch_id: batch_id.clone(),
                    quantity: 3, // 60000
                    discount_minor: None,
                    discount_bps: None,
                    prescription_item_id: None,
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CREDIT".to_string(),
                    amount_minor: 60000,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // Valid Rs. 400 credit sale -> balance becomes 10000 + 40000 = 50000
    let sale1 = checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "cr-ok-1".to_string(),
            branch_id: None,
            customer_id: Some(cust.id.clone()),
            prescription_id: None,
            cash_session_id: None,
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med_id.clone(),
                batch_id: batch_id.clone(),
                quantity: 2, // 40000
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CREDIT".to_string(),
                amount_minor: 40000,
                reference_no: None,
            }],
        },
    )
    .unwrap();
    assert_eq!(sale1.balance_due_minor, 40000);

    // 4. Cannot delete customer with historical sales; deactivation works
    assert!(matches!(
        delete_customer(&ctx, &cust.id),
        Err(CoreError::Conflict(_))
    ));
    let deact = set_customer_active(&ctx, &cust.id, false).unwrap();
    assert!(!deact.is_active);
    set_customer_active(&ctx, &cust.id, true).unwrap();

    // 6, 7, 8. Collect partial payment with idempotency
    let pay1 = collect_customer_payment(
        &ctx,
        CollectCustomerPaymentInput {
            idempotency_key: "cpay-1".to_string(),
            customer_id: cust.id.clone(),
            payment_date: None,
            payment_method: "CASH".to_string(),
            amount_minor: 25000,
            reference_no: None,
            notes: Some("Partial settlement".to_string()),
            auto_allocate: Some(true),
            allocations: None,
        },
    )
    .unwrap();
    assert_eq!(pay1.allocated_minor, 25000);
    // Duplicate idempotency returns same payment without double posting
    let pay1_dup = collect_customer_payment(
        &ctx,
        CollectCustomerPaymentInput {
            idempotency_key: "cpay-1".to_string(),
            customer_id: cust.id.clone(),
            payment_date: None,
            payment_method: "CASH".to_string(),
            amount_minor: 25000,
            reference_no: None,
            notes: None,
            auto_allocate: Some(true),
            allocations: None,
        },
    )
    .unwrap();
    assert_eq!(pay1_dup.id, pay1.id);

    let detail_after_pay = get_customer_detail(&ctx, &cust.id).unwrap();
    assert_eq!(detail_after_pay.customer.outstanding_balance_minor, 25000);
    assert_eq!(detail_after_pay.sales[0].balance_due_minor, 15000);
    assert!(detail_after_pay.reconciliation.reconciles);

    // 9. Reverse payment & verify balance restored
    let rev = reverse_customer_payment(&ctx, &pay1.id, "Bounced cash slip").unwrap();
    assert_eq!(rev.status, "REVERSED");
    let detail_after_rev = get_customer_detail(&ctx, &cust.id).unwrap();
    assert_eq!(detail_after_rev.customer.outstanding_balance_minor, 50000);
    assert_eq!(detail_after_rev.sales[0].balance_due_minor, 40000);

    // 5. Ledger immutability & reconciliation
    {
        let conn = ctx.db.lock_conn().unwrap();
        assert!(conn.execute("DELETE FROM customer_ledger", []).is_err());
        assert!(conn
            .execute("UPDATE customer_ledger SET debit_minor = 0", [])
            .is_err());
    }
    let stmt = get_customer_statement(&ctx, &cust.id, None, None).unwrap();
    assert!(stmt.reconciles);
    assert_eq!(stmt.closing_balance_minor, stmt.ar_account_balance_minor);
    assert!(reconcile_customer_ledger(&ctx, &cust.id).unwrap().reconciles);

    // Ledger adjustment
    adjust_customer_ledger(
        &ctx,
        CustomerLedgerAdjustmentInput {
            customer_id: cust.id.clone(),
            adjustment_type: "CREDIT_ADJUSTMENT".to_string(),
            amount_minor: 5000,
            notes: "Goodwill discount".to_string(),
        },
    )
    .unwrap();
    assert_eq!(
        list_customers(&ctx, None)
            .unwrap()
            .into_iter()
            .find(|c| c.id == cust.id)
            .unwrap()
            .outstanding_balance_minor,
        45000
    );

    // 11. Unauthorized credit limit change by cashier rejected
    create_staff_and_login(&ctx, "cashier1", "role-cashier");
    assert!(matches!(
        upsert_customer(
            &ctx,
            UpsertCustomerInput {
                id: None,
                code: None,
                name: "Cashier Credit Try".to_string(),
                phone: None,
                email: None,
                address: None,
                cnic_or_id: None,
                customer_type: None,
                credit_limit_minor: Some(20000),
                opening_balance_minor: None,
                notes: None,
                is_active: None,
            }
        ),
        Err(CoreError::PermissionDenied(_))
    ));
}

#[test]
fn prescriptions_verification_amendment_attachments_and_pos_dispensing() {
    let (ctx, _dir) = setup_admin_ctx();
    let (med_id, batch_id) = seed_med_and_batch(&ctx, "Risek", "RSK-1", 10);
    open_cash_session(&ctx, None, 0, None).unwrap();

    let cust = upsert_customer(
        &ctx,
        UpsertCustomerInput {
            id: None,
            code: None,
            name: "Patient Tariq".to_string(),
            phone: Some("0321-4445556".to_string()),
            email: None,
            address: None,
            cnic_or_id: None,
            customer_type: None,
            credit_limit_minor: Some(0),
            opening_balance_minor: Some(0),
            notes: None,
            is_active: Some(true),
        },
    )
    .unwrap();

    // 12 & 13 & 15. Create expired-flagged & review-required prescription linked to customer
    let rx = create_prescription(
        &ctx,
        CreatePrescriptionInput {
            prescription_no: Some("RX-2026-001".to_string()),
            customer_id: Some(cust.id.clone()),
            patient_name: "Tariq Mehmood".to_string(),
            patient_age: Some("45".to_string()),
            prescriber_name: "Dr. Sanaullah".to_string(),
            prescriber_license: Some("PMC-12345".to_string()),
            prescription_date: Some(date_offset(-10)),
            expiry_date: Some(date_offset(-1)), // expired yesterday -> warning flag
            notes: Some("Take before breakfast".to_string()),
            items: vec![PrescriptionItemInput {
                medicine_id: med_id.clone(),
                medicine_name_written: Some("Risek 500mg".to_string()),
                strength: Some("500mg".to_string()),
                dosage_instructions: Some("1 tab OD".to_string()),
                frequency: Some("Once daily".to_string()),
                duration: Some("5 days".to_string()),
                prescribed_qty: 5,
                item_notes: None,
            }],
        },
    )
    .unwrap();
    assert_eq!(rx.status, "PENDING_REVIEW");
    assert!(rx.requires_review);
    assert!(rx.is_expired);

    // 21. Amend prescription & store attachment
    let amended = amend_prescription(
        &ctx,
        AmendPrescriptionInput {
            prescription_id: rx.id.clone(),
            customer_id: Some(cust.id.clone()),
            patient_name: "Tariq Mehmood".to_string(),
            patient_age: Some("45".to_string()),
            prescriber_name: "Dr. Sanaullah".to_string(),
            prescriber_license: Some("PMC-12345".to_string()),
            expiry_date: Some(date_offset(30)),
            notes: Some("Updated duration".to_string()),
            reason: "Doctor extended validity".to_string(),
            items: vec![PrescriptionItemInput {
                medicine_id: med_id.clone(),
                medicine_name_written: Some("Risek 500mg".to_string()),
                strength: Some("500mg".to_string()),
                dosage_instructions: Some("1 tab OD".to_string()),
                frequency: Some("Once daily".to_string()),
                duration: Some("5 days".to_string()),
                prescribed_qty: 5,
                item_notes: None,
            }],
        },
    )
    .unwrap();
    assert!(!amended.is_expired);

    let att = attach_prescription_file(
        &ctx,
        &rx.id,
        "rx_scan.png",
        "image/png",
        vec![0x89, 0x50, 0x4E, 0x47, 1, 2, 3, 4],
    )
    .unwrap();
    let (_, bytes) = read_prescription_attachment(&ctx, &att.id).unwrap();
    assert_eq!(bytes.len(), 8);

    // 14. Cashier cannot verify prescription; Pharmacist CAN verify
    create_staff_and_login(&ctx, "cashier_rx", "role-cashier");
    assert!(matches!(
        verify_prescription(&ctx, &rx.id, None),
        Err(CoreError::PermissionDenied(_))
    ));
    create_staff_and_login(&ctx, "pharm1", "role-pharmacist");
    let verified = verify_prescription(&ctx, &rx.id, Some("Checked dosage")).unwrap();
    assert_eq!(verified.status, "VERIFIED");
    assert!(!verified.requires_review);

    let rx_item_id = verified.items[0].id.clone();

    // 19. Failed checkout (insufficient payment / exceeds stock) must NOT mark Rx dispensed
    assert!(checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "rx-fail-1".to_string(),
            branch_id: None,
            customer_id: Some(cust.id.clone()),
            prescription_id: Some(rx.id.clone()),
            cash_session_id: None,
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med_id.clone(),
                batch_id: batch_id.clone(),
                quantity: 99, // exceeds batch stock & prescribed qty
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: Some(rx_item_id.clone()),
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 2000000,
                reference_no: None,
            }],
        }
    )
    .is_err());
    let after_fail = get_prescription_detail(&ctx, &rx.id).unwrap();
    assert_eq!(after_fail.prescription.status, "VERIFIED");
    assert_eq!(after_fail.prescription.items[0].dispensed_qty, 0);

    // 16. Partial dispensing (3 of 5) -> status PARTIAL
    checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "rx-part-1".to_string(),
            branch_id: None,
            customer_id: Some(cust.id.clone()),
            prescription_id: Some(rx.id.clone()),
            cash_session_id: None,
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med_id.clone(),
                batch_id: batch_id.clone(),
                quantity: 3,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: Some(rx_item_id.clone()),
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 60000,
                reference_no: None,
            }],
        },
    )
    .unwrap();
    let after_part = get_prescription_detail(&ctx, &rx.id).unwrap();
    assert_eq!(after_part.prescription.status, "PARTIAL");
    assert_eq!(after_part.prescription.items[0].dispensed_qty, 3);
    assert_eq!(after_part.prescription.items[0].remaining_qty, 2);

    // 18. Prevent dispensing beyond remaining prescribed quantity (try 3 when 2 left)
    assert!(matches!(
        checkout_sale(
            &ctx,
            CheckoutSaleInput {
                idempotency_key: "rx-over-qty".to_string(),
                branch_id: None,
                customer_id: Some(cust.id.clone()),
                prescription_id: Some(rx.id.clone()),
                cash_session_id: None,
                held_sale_id: None,
                invoice_discount_minor: None,
                invoice_discount_bps: None,
                notes: None,
                items: vec![CheckoutItemInput {
                    medicine_id: med_id.clone(),
                    batch_id: batch_id.clone(),
                    quantity: 3,
                    discount_minor: None,
                    discount_bps: None,
                    prescription_item_id: Some(rx_item_id.clone()),
                }],
                payments: vec![CheckoutPaymentInput {
                    payment_method: "CASH".to_string(),
                    amount_minor: 60000,
                    reference_no: None,
                }],
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // 17 & 20. Complete remaining 2 in a second sale -> DISPENSED, 2 dispensings, 1 amendment
    checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "rx-comp-2".to_string(),
            branch_id: None,
            customer_id: Some(cust.id.clone()),
            prescription_id: Some(rx.id.clone()),
            cash_session_id: None,
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med_id,
                batch_id,
                quantity: 2,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: Some(rx_item_id),
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 40000,
                reference_no: None,
            }],
        },
    )
    .unwrap();
    let final_detail = get_prescription_detail(&ctx, &rx.id).unwrap();
    assert_eq!(final_detail.prescription.status, "DISPENSED");
    assert_eq!(final_detail.dispensings.len(), 2);
    assert_eq!(final_detail.amendments.len(), 1);
    assert_eq!(
        list_prescriptions(
            &ctx,
            Some(PrescriptionFilter {
                customer_id: Some(cust.id),
                ..Default::default()
            })
        )
        .unwrap()
        .len(),
        1
    );
}

#[test]
fn accounting_journals_expenses_periods_and_financial_reports() {
    let (ctx, _dir) = setup_admin_ctx();
    let (med_id, batch_id) = seed_med_and_batch(&ctx, "Panadol", "PAN-1", 40);
    open_cash_session(&ctx, None, 20000, None).unwrap();

    // Seed supplier + GRN so AP summary reconciles with Phase 4
    let sup = upsert_supplier(
        &ctx,
        UpsertSupplierInput {
            id: None,
            code: None,
            name: "MedLine Distributors".to_string(),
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
    receive_goods(
        &ctx,
        ReceiveGoodsInput {
            idempotency_key: "grn-acc-1".to_string(),
            po_id: None,
            branch_id: None,
            supplier_id: sup.id,
            supplier_invoice_no: Some("SINV-601".to_string()),
            received_date: date_offset(0),
            create_invoice: Some(true),
            due_date: None,
            notes: None,
            items: vec![ReceiveGoodsItemInput {
                po_item_id: None,
                medicine_id: med_id.clone(),
                batch_number: "GRN-LOT-1".to_string(),
                manufacturing_date: None,
                expiry_date: date_offset(400),
                quantity_received: 10,
                bonus_quantity: Some(0),
                unit_cost_minor: 10000,
                selling_price_minor: 15000,
                discount_minor: Some(0),
                tax_rate_bps: Some(0),
                allow_expired_quarantine: Some(false),
            }],
        },
    )
    .unwrap();

    // Cash POS sale (qty 2 * 20000 = 40000 rev, 30000 COGS)
    checkout_sale(
        &ctx,
        CheckoutSaleInput {
            idempotency_key: "sale-acc-1".to_string(),
            branch_id: None,
            customer_id: None,
            prescription_id: None,
            cash_session_id: None,
            held_sale_id: None,
            invoice_discount_minor: None,
            invoice_discount_bps: None,
            notes: None,
            items: vec![CheckoutItemInput {
                medicine_id: med_id,
                batch_id,
                quantity: 2,
                discount_minor: None,
                discount_bps: None,
                prescription_item_id: None,
            }],
            payments: vec![CheckoutPaymentInput {
                payment_method: "CASH".to_string(),
                amount_minor: 40000,
                reference_no: None,
            }],
        },
    )
    .unwrap();

    // 23. Reject unbalanced journal
    assert!(matches!(
        create_journal_entry(
            &ctx,
            CreateJournalEntryInput {
                idempotency_key: None,
                entry_date: None,
                source_type: None,
                source_id: None,
                description: "Unbalanced try".to_string(),
                post_immediately: Some(true),
                lines: vec![
                    JournalLineInput {
                        account_id: "acct-cash".to_string(),
                        debit_minor: 5000,
                        credit_minor: 0,
                        description: None,
                    },
                    JournalLineInput {
                        account_id: "acct-equity".to_string(),
                        debit_minor: 0,
                        credit_minor: 4000,
                        description: None,
                    },
                ],
            }
        ),
        Err(CoreError::Validation(_))
    ));

    // 22 & 24. Balanced journal + duplicate source prevention
    let jrn = create_journal_entry(
        &ctx,
        CreateJournalEntryInput {
            idempotency_key: Some("jrn-cap-1".to_string()),
            entry_date: None,
            source_type: Some("CAPITAL".to_string()),
            source_id: Some("cap-001".to_string()),
            description: "Owner cash capital injection".to_string(),
            post_immediately: Some(false),
            lines: vec![
                JournalLineInput {
                    account_id: "acct-cash".to_string(),
                    debit_minor: 100000,
                    credit_minor: 0,
                    description: None,
                },
                JournalLineInput {
                    account_id: "acct-equity".to_string(),
                    debit_minor: 0,
                    credit_minor: 100000,
                    description: None,
                },
            ],
        },
    )
    .unwrap();
    let posted_jrn = post_journal_entry(&ctx, &jrn.id).unwrap();
    assert_eq!(posted_jrn.status, "POSTED");

    // Duplicate source blocked
    assert!(matches!(
        create_journal_entry(
            &ctx,
            CreateJournalEntryInput {
                idempotency_key: None,
                entry_date: None,
                source_type: Some("CAPITAL".to_string()),
                source_id: Some("cap-001".to_string()),
                description: "Duplicate capital".to_string(),
                post_immediately: Some(true),
                lines: vec![
                    JournalLineInput {
                        account_id: "acct-cash".to_string(),
                        debit_minor: 100000,
                        credit_minor: 0,
                        description: None,
                    },
                    JournalLineInput {
                        account_id: "acct-equity".to_string(),
                        debit_minor: 0,
                        credit_minor: 100000,
                        description: None,
                    },
                ],
            }
        ),
        Err(CoreError::Conflict(_))
    ));

    // 25. Posted journal immutability (SQLite trigger blocks DELETE & amount mutation)
    {
        let conn = ctx.db.lock_conn().unwrap();
        assert!(conn
            .execute(
                "DELETE FROM journal_entries WHERE id = ?1",
                rusqlite::params![posted_jrn.id],
            )
            .is_err());
        assert!(conn
            .execute(
                "UPDATE journal_entries SET total_debit_minor = 999 WHERE id = ?1",
                rusqlite::params![posted_jrn.id],
            )
            .is_err());
    }

    // 26. Journal reversal
    let rev_jrn = reverse_journal_entry(&ctx, &posted_jrn.id, "Test reversal").unwrap();
    assert_eq!(rev_jrn.status, "POSTED");
    assert_eq!(rev_jrn.reversal_of_id.as_deref(), Some(posted_jrn.id.as_str()));

    // 32 & 33. Expense posting, approval & reversal
    let cats = list_expense_categories(&ctx).unwrap();
    let exp = create_expense(
        &ctx,
        CreateExpenseInput {
            category_id: cats[0].id.clone(),
            account_id: None,
            payment_method: "CASH".to_string(),
            amount_minor: 15000,
            expense_date: None,
            vendor_name: Some("WAPDA".to_string()),
            reference_no: Some("BILL-1".to_string()),
            notes: Some("Shop utility".to_string()),
        },
    )
    .unwrap();
    let approved_exp = approve_expense(&ctx, &exp.id).unwrap();
    assert_eq!(approved_exp.status, "APPROVED");

    let exp2 = create_expense(
        &ctx,
        CreateExpenseInput {
            category_id: cats[0].id.clone(),
            account_id: None,
            payment_method: "BANK".to_string(),
            amount_minor: 5000,
            expense_date: None,
            vendor_name: None,
            reference_no: None,
            notes: Some("Mistaken entry".to_string()),
        },
    )
    .unwrap();
    let rev_exp2 = reverse_expense(&ctx, &exp2.id, "Duplicate entry").unwrap();
    assert_eq!(rev_exp2.status, "REVERSED");

    // 34. Closed accounting period blocks posting; reopen requires elevated perm
    let period = create_accounting_period(
        &ctx,
        CreateAccountingPeriodInput {
            name: "Past Oct 2026".to_string(),
            fiscal_year: "2026".to_string(),
            start_date: "2026-10-01".to_string(),
            end_date: "2026-10-31".to_string(),
            notes: None,
        },
    )
    .unwrap();
    close_accounting_period(&ctx, &period.id, Some("Month closed")).unwrap();
    assert!(matches!(
        create_expense(
            &ctx,
            CreateExpenseInput {
                category_id: cats[0].id.clone(),
                account_id: None,
                payment_method: "CASH".to_string(),
                amount_minor: 1000,
                expense_date: Some("2026-10-15".to_string()),
                vendor_name: None,
                reference_no: None,
                notes: None,
            }
        ),
        Err(CoreError::Conflict(_))
    ));
    assert_eq!(list_accounting_periods(&ctx).unwrap().len(), 1);
    reopen_accounting_period(&ctx, &period.id, "Audit adjustment needed").unwrap();

    // 27, 28, 29, 30, 31. Verify all financial reports & equations
    let tb = get_trial_balance(&ctx, None, None).unwrap();
    assert!(tb.reconciles);
    assert_eq!(tb.total_closing_debit_minor, tb.total_closing_credit_minor);

    let pnl = get_profit_and_loss(&ctx, None, None).unwrap();
    assert_eq!(pnl.sales_revenue_minor, 40000);
    assert_eq!(pnl.cogs_minor, 30000);
    assert_eq!(pnl.gross_profit_minor, 10000);
    assert_eq!(pnl.operating_expenses_minor, 15000);
    assert_eq!(pnl.net_profit_minor, -5000);

    let bs = get_balance_sheet(&ctx, None).unwrap();
    assert!(bs.equation_balances);
    assert_eq!(
        bs.total_assets_minor,
        bs.total_liabilities_minor + bs.total_equity_minor
    );

    let ar = get_ar_aging(&ctx, None).unwrap();
    assert!(ar.reconciles_with_gl);

    let ap = get_ap_summary(&ctx).unwrap();
    assert!(ap.reconciles_with_gl);
    assert_eq!(ap.total_payable_minor, 100000);

    let cb = get_cash_and_bank_summary(&ctx, None, None).unwrap();
    assert_eq!(cb.cash_balance_minor, 40000 - 15000);

    let gl_cash = get_general_ledger(&ctx, "acct-cash", None, None).unwrap();
    assert!(!gl_cash.is_empty());
    assert!(!list_accounts(&ctx).unwrap().is_empty());

    // 35. RBAC: Cashier cannot access accounting reports or journals
    create_staff_and_login(&ctx, "cashier_acct", "role-cashier");
    assert!(matches!(
        get_trial_balance(&ctx, None, None),
        Err(CoreError::PermissionDenied(_))
    ));
    assert!(matches!(
        create_journal_entry(
            &ctx,
            CreateJournalEntryInput {
                idempotency_key: None,
                entry_date: None,
                source_type: None,
                source_id: None,
                description: "Unauthorized".to_string(),
                post_immediately: Some(true),
                lines: vec![
                    JournalLineInput {
                        account_id: "acct-cash".to_string(),
                        debit_minor: 100,
                        credit_minor: 0,
                        description: None,
                    },
                    JournalLineInput {
                        account_id: "acct-equity".to_string(),
                        debit_minor: 0,
                        credit_minor: 100,
                        description: None,
                    },
                ],
            }
        ),
        Err(CoreError::PermissionDenied(_))
    ));
}

#[test]
fn upgrade_from_v1_v4_to_v5_preserves_data_and_passes_integrity_check() {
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
        ] {
            conn.execute_batch(sql).unwrap();
            conn.execute(
                "INSERT INTO _schema_migrations (version, name, applied_at) VALUES (?1, ?2, '2026-01-01T00:00:00Z')",
                rusqlite::params![ver, name],
            )
            .unwrap();
        }
        // Insert a pre-v5 customer row to verify upgrade preservation
        conn.execute(
            "INSERT INTO customers (id, code, name, credit_limit_minor, opening_balance_minor, is_walk_in, is_active, created_at, updated_at)
             VALUES ('cust-legacy', 'CUST-LEG', 'Legacy Customer', 10000, 0, 0, 1, '2026-01-01T00:00:00Z', '2026-01-01T00:00:00Z')",
            [],
        )
        .unwrap();
    }

    // Reopen via AppContext -> automatically runs 0005_accounts.sql
    let ctx = AppContext::open(dir.path().to_path_buf()).unwrap();
    assert!(ctx.db.schema_version().unwrap() >= 5);
    assert!(ctx.db.integrity_check().unwrap().0);
    let conn = ctx.db.lock_conn().unwrap();
    let legacy_type: String = conn
        .query_row(
            "SELECT customer_type FROM customers WHERE id = 'cust-legacy'",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(legacy_type, "REGULAR");
}
