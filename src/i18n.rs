use crate::models::Language;

/// Convert ASCII digits to Bengali numerals when language is Bengali.
pub fn fmt_num(s: &str, lang: Language) -> String {
    if lang == Language::En {
        return s.to_string();
    }
    s.chars()
        .map(|c| match c {
            '0' => '০',
            '1' => '১',
            '2' => '২',
            '3' => '৩',
            '4' => '৪',
            '5' => '৫',
            '6' => '৬',
            '7' => '৭',
            '8' => '৮',
            '9' => '৯',
            other => other,
        })
        .collect()
}

pub fn fmt_taka(amount: f64, lang: Language) -> String {
    let rounded = amount.round() as i64;
    let abs_val = rounded.abs();
    let s = format_with_commas_bd(abs_val);
    let prefix = if rounded < 0 { "-৳" } else { "৳" };
    let out = format!("{prefix}{s}");
    fmt_num(&out, lang)
}

/// Bangladeshi/Indian comma grouping (e.g. 1,68,000)
fn format_with_commas_bd(n: i64) -> String {
    let s = n.to_string();
    let len = s.len();
    if len <= 3 {
        return s;
    }
    let last3 = &s[len - 3..];
    let rest = &s[..len - 3];
    let mut parts = Vec::new();
    let mut i = rest.len();
    while i > 0 {
        let start = i.saturating_sub(2);
        parts.push(&rest[start..i]);
        i = start;
    }
    parts.reverse();
    format!("{},{}", parts.join(","), last3)
}

pub fn fmt_days(days: f64, lang: Language) -> String {
    let s = if (days - days.round()).abs() < 0.01 {
        format!("{}", days.round() as i64)
    } else {
        format!("{:.1}", days)
    };
    fmt_num(&s, lang)
}

pub fn tr<'a>(bn: &'a str, en: &'a str, lang: Language) -> &'a str {
    match lang {
        Language::Bn => bn,
        Language::En => en,
    }
}
