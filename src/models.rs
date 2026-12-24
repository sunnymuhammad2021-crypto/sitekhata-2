use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Language {
    Bn,
    En,
}

impl Language {
    pub fn as_str(&self) -> &'static str {
        match self {
            Language::Bn => "bn",
            Language::En => "en",
        }
    }

    pub fn from_str(s: &str) -> Self {
        match s {
            "en" | "EN" | "english" => Language::En,
            _ => Language::Bn,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AttendanceStatus {
    Present,
    Absent,
    HalfDay,
}

impl AttendanceStatus {
    pub fn code(&self) -> &'static str {
        match self {
            AttendanceStatus::Present => "P",
            AttendanceStatus::Absent => "A",
            AttendanceStatus::HalfDay => "H",
        }
    }

    pub fn from_code(s: &str) -> Option<Self> {
        match s.trim().to_uppercase().as_str() {
            "P" | "PRESENT" => Some(AttendanceStatus::Present),
            "A" | "ABSENT" => Some(AttendanceStatus::Absent),
            "H" | "HALF" | "HALFDAY" | "HALF_DAY" => Some(AttendanceStatus::HalfDay),
            _ => None,
        }
    }

    /// Working day weight: Present = 1.0, Half Day = 0.5, Absent = 0.0
    pub fn day_weight(&self) -> f64 {
        match self {
            AttendanceStatus::Present => 1.0,
            AttendanceStatus::HalfDay => 0.5,
            AttendanceStatus::Absent => 0.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Site {
    pub id: i64,
    pub code: String,
    pub name_bn: String,
    pub name_en: String,
    pub location: String,
    pub is_active: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Worker {
    pub id: i64,
    pub worker_code: String,
    pub name_bn: String,
    pub name_en: String,
    pub photo_path: Option<String>,
    pub phone: String,
    pub address: String,
    pub emergency_contact: String,
    pub designation: String, // Mistri / Helper / Other
    pub daily_wage: f64,
    pub overtime_rate: f64, // per hour
    pub joining_date: String, // YYYY-MM-DD
    pub assigned_site_id: Option<i64>,
    pub is_active: bool,
}

impl Worker {
    pub fn display_name(&self, lang: Language) -> &str {
        match lang {
            Language::Bn => {
                if !self.name_bn.is_empty() {
                    &self.name_bn
                } else {
                    &self.name_en
                }
            }
            Language::En => {
                if !self.name_en.is_empty() {
                    &self.name_en
                } else {
                    &self.name_bn
                }
            }
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AttendanceRecord {
    pub id: i64,
    pub worker_id: i64,
    pub site_id: i64,
    pub work_date: String, // YYYY-MM-DD
    pub status: AttendanceStatus,
    pub daily_wage_snapshot: f64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OvertimeRecord {
    pub id: i64,
    pub worker_id: i64,
    pub site_id: i64,
    pub work_date: String, // YYYY-MM-DD
    pub hours: f64,
    pub rate_snapshot: f64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvanceRecord {
    pub id: i64,
    pub worker_id: i64,
    pub site_id: Option<i64>,
    pub tx_date: String,
    pub amount: f64,
    pub notes: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaymentRecord {
    pub id: i64,
    pub worker_id: i64,
    pub site_id: Option<i64>,
    pub tx_date: String,
    pub amount: f64,
    pub method: String, // Cash / bKash / Nagad / Bank
    pub notes: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct WorkerSummary {
    pub worker_id: i64,
    pub present_days: i64,
    pub half_days: i64,
    pub absent_days: i64,
    /// Present * 1.0 + HalfDay * 0.5
    pub working_days: f64,
    pub overtime_hours: f64,
    pub base_wages: f64,
    pub overtime_earnings: f64,
    pub total_earned: f64,
    pub total_advances: f64,
    pub total_payments: f64,
    /// TotalEarned - TotalAdvances - TotalPayments
    pub remaining_balance: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RegisterRow {
    pub serial: i32,
    pub worker_id: i64,
    pub worker_code: String,
    pub name: String,
    pub designation: String,
    pub daily_wage: f64,
    /// Index 0..30 corresponds to day 1..=31. Value: "P", "A", "H", or ""
    pub days: [String; 31],
    pub present_total: i32,
    pub absent_total: i32,
    pub half_day_total: i32,
    pub working_days: f64,
    pub overtime_hours: f64,
    pub total_earned: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SiteExpenseSummary {
    pub site_id: i64,
    pub site_name: String,
    pub worker_count: i64,
    pub total_working_days: f64,
    pub total_overtime_hours: f64,
    pub total_wages_earned: f64,
    pub total_advances: f64,
    pub total_payments: f64,
    pub remaining_balance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DateFilter {
    ThisWeek,
    ThisMonth,
    LastMonth,
    AllTime,
}
