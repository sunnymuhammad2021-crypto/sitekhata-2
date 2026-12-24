use crate::models::*;
use chrono::{Datelike, NaiveDate};
use rusqlite::{params, Connection, Result};
use std::collections::HashMap;
use std::path::Path;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open<P: AsRef<Path>>(path: P) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    pub fn open_in_memory() -> Result<Self> {
        let conn = Connection::open_in_memory()?;
        let db = Self { conn };
        db.init_schema()?;
        Ok(db)
    }

    fn init_schema(&self) -> Result<()> {
        self.conn.execute_batch(
            "
            PRAGMA foreign_keys = ON;
            PRAGMA journal_mode = WAL;

            CREATE TABLE IF NOT EXISTS sites (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                code TEXT NOT NULL UNIQUE,
                name_bn TEXT NOT NULL,
                name_en TEXT NOT NULL,
                location TEXT NOT NULL DEFAULT '',
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS workers (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                worker_code TEXT NOT NULL UNIQUE,
                name_bn TEXT NOT NULL,
                name_en TEXT NOT NULL DEFAULT '',
                photo_path TEXT,
                phone TEXT NOT NULL DEFAULT '',
                address TEXT NOT NULL DEFAULT '',
                emergency_contact TEXT NOT NULL DEFAULT '',
                designation TEXT NOT NULL DEFAULT 'Mistri',
                daily_wage REAL NOT NULL CHECK(daily_wage >= 0),
                overtime_rate REAL NOT NULL DEFAULT 0 CHECK(overtime_rate >= 0),
                joining_date TEXT NOT NULL DEFAULT (date('now')),
                assigned_site_id INTEGER REFERENCES sites(id) ON DELETE SET NULL,
                is_active INTEGER NOT NULL DEFAULT 1,
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS site_assignments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                worker_id INTEGER NOT NULL REFERENCES workers(id) ON DELETE CASCADE,
                site_id INTEGER NOT NULL REFERENCES sites(id) ON DELETE CASCADE,
                assigned_from TEXT NOT NULL DEFAULT (date('now')),
                is_current INTEGER NOT NULL DEFAULT 1,
                UNIQUE(worker_id, site_id, assigned_from)
            );

            CREATE TABLE IF NOT EXISTS attendance (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                worker_id INTEGER NOT NULL REFERENCES workers(id) ON DELETE RESTRICT,
                site_id INTEGER NOT NULL REFERENCES sites(id) ON DELETE RESTRICT,
                work_date TEXT NOT NULL,
                status TEXT NOT NULL CHECK(status IN ('P', 'A', 'H')),
                daily_wage_snapshot REAL NOT NULL CHECK(daily_wage_snapshot >= 0),
                notes TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(worker_id, site_id, work_date)
            );

            CREATE TABLE IF NOT EXISTS overtime (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                worker_id INTEGER NOT NULL REFERENCES workers(id) ON DELETE RESTRICT,
                site_id INTEGER NOT NULL REFERENCES sites(id) ON DELETE RESTRICT,
                work_date TEXT NOT NULL,
                hours REAL NOT NULL DEFAULT 0 CHECK(hours >= 0),
                rate_snapshot REAL NOT NULL DEFAULT 0 CHECK(rate_snapshot >= 0),
                notes TEXT NOT NULL DEFAULT '',
                updated_at TEXT NOT NULL DEFAULT (datetime('now')),
                UNIQUE(worker_id, site_id, work_date)
            );

            CREATE TABLE IF NOT EXISTS advances (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                worker_id INTEGER NOT NULL REFERENCES workers(id) ON DELETE RESTRICT,
                site_id INTEGER REFERENCES sites(id) ON DELETE SET NULL,
                tx_date TEXT NOT NULL,
                amount REAL NOT NULL CHECK(amount > 0),
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS payments (
                id INTEGER PRIMARY KEY AUTOINCREMENT,
                worker_id INTEGER NOT NULL REFERENCES workers(id) ON DELETE RESTRICT,
                site_id INTEGER REFERENCES sites(id) ON DELETE SET NULL,
                tx_date TEXT NOT NULL,
                amount REAL NOT NULL CHECK(amount > 0),
                method TEXT NOT NULL DEFAULT 'Cash',
                notes TEXT NOT NULL DEFAULT '',
                created_at TEXT NOT NULL DEFAULT (datetime('now'))
            );

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_attendance_date ON attendance(work_date);
            CREATE INDEX IF NOT EXISTS idx_attendance_worker ON attendance(worker_id);
            CREATE INDEX IF NOT EXISTS idx_overtime_worker ON overtime(worker_id);
            CREATE INDEX IF NOT EXISTS idx_advances_worker ON advances(worker_id);
            CREATE INDEX IF NOT EXISTS idx_payments_worker ON payments(worker_id);
            ",
        )?;
        Ok(())
    }

    // --- Settings ---

    pub fn get_setting(&self, key: &str, default: &str) -> String {
        self.conn
            .query_row(
                "SELECT value FROM settings WHERE key = ?1",
                params![key],
                |row| row.get(0),
            )
            .unwrap_or_else(|_| default.to_string())
    }

    pub fn set_setting(&self, key: &str, value: &str) -> Result<()> {
        self.conn.execute(
            "INSERT INTO settings (key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
        Ok(())
    }

    pub fn get_language(&self) -> Language {
        Language::from_str(&self.get_setting("language", "bn"))
    }

    pub fn set_language(&self, lang: Language) -> Result<()> {
        self.set_setting("language", lang.as_str())
    }

    // --- Sites ---

    pub fn add_site(&self, code: &str, name_bn: &str, name_en: &str, location: &str) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO sites (code, name_bn, name_en, location) VALUES (?1, ?2, ?3, ?4)",
            params![code, name_bn, name_en, location],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_sites(&self, active_only: bool) -> Result<Vec<Site>> {
        let sql = if active_only {
            "SELECT id, code, name_bn, name_en, location, is_active FROM sites WHERE is_active = 1 ORDER BY id ASC"
        } else {
            "SELECT id, code, name_bn, name_en, location, is_active FROM sites ORDER BY id ASC"
        };
        let mut stmt = self.conn.prepare(sql)?;
        let rows = stmt.query_map([], |row| {
            Ok(Site {
                id: row.get(0)?,
                code: row.get(1)?,
                name_bn: row.get(2)?,
                name_en: row.get(3)?,
                location: row.get(4)?,
                is_active: row.get::<_, i64>(5)? != 0,
            })
        })?;
        rows.collect()
    }

    // --- Workers ---

    #[allow(clippy::too_many_arguments)]
    pub fn add_worker(
        &self,
        worker_code: &str,
        name_bn: &str,
        name_en: &str,
        phone: &str,
        address: &str,
        emergency_contact: &str,
        designation: &str,
        daily_wage: f64,
        overtime_rate: f64,
        joining_date: &str,
        assigned_site_id: Option<i64>,
    ) -> Result<i64> {
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO workers (
                worker_code, name_bn, name_en, phone, address, emergency_contact,
                designation, daily_wage, overtime_rate, joining_date, assigned_site_id
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)",
            params![
                worker_code,
                name_bn,
                name_en,
                phone,
                address,
                emergency_contact,
                designation,
                daily_wage,
                overtime_rate,
                joining_date,
                assigned_site_id
            ],
        )?;
        let worker_id = tx.last_insert_rowid();
        if let Some(site_id) = assigned_site_id {
            tx.execute(
                "INSERT OR IGNORE INTO site_assignments (worker_id, site_id, assigned_from, is_current)
                 VALUES (?1, ?2, ?3, 1)",
                params![worker_id, site_id, joining_date],
            )?;
        }
        tx.commit()?;
        Ok(worker_id)
    }

    pub fn update_worker(&self, w: &Worker) -> Result<()> {
        let is_active = if w.is_active { 1 } else { 0 };
        self.conn.execute(
            "UPDATE workers SET
                name_bn = ?1, name_en = ?2, photo_path = ?3, phone = ?4,
                address = ?5, emergency_contact = ?6, designation = ?7,
                daily_wage = ?8, overtime_rate = ?9, joining_date = ?10,
                assigned_site_id = ?11, is_active = ?12
             WHERE id = ?13",
            params![
                w.name_bn,
                w.name_en,
                w.photo_path,
                w.phone,
                w.address,
                w.emergency_contact,
                w.designation,
                w.daily_wage,
                w.overtime_rate,
                w.joining_date,
                w.assigned_site_id,
                is_active,
                w.id
            ],
        )?;
        Ok(())
    }

    pub fn set_worker_active(&self, worker_id: i64, active: bool) -> Result<()> {
        self.conn.execute(
            "UPDATE workers SET is_active = ?1 WHERE id = ?2",
            params![if active { 1 } else { 0 }, worker_id],
        )?;
        Ok(())
    }

    pub fn get_worker(&self, worker_id: i64) -> Result<Worker> {
        self.conn.query_row(
            "SELECT id, worker_code, name_bn, name_en, photo_path, phone, address,
                    emergency_contact, designation, daily_wage, overtime_rate,
                    joining_date, assigned_site_id, is_active
             FROM workers WHERE id = ?1",
            params![worker_id],
            Self::map_worker,
        )
    }

    pub fn list_workers(&self, active_only: bool, site_id: Option<i64>) -> Result<Vec<Worker>> {
        let mut sql = String::from(
            "SELECT id, worker_code, name_bn, name_en, photo_path, phone, address,
                    emergency_contact, designation, daily_wage, overtime_rate,
                    joining_date, assigned_site_id, is_active
             FROM workers WHERE 1=1",
        );
        if active_only {
            sql.push_str(" AND is_active = 1");
        }
        if site_id.is_some() {
            sql.push_str(" AND assigned_site_id = ?1");
        }
        sql.push_str(" ORDER BY id ASC");

        let mut stmt = self.conn.prepare(&sql)?;
        let rows = if let Some(sid) = site_id {
            stmt.query_map(params![sid], Self::map_worker)?
                .collect::<Result<Vec<_>>>()?
        } else {
            stmt.query_map([], Self::map_worker)?
                .collect::<Result<Vec<_>>>()?
        };
        Ok(rows)
    }

    fn map_worker(row: &rusqlite::Row<'_>) -> Result<Worker> {
        Ok(Worker {
            id: row.get(0)?,
            worker_code: row.get(1)?,
            name_bn: row.get(2)?,
            name_en: row.get(3)?,
            photo_path: row.get(4)?,
            phone: row.get(5)?,
            address: row.get(6)?,
            emergency_contact: row.get(7)?,
            designation: row.get(8)?,
            daily_wage: row.get(9)?,
            overtime_rate: row.get(10)?,
            joining_date: row.get(11)?,
            assigned_site_id: row.get(12)?,
            is_active: row.get::<_, i64>(13)? != 0,
        })
    }

    // --- Attendance & Overtime (prevent duplicates via UNIQUE constraints) ---

    pub fn record_attendance(
        &self,
        worker_id: i64,
        site_id: i64,
        work_date: &str,
        status: AttendanceStatus,
        notes: &str,
    ) -> Result<()> {
        let wage: f64 = self.conn.query_row(
            "SELECT daily_wage FROM workers WHERE id = ?1",
            params![worker_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO attendance (worker_id, site_id, work_date, status, daily_wage_snapshot, notes, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'))
             ON CONFLICT(worker_id, site_id, work_date) DO UPDATE SET
                status = excluded.status,
                notes = excluded.notes,
                updated_at = datetime('now')",
            params![worker_id, site_id, work_date, status.code(), wage, notes],
        )?;
        Ok(())
    }

    pub fn record_overtime(
        &self,
        worker_id: i64,
        site_id: i64,
        work_date: &str,
        hours: f64,
        notes: &str,
    ) -> Result<()> {
        let rate: f64 = self.conn.query_row(
            "SELECT overtime_rate FROM workers WHERE id = ?1",
            params![worker_id],
            |r| r.get(0),
        )?;
        self.conn.execute(
            "INSERT INTO overtime (worker_id, site_id, work_date, hours, rate_snapshot, notes, updated_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, datetime('now'))
             ON CONFLICT(worker_id, site_id, work_date) DO UPDATE SET
                hours = excluded.hours,
                notes = excluded.notes,
                updated_at = datetime('now')",
            params![worker_id, site_id, work_date, hours.max(0.0), rate, notes],
        )?;
        Ok(())
    }

    pub fn get_attendance_for_date(
        &self,
        site_id: i64,
        work_date: &str,
    ) -> Result<HashMap<i64, (AttendanceStatus, f64)>> {
        let mut map: HashMap<i64, (AttendanceStatus, f64)> = HashMap::new();
        let mut stmt = self.conn.prepare(
            "SELECT worker_id, status FROM attendance WHERE site_id = ?1 AND work_date = ?2",
        )?;
        let rows = stmt.query_map(params![site_id, work_date], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))
        })?;
        for r in rows {
            let (wid, code) = r?;
            if let Some(st) = AttendanceStatus::from_code(&code) {
                map.insert(wid, (st, 0.0));
            }
        }
        let mut ot_stmt = self.conn.prepare(
            "SELECT worker_id, hours FROM overtime WHERE site_id = ?1 AND work_date = ?2",
        )?;
        let ot_rows = ot_stmt.query_map(params![site_id, work_date], |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?))
        })?;
        for r in ot_rows {
            let (wid, hrs) = r?;
            if let Some(entry) = map.get_mut(&wid) {
                entry.1 = hrs;
            }
        }
        Ok(map)
    }

    // --- Financial Transactions (Advances & Payments are strictly separate tables) ---

    pub fn add_advance(
        &self,
        worker_id: i64,
        site_id: Option<i64>,
        tx_date: &str,
        amount: f64,
        notes: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO advances (worker_id, site_id, tx_date, amount, notes)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![worker_id, site_id, tx_date, amount, notes],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn add_payment(
        &self,
        worker_id: i64,
        site_id: Option<i64>,
        tx_date: &str,
        amount: f64,
        method: &str,
        notes: &str,
    ) -> Result<i64> {
        self.conn.execute(
            "INSERT INTO payments (worker_id, site_id, tx_date, amount, method, notes)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![worker_id, site_id, tx_date, amount, method, notes],
        )?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn list_advances(&self, worker_id: i64) -> Result<Vec<AdvanceRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, worker_id, site_id, tx_date, amount, notes
             FROM advances WHERE worker_id = ?1 ORDER BY tx_date DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![worker_id], |r| {
            Ok(AdvanceRecord {
                id: r.get(0)?,
                worker_id: r.get(1)?,
                site_id: r.get(2)?,
                tx_date: r.get(3)?,
                amount: r.get(4)?,
                notes: r.get(5)?,
            })
        })?;
        rows.collect()
    }

    pub fn list_payments(&self, worker_id: i64) -> Result<Vec<PaymentRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, worker_id, site_id, tx_date, amount, method, notes
             FROM payments WHERE worker_id = ?1 ORDER BY tx_date DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![worker_id], |r| {
            Ok(PaymentRecord {
                id: r.get(0)?,
                worker_id: r.get(1)?,
                site_id: r.get(2)?,
                tx_date: r.get(3)?,
                amount: r.get(4)?,
                method: r.get(5)?,
                notes: r.get(6)?,
            })
        })?;
        rows.collect()
    }

    pub fn list_worker_attendance(&self, worker_id: i64) -> Result<Vec<AttendanceRecord>> {
        let mut stmt = self.conn.prepare(
            "SELECT id, worker_id, site_id, work_date, status, daily_wage_snapshot, notes
             FROM attendance WHERE worker_id = ?1 ORDER BY work_date DESC, id DESC",
        )?;
        let rows = stmt.query_map(params![worker_id], |r| {
            let code: String = r.get(4)?;
            Ok(AttendanceRecord {
                id: r.get(0)?,
                worker_id: r.get(1)?,
                site_id: r.get(2)?,
                work_date: r.get(3)?,
                status: AttendanceStatus::from_code(&code).unwrap_or(AttendanceStatus::Absent),
                daily_wage_snapshot: r.get(5)?,
                notes: r.get(6)?,
            })
        })?;
        rows.collect()
    }

    // --- Automatic Working Day & Wage Calculations ---

    pub fn calculate_worker_summary(
        &self,
        worker_id: i64,
        from_date: Option<&str>,
        to_date: Option<&str>,
    ) -> Result<WorkerSummary> {
        let start = from_date.unwrap_or("0000-01-01");
        let end = to_date.unwrap_or("9999-12-31");

        let (present_days, half_days, absent_days, base_wages): (i64, i64, i64, f64) = self
            .conn
            .query_row(
                "SELECT
                    COALESCE(SUM(CASE WHEN status = 'P' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN status = 'H' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(CASE WHEN status = 'A' THEN 1 ELSE 0 END), 0),
                    COALESCE(SUM(
                        CASE status
                            WHEN 'P' THEN daily_wage_snapshot
                            WHEN 'H' THEN daily_wage_snapshot * 0.5
                            ELSE 0.0
                        END
                    ), 0.0)
                 FROM attendance
                 WHERE worker_id = ?1 AND work_date >= ?2 AND work_date <= ?3",
                params![worker_id, start, end],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)),
            )?;

        let (overtime_hours, overtime_earnings): (f64, f64) = self.conn.query_row(
            "SELECT
                COALESCE(SUM(hours), 0.0),
                COALESCE(SUM(hours * rate_snapshot), 0.0)
             FROM overtime
             WHERE worker_id = ?1 AND work_date >= ?2 AND work_date <= ?3",
            params![worker_id, start, end],
            |r| Ok((r.get(0)?, r.get(1)?)),
        )?;

        let total_advances: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(amount), 0.0) FROM advances
             WHERE worker_id = ?1 AND tx_date >= ?2 AND tx_date <= ?3",
            params![worker_id, start, end],
            |r| r.get(0),
        )?;

        let total_payments: f64 = self.conn.query_row(
            "SELECT COALESCE(SUM(amount), 0.0) FROM payments
             WHERE worker_id = ?1 AND tx_date >= ?2 AND tx_date <= ?3",
            params![worker_id, start, end],
            |r| r.get(0),
        )?;

        let working_days = (present_days as f64) + (half_days as f64) * 0.5;
        let total_earned = base_wages + overtime_earnings;
        let remaining_balance = total_earned - total_advances - total_payments;

        Ok(WorkerSummary {
            worker_id,
            present_days,
            half_days,
            absent_days,
            working_days,
            overtime_hours,
            base_wages,
            overtime_earnings,
            total_earned,
            total_advances,
            total_payments,
            remaining_balance,
        })
    }

    // --- Monthly Traditional Attendance Register (হাজিরা খাতা 1–31) ---

    pub fn build_monthly_register(
        &self,
        year: i32,
        month: u32,
        site_id: Option<i64>,
        lang: Language,
    ) -> Result<Vec<RegisterRow>> {
        let workers = self.list_workers(false, site_id)?;
        let prefix = format!("{year:04}-{month:02}-");
        let mut rows = Vec::with_capacity(workers.len());

        for (idx, w) in workers.iter().enumerate() {
            let mut days: [String; 31] = Default::default();
            let mut present_total = 0i32;
            let mut absent_total = 0i32;
            let mut half_day_total = 0i32;
            let mut base_wages = 0.0f64;

            let sql = if site_id.is_some() {
                "SELECT work_date, status, daily_wage_snapshot FROM attendance
                 WHERE worker_id = ?1 AND work_date LIKE ?2 AND site_id = ?3"
            } else {
                "SELECT work_date, status, daily_wage_snapshot FROM attendance
                 WHERE worker_id = ?1 AND work_date LIKE ?2"
            };
            let like_pattern = format!("{prefix}%");
            let mut stmt = self.conn.prepare(sql)?;
            let records: Vec<(String, String, f64)> = if let Some(sid) = site_id {
                stmt.query_map(params![w.id, like_pattern, sid], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?
                .collect::<Result<Vec<_>>>()?
            } else {
                stmt.query_map(params![w.id, like_pattern], |r| {
                    Ok((r.get(0)?, r.get(1)?, r.get(2)?))
                })?
                .collect::<Result<Vec<_>>>()?
            };

            for (date_str, code, wage) in records {
                if let Ok(d) = NaiveDate::parse_from_str(&date_str, "%Y-%m-%d") {
                    let day_idx = (d.day() as usize).saturating_sub(1);
                    if day_idx < 31 {
                        days[day_idx] = code.clone();
                    }
                }
                match AttendanceStatus::from_code(&code) {
                    Some(AttendanceStatus::Present) => {
                        present_total += 1;
                        base_wages += wage;
                    }
                    Some(AttendanceStatus::HalfDay) => {
                        half_day_total += 1;
                        base_wages += wage * 0.5;
                    }
                    Some(AttendanceStatus::Absent) => {
                        absent_total += 1;
                    }
                    None => {}
                }
            }

            let ot_sql = if site_id.is_some() {
                "SELECT COALESCE(SUM(hours), 0.0), COALESCE(SUM(hours * rate_snapshot), 0.0)
                 FROM overtime WHERE worker_id = ?1 AND work_date LIKE ?2 AND site_id = ?3"
            } else {
                "SELECT COALESCE(SUM(hours), 0.0), COALESCE(SUM(hours * rate_snapshot), 0.0)
                 FROM overtime WHERE worker_id = ?1 AND work_date LIKE ?2"
            };
            let (overtime_hours, ot_earnings): (f64, f64) = if let Some(sid) = site_id {
                self.conn
                    .query_row(ot_sql, params![w.id, like_pattern, sid], |r| {
                        Ok((r.get(0)?, r.get(1)?))
                    })?
            } else {
                self.conn
                    .query_row(ot_sql, params![w.id, like_pattern], |r| {
                        Ok((r.get(0)?, r.get(1)?))
                    })?
            };

            let working_days = (present_total as f64) + (half_day_total as f64) * 0.5;

            rows.push(RegisterRow {
                serial: (idx + 1) as i32,
                worker_id: w.id,
                worker_code: w.worker_code.clone(),
                name: w.display_name(lang).to_string(),
                designation: w.designation.clone(),
                daily_wage: w.daily_wage,
                days,
                present_total,
                absent_total,
                half_day_total,
                working_days,
                overtime_hours,
                total_earned: base_wages + ot_earnings,
            });
        }

        Ok(rows)
    }

    // --- Site-wise Expense Summary ---

    pub fn site_expense_summary(&self, lang: Language) -> Result<Vec<SiteExpenseSummary>> {
        let sites = self.list_sites(false)?;
        let mut out = Vec::with_capacity(sites.len());
        for s in sites {
            let worker_count: i64 = self.conn.query_row(
                "SELECT COUNT(*) FROM workers WHERE assigned_site_id = ?1 AND is_active = 1",
                params![s.id],
                |r| r.get(0),
            )?;
            let (total_working_days, base_wages): (f64, f64) = self.conn.query_row(
                "SELECT
                    COALESCE(SUM(CASE status WHEN 'P' THEN 1.0 WHEN 'H' THEN 0.5 ELSE 0.0 END), 0.0),
                    COALESCE(SUM(CASE status WHEN 'P' THEN daily_wage_snapshot WHEN 'H' THEN daily_wage_snapshot * 0.5 ELSE 0.0 END), 0.0)
                 FROM attendance WHERE site_id = ?1",
                params![s.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let (total_overtime_hours, ot_earnings): (f64, f64) = self.conn.query_row(
                "SELECT COALESCE(SUM(hours), 0.0), COALESCE(SUM(hours * rate_snapshot), 0.0)
                 FROM overtime WHERE site_id = ?1",
                params![s.id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )?;
            let total_advances: f64 = self.conn.query_row(
                "SELECT COALESCE(SUM(amount), 0.0) FROM advances WHERE site_id = ?1",
                params![s.id],
                |r| r.get(0),
            )?;
            let total_payments: f64 = self.conn.query_row(
                "SELECT COALESCE(SUM(amount), 0.0) FROM payments WHERE site_id = ?1",
                params![s.id],
                |r| r.get(0),
            )?;
            let total_wages_earned = base_wages + ot_earnings;
            out.push(SiteExpenseSummary {
                site_id: s.id,
                site_name: if lang == Language::Bn {
                    s.name_bn
                } else {
                    s.name_en
                },
                worker_count,
                total_working_days,
                total_overtime_hours,
                total_wages_earned,
                total_advances,
                total_payments,
                remaining_balance: total_wages_earned - total_advances - total_payments,
            });
        }
        Ok(out)
    }

    // --- Backup & Integrity Check ---

    pub fn integrity_check(&self) -> Result<String> {
        self.conn
            .query_row("PRAGMA integrity_check", [], |r| r.get(0))
    }

    pub fn backup_to_file<P: AsRef<Path>>(&self, dest: P) -> Result<()> {
        let dest_str = dest.as_ref().to_string_lossy().replace('\'', "''");
        self.conn
            .execute_batch(&format!("VACUUM INTO '{dest_str}';"))?;
        Ok(())
    }

    // --- Seed initial sample data for a brand-new install ---

    pub fn seed_demo_data_if_empty(&self) -> Result<()> {
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM sites", [], |r| r.get(0))?;
        if count > 0 {
            return Ok(());
        }

        let site1 = self.add_site("SITE-01", "মিরপুর-১০ ভবন", "Mirpur-10 Building", "Mirpur-10, Dhaka")?;
        let site2 = self.add_site("SITE-02", "উত্তরা সেক্টর-১১", "Uttara Sector-11", "Uttara, Dhaka")?;

        let abir = self.add_worker(
            "SK-001", "আবির হোসেন", "Abir Hossain", "01711-000001", "Mirpur, Dhaka",
            "01711-111111", "Mistri", 800.0, 100.0, "2026-01-01", Some(site1),
        )?;
        let karim = self.add_worker(
            "SK-002", "করিম মিয়া", "Karim Mia", "01711-000002", "Badda, Dhaka",
            "01711-222222", "Helper", 550.0, 70.0, "2026-01-05", Some(site1),
        )?;
        let rahim = self.add_worker(
            "SK-003", "রহিম উদ্দিন", "Rahim Uddin", "01711-000003", "Uttara, Dhaka",
            "01711-333333", "Mistri", 850.0, 110.0, "2026-02-01", Some(site2),
        )?;

        // Abir: 20 Present days, 2 Half days, 3 Absent days => 21 working days = ৳16,800
        for day in 1..=20u32 {
            let date = format!("2026-12-{day:02}");
            self.record_attendance(abir, site1, &date, AttendanceStatus::Present, "")?;
        }
        self.record_attendance(abir, site1, "2026-12-21", AttendanceStatus::HalfDay, "")?;
        self.record_attendance(abir, site1, "2026-12-22", AttendanceStatus::HalfDay, "")?;
        self.record_attendance(abir, site1, "2026-12-23", AttendanceStatus::Absent, "")?;
        self.record_attendance(abir, site1, "2026-12-24", AttendanceStatus::Absent, "")?;
        self.record_attendance(abir, site1, "2026-12-25", AttendanceStatus::Absent, "")?;

        // Abir: Advance ৳3,000, Payment ৳5,000 => Remaining ৳8,800
        self.add_advance(abir, Some(site1), "2026-12-05", 3000.0, "মাসের অগ্রিম / Monthly advance")?;
        self.add_payment(abir, Some(site1), "2026-12-15", 5000.0, "Cash", "আংশিক বেতন / Partial payment")?;

        // Karim sample attendance
        for day in 1..=15u32 {
            let date = format!("2026-12-{day:02}");
            self.record_attendance(karim, site1, &date, AttendanceStatus::Present, "")?;
        }
        self.record_overtime(karim, site1, "2026-12-10", 2.0, "ঢালাই কাজ")?;
        self.add_advance(karim, Some(site1), "2026-12-07", 2000.0, "জরুরি খরচ")?;

        // Rahim sample attendance
        for day in 1..=12u32 {
            let date = format!("2026-12-{day:02}");
            self.record_attendance(rahim, site2, &date, AttendanceStatus::Present, "")?;
        }
        self.add_payment(rahim, Some(site2), "2026-12-12", 4000.0, "bKash", "সাপ্তাহিক পেমেন্ট")?;

        self.set_language(Language::Bn)?;
        Ok(())
    }
}
