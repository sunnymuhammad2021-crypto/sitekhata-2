use sitekhata::db::Database;
use sitekhata::i18n::{fmt_days, fmt_taka};
use sitekhata::models::{AttendanceStatus, Language};

#[test]
fn test_abir_wage_calculation_and_no_double_counting() {
    let db = Database::open_in_memory().unwrap();
    let site = db
        .add_site("S1", "মিরপুর-১০", "Mirpur-10", "Dhaka")
        .unwrap();
    let abir = db
        .add_worker(
            "SK-001", "আবির", "Abir", "01700-000001", "Dhaka", "01700-000002",
            "Mistri", 800.0, 100.0, "2026-01-01", Some(site),
        )
        .unwrap();

    // 20 Present days
    for d in 1..=20u32 {
        db.record_attendance(abir, site, &format!("2026-12-{d:02}"), AttendanceStatus::Present, "")
            .unwrap();
    }
    // Re-record day 1 as Present to verify no duplicate counting
    db.record_attendance(abir, site, "2026-12-01", AttendanceStatus::Present, "updated")
        .unwrap();

    // 2 Half days
    db.record_attendance(abir, site, "2026-12-21", AttendanceStatus::HalfDay, "")
        .unwrap();
    db.record_attendance(abir, site, "2026-12-22", AttendanceStatus::HalfDay, "")
        .unwrap();

    // 3 Absent days
    db.record_attendance(abir, site, "2026-12-23", AttendanceStatus::Absent, "")
        .unwrap();
    db.record_attendance(abir, site, "2026-12-24", AttendanceStatus::Absent, "")
        .unwrap();
    db.record_attendance(abir, site, "2026-12-25", AttendanceStatus::Absent, "")
        .unwrap();

    // Advance ৳3,000 + Payment ৳5,000
    db.add_advance(abir, Some(site), "2026-12-05", 3000.0, "Advance")
        .unwrap();
    db.add_payment(abir, Some(site), "2026-12-15", 5000.0, "Cash", "Partial")
        .unwrap();

    let sum = db.calculate_worker_summary(abir, None, None).unwrap();
    assert_eq!(sum.present_days, 20);
    assert_eq!(sum.half_days, 2);
    assert_eq!(sum.absent_days, 3);
    assert!((sum.working_days - 21.0).abs() < 1e-6);
    assert!((sum.total_earned - 16800.0).abs() < 1e-6);
    assert!((sum.total_advances - 3000.0).abs() < 1e-6);
    assert!((sum.total_payments - 5000.0).abs() < 1e-6);
    assert!((sum.remaining_balance - 8800.0).abs() < 1e-6);

    assert_eq!(fmt_taka(sum.remaining_balance, Language::En), "৳8,800");
    assert_eq!(fmt_taka(sum.remaining_balance, Language::Bn), "৳৮,৮০০");
    assert_eq!(fmt_days(sum.working_days, Language::Bn), "২১");
}

#[test]
fn test_monthly_register_and_overtime() {
    let db = Database::open_in_memory().unwrap();
    let site = db.add_site("S1", "সাইট-১", "Site-1", "Dhaka").unwrap();
    let w = db
        .add_worker(
            "SK-002", "করিম", "Karim", "", "", "", "Helper", 500.0, 100.0,
            "2026-01-01", Some(site),
        )
        .unwrap();
    db.record_attendance(w, site, "2026-12-05", AttendanceStatus::Present, "")
        .unwrap();
    db.record_overtime(w, site, "2026-12-05", 3.0, "Extra work")
        .unwrap();

    let reg = db
        .build_monthly_register(2026, 12, Some(site), Language::En)
        .unwrap();
    assert_eq!(reg.len(), 1);
    assert_eq!(reg[0].days[4], "P");
    assert_eq!(reg[0].present_total, 1);
    assert!((reg[0].overtime_hours - 3.0).abs() < 1e-6);
    // 500 base + 3 * 100 OT = 800
    assert!((reg[0].total_earned - 800.0).abs() < 1e-6);
}

#[test]
fn test_inactive_worker_preserves_history_and_integrity() {
    let db = Database::open_in_memory().unwrap();
    db.seed_demo_data_if_empty().unwrap();
    db.set_worker_active(1, false).unwrap();

    let sum = db.calculate_worker_summary(1, None, None).unwrap();
    assert!((sum.working_days - 21.0).abs() < 1e-6);
    assert!((sum.remaining_balance - 8800.0).abs() < 1e-6);
    assert_eq!(db.integrity_check().unwrap(), "ok");
}
