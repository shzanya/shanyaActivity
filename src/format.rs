use chrono::{Datelike, NaiveDate};

use crate::i18n::t;

pub fn duration(secs: u64) -> String {
    let text = t();
    let (h, m) = (secs / 3600, secs % 3600 / 60);
    match (h, m) {
        (0, 0) => format!("{secs} {}", text.seconds),
        (0, m) => format!("{m} {}", text.minutes),
        (h, m) => format!("{h} {} {m:02} {}", text.hours, text.minutes),
    }
}

pub fn percent(value: f32) -> String {
    if value >= 10.0 { format!("{value:.0}") } else { format!("{value:.1}") }
}

pub fn gigabytes(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0 * 1024.0)
}

pub fn memory(bytes: u64) -> String {
    let text = t();
    let mb = bytes as f64 / (1024.0 * 1024.0);
    if mb < 1.0 {
        return format!("<1 {}", text.megabytes);
    }
    if mb >= 1024.0 { format!("{:.1} {}", mb / 1024.0, text.gigabytes) } else { format!("{mb:.0} {}", text.megabytes) }
}

pub fn size(bytes: u64) -> String {
    let gb = gigabytes(bytes);
    if gb >= 1000.0 { format!("{:.1} TB", gb / 1024.0) } else { format!("{gb:.0} GB") }
}

pub fn date_short(date: NaiveDate) -> String {
    date.format("%d.%m").to_string()
}

pub fn date_long(date: NaiveDate) -> String {
    let text = t();
    let weekday = text.weekdays[date.weekday().num_days_from_monday() as usize];
    format!("{weekday}, {} {}", date.day(), text.months[date.month0() as usize])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn durations() {
        assert_eq!(duration(42), "42 с");
        assert_eq!(duration(600), "10 мин");
        assert_eq!(duration(3600 + 5 * 60), "1 ч 05 мин");
    }

    #[test]
    fn units() {
        assert_eq!(memory(300 * 1024 * 1024), "300 МБ");
        assert_eq!(memory(3 * 1024 * 1024 * 1024), "3.0 ГБ");
        assert_eq!(size(500 * 1024 * 1024 * 1024), "500 GB");
    }

    #[test]
    fn dates() {
        let date = NaiveDate::from_ymd_opt(2026, 12, 7).unwrap();
        assert_eq!(date_short(date), "07.12");
        assert_eq!(date_long(date), "пн, 7 дек");
    }
}
