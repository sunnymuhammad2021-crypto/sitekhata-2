pub mod db;
pub mod i18n;
pub mod models;

use db::Database;
use i18n::{fmt_days, fmt_num, fmt_taka, tr};
use models::{AttendanceStatus, Language};
use slint::{ModelRc, SharedString, VecModel};
use std::rc::Rc;

slint::include_modules!();

pub fn run_app() -> Result<(), slint::PlatformError> {
    let db_path = default_db_path();
    let db = Rc::new(
        Database::open(&db_path).expect("Failed to open SiteKhata SQLite database"),
    );
    db.seed_demo_data_if_empty()
        .expect("Failed to seed initial SiteKhata data");

    let ui = AppWindow::new()?;
    let active_site_id = 1i64;
    let active_year = 2026i32;
    let active_month = 12u32;
    let active_date = "2026-12-24".to_string();

    refresh_ui(&ui, &db, active_site_id, active_year, active_month, &active_date);

    // Language toggle
    {
        let ui_handle = ui.as_weak();
        let db = Rc::clone(&db);
        let active_date = active_date.clone();
        ui.on_toggle_language(move || {
            let next = match db.get_language() {
                Language::Bn => Language::En,
                Language::En => Language::Bn,
            };
            let _ = db.set_language(next);
            if let Some(ui) = ui_handle.upgrade() {
                refresh_ui(&ui, &db, active_site_id, active_year, active_month, &active_date);
            }
        });
    }

    // Tab change
    {
        let ui_handle = ui.as_weak();
        ui.on_change_tab(move |tab| {
            if let Some(ui) = ui_handle.upgrade() {
                ui.set_current_tab(tab);
                ui.set_show_profile(false);
            }
        });
    }

    // Mark daily attendance
    {
        let ui_handle = ui.as_weak();
        let db = Rc::clone(&db);
        let active_date = active_date.clone();
        ui.on_mark_attendance(move |worker_id, status_str| {
            if let Some(status) = AttendanceStatus::from_code(status_str.as_str()) {
                let _ = db.record_attendance(
                    worker_id as i64,
                    active_site_id,
                    &active_date,
                    status,
                    "",
                );
                if let Some(ui) = ui_handle.upgrade() {
                    refresh_ui(&ui, &db, active_site_id, active_year, active_month, &active_date);
                }
            }
        });
    }

    // Open worker profile
    {
        let ui_handle = ui.as_weak();
        let db = Rc::clone(&db);
        ui.on_open_worker_profile(move |worker_id| {
            let lang = db.get_language();
            if let (Ok(w), Ok(sum)) = (
                db.get_worker(worker_id as i64),
                db.calculate_worker_summary(worker_id as i64, None, None),
            ) {
                if let Some(ui) = ui_handle.upgrade() {
                    ui.set_prof_code(SharedString::from(w.worker_code.clone()));
                    ui.set_prof_name(SharedString::from(w.display_name(lang).to_string()));
                    ui.set_prof_designation(SharedString::from(w.designation.clone()));
                    ui.set_prof_wage(SharedString::from(fmt_taka(w.daily_wage, lang)));
                    ui.set_prof_working_days(SharedString::from(fmt_days(sum.working_days, lang)));
                    ui.set_prof_half_days(SharedString::from(fmt_num(&sum.half_days.to_string(), lang)));
                    ui.set_prof_absent_days(SharedString::from(fmt_num(&sum.absent_days.to_string(), lang)));
                    ui.set_prof_ot_hours(SharedString::from(fmt_days(sum.overtime_hours, lang)));
                    ui.set_prof_total_earned(SharedString::from(fmt_taka(sum.total_earned, lang)));
                    ui.set_prof_advances(SharedString::from(fmt_taka(sum.total_advances, lang)));
                    ui.set_prof_payments(SharedString::from(fmt_taka(sum.total_payments, lang)));
                    ui.set_prof_balance(SharedString::from(fmt_taka(sum.remaining_balance, lang)));
                    ui.set_show_profile(true);
                }
            }
        });
    }

    // Close worker profile
    {
        let ui_handle = ui.as_weak();
        ui.on_close_worker_profile(move || {
            if let Some(ui) = ui_handle.upgrade() {
                ui.set_show_profile(false);
            }
        });
    }

    // Backup database
    {
        let ui_handle = ui.as_weak();
        let db = Rc::clone(&db);
        ui.on_trigger_backup(move || {
            let lang = db.get_language();
            let backup_path = default_backup_path();
            let msg = match db.backup_to_file(&backup_path) {
                Ok(()) => format!(
                    "{}: {}",
                    tr("ব্যাকআপ সফল", "Backup saved", lang),
                    backup_path
                ),
                Err(e) => format!(
                    "{}: {e}",
                    tr("ব্যাকআপ ব্যর্থ", "Backup failed", lang)
                ),
            };
            if let Some(ui) = ui_handle.upgrade() {
                ui.set_status_message(SharedString::from(msg));
            }
        });
    }

    ui.run()
}

