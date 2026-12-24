# SiteKhata 2.0 (সাইটখাতা ২.০)

Offline-first construction worker attendance (**হাজিরা খাতা**) and wage management app built from scratch with **Rust**, **Slint UI**, and **bundled SQLite**.

## Features Implemented
- **Traditional হাজিরা খাতা (Monthly Register 1–31)**: Spreadsheet-style rectangular cells with horizontal scrolling, serial number, worker name, designation, daily wage, P/A/H marks, overtime hours, and total earned wages.
- **Daily Attendance Entry (`হাজিরা`)**: Individual P (1 day), H (0.5 day), A (0 day) entry with duplicate prevention via SQLite `UNIQUE(worker_id, site_id, work_date)`.
- **Automatic Working Day & Wage Calculations**:
  - `Working Days = Present + (Half Days × 0.5)`
  - `Total Earned = (Working Days × Daily Wage) + Overtime Earnings`
  - `Remaining Balance = Total Earned - Advances - Payments`
  - Advances and payments are stored in separate tables to prevent double-counting.
- **Clickable Worker Profiles (`কর্মী`)**: Shows Worker ID, designation, daily wage, working days, half/absent days, overtime hours, total earned, advances, payments, and remaining balance.
- **Multi-Site Support (`সাইট`)**: Permanent worker & site IDs with site-wise expense summaries.
- **Bilingual UI (বাংলা | English)**: Instant toggle with Bengali numeral (`০–৯`) and Bangladeshi Taka (`৳1,68,000`) formatting.
- **Offline SQLite Backup & Integrity Check (`ব্যাকআপ`)**: Safe `VACUUM INTO` backups and `PRAGMA integrity_check`.

## Project Structure
- `Cargo.toml` — Rust + Slint + bundled SQLite + Android ARM64 `cdylib` metadata
- `build.rs` — Compiles `ui/app.slint`
- `src/models.rs` — Domain structs (`Worker`, `Site`, `AttendanceStatus`, `WorkerSummary`, `RegisterRow`, `SiteExpenseSummary`)
- `src/i18n.rs` — Bilingual labels, Bengali numerals, and Taka formatting
- `src/db.rs` — SQLite schema, unique constraints, calculations, register builder, backup, demo seed (including Abir example)
- `src/lib.rs` — Wires Slint UI callbacks to SQLite + `android_main` entry point
- `src/main.rs` — Desktop runner
- `ui/app.slint` — Traditional register Slint UI
- `tests/sitekhata_tests.rs` — Automated tests for wage math, duplicate prevention, overtime, register generation, and data integrity
- `.github/workflows/android-apk.yml` — Free GitHub Actions workflow to build the ARM64 Android APK

## Running Tests Locally
```bash
cargo test
```

## Building & Downloading the Android ARM64 APK (Free via GitHub Actions)
1. Push this `sitekhata/` directory to a GitHub repository.
2. Open the **Actions** tab on GitHub.
3. Wait for **Build SiteKhata Android ARM64 APK** to finish (or click **Run workflow**).
4. Under **Artifacts**, download **`SiteKhata-2.0-arm64-apk`**.
5. Transfer the `.apk` to your Infinix X6816C (Android 11), allow "Install unknown apps", and tap to install.