fn refresh_ui(
    ui: &AppWindow,
    db: &Database,
    site_id: i64,
    year: i32,
    month: u32,
    active_date: &str,
) {
    let lang = db.get_language();
    ui.set_is_bengali(lang == Language::Bn);
    ui.set_active_date(SharedString::from(fmt_num(active_date, lang)));
    ui.set_active_month_label(SharedString::from(tr("ডিসেম্বর ২০২৬", "December 2026", lang)));

    // Sites
    let sites = db.site_expense_summary(lang).unwrap_or_default();
    let all_sites = db.list_sites(false).unwrap_or_default();
    if let Some(s) = all_sites.iter().find(|s| s.id == site_id) {
        ui.set_active_site_name(SharedString::from(if lang == Language::Bn {
            s.name_bn.clone()
        } else {
            s.name_en.clone()
        }));
    }
    let ui_sites: Vec<UiSiteItem> = sites
        .iter()
        .map(|s| {
            let loc = all_sites
                .iter()
                .find(|a| a.id == s.site_id)
                .map(|a| a.location.clone())
                .unwrap_or_default();
            UiSiteItem {
                id: s.site_id as i32,
                name: SharedString::from(s.site_name.clone()),
                location: SharedString::from(loc),
                worker_count: SharedString::from(fmt_num(&s.worker_count.to_string(), lang)),
                working_days: SharedString::from(fmt_days(s.total_working_days, lang)),
                total_earned: SharedString::from(fmt_taka(s.total_wages_earned, lang)),
                remaining_balance: SharedString::from(fmt_taka(s.remaining_balance, lang)),
            }
        })
        .collect();
    ui.set_sites(ModelRc::new(VecModel::from(ui_sites)));

    // Daily attendance rows
    let att_map = db.get_attendance_for_date(site_id, active_date).unwrap_or_default();
    let site_workers = db.list_workers(true, Some(site_id)).unwrap_or_default();
    let ui_daily: Vec<UiDailyWorkerRow> = site_workers
        .iter()
        .map(|w| {
            let (st, ot) = att_map
                .get(&w.id)
                .map(|(s, h)| (s.code().to_string(), *h))
                .unwrap_or_else(|| (String::new(), 0.0));
            UiDailyWorkerRow {
                worker_id: w.id as i32,
                name: SharedString::from(w.display_name(lang).to_string()),
                designation: SharedString::from(w.designation.clone()),
                status: SharedString::from(st),
                overtime_hrs: SharedString::from(fmt_days(ot, lang)),
            }
        })
        .collect();
    ui.set_daily_workers(ModelRc::new(VecModel::from(ui_daily)));

    // Monthly register rows (1–31)
    let reg_rows = db
        .build_monthly_register(year, month, Some(site_id), lang)
        .unwrap_or_default();
    let ui_reg: Vec<UiRegisterRow> = reg_rows
        .into_iter()
        .map(|r| {
            let d = |i: usize| SharedString::from(r.days[i].clone());
            UiRegisterRow {
                serial: SharedString::from(fmt_num(&r.serial.to_string(), lang)),
                name: SharedString::from(r.name),
                designation: SharedString::from(r.designation),
                daily_wage: SharedString::from(fmt_taka(r.daily_wage, lang)),
                d1: d(0), d2: d(1), d3: d(2), d4: d(3), d5: d(4),
                d6: d(5), d7: d(6), d8: d(7), d9: d(8), d10: d(9),
                d11: d(10), d12: d(11), d13: d(12), d14: d(13), d15: d(14),
                d16: d(15), d17: d(16), d18: d(17), d19: d(18), d20: d(19),
                d21: d(20), d22: d(21), d23: d(22), d24: d(23), d25: d(24),
                d26: d(25), d27: d(26), d28: d(27), d29: d(28), d30: d(29), d31: d(30),
                present_total: SharedString::from(fmt_num(&r.present_total.to_string(), lang)),
                absent_total: SharedString::from(fmt_num(&r.absent_total.to_string(), lang)),
                half_total: SharedString::from(fmt_num(&r.half_day_total.to_string(), lang)),
                overtime_hrs: SharedString::from(fmt_days(r.overtime_hours, lang)),
                total_earned: SharedString::from(fmt_taka(r.total_earned, lang)),
            }
        })
        .collect();
    ui.set_register_rows(ModelRc::new(VecModel::from(ui_reg)));

    // Workers & ledger
    let workers = db.list_workers(false, None).unwrap_or_default();
    let ui_workers: Vec<UiWorkerItem> = workers
        .iter()
        .map(|w| {
            let sum = db.calculate_worker_summary(w.id, None, None).unwrap_or_default();
            let sname = all_sites
                .iter()
                .find(|s| Some(s.id) == w.assigned_site_id)
                .map(|s| {
                    if lang == Language::Bn {
                        s.name_bn.clone()
                    } else {
                        s.name_en.clone()
                    }
                })
                .unwrap_or_default();
            UiWorkerItem {
                id: w.id as i32,
                code: SharedString::from(w.worker_code.clone()),
                name: SharedString::from(w.display_name(lang).to_string()),
                designation: SharedString::from(w.designation.clone()),
                daily_wage: SharedString::from(fmt_taka(w.daily_wage, lang)),
                phone: SharedString::from(w.phone.clone()),
                site_name: SharedString::from(sname),
                working_days: SharedString::from(fmt_days(sum.working_days, lang)),
                total_earned: SharedString::from(fmt_taka(sum.total_earned, lang)),
                remaining_balance: SharedString::from(fmt_taka(sum.remaining_balance, lang)),
                is_active: w.is_active,
            }
        })
        .collect();
    ui.set_workers(ModelRc::new(VecModel::from(ui_workers)));
}

fn default_db_path() -> String {
    #[cfg(target_os = "android")]
    {
        "/data/data/com.sitekhata.app/files/sitekhata.db".to_string()
    }
    #[cfg(not(target_os = "android"))]
    {
        "sitekhata.db".to_string()
    }
}

fn default_backup_path() -> String {
    #[cfg(target_os = "android")]
    {
        "/data/data/com.sitekhata.app/files/sitekhata_backup.db".to_string()
    }
    #[cfg(not(target_os = "android"))]
    {
        "sitekhata_backup.db".to_string()
    }
}

#[cfg(target_os = "android")]
#[no_mangle]
fn android_main(app: slint::android::AndroidApp) {
    slint::android::init(app).expect("Failed to initialize Slint Android backend");
    let _ = run_app();
}
