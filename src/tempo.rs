//! Dates: the server writes them in UTC, people read them in their own time.
use chrono::{DateTime, Datelike, Local, NaiveDate, SecondsFormat, TimeZone, Utc};
use crate::lingua;

/// Milliseconds from an ISO time.
pub fn istante(s: &str) -> Option<i64> { DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis()) }
pub fn iso(ms: i64) -> String { Utc.timestamp_millis_opt(ms).single().map(|d| d.to_rfc3339_opts(SecondsFormat::Millis, true)).unwrap_or_default() }
pub fn mese(n: u32, lungo: bool) -> &'static str {
    let l = match lingua::adesso() {
        "en" => ["January", "February", "March", "April", "May", "June", "July", "August", "September", "October", "November", "December"],
        "de" => ["Januar", "Februar", "März", "April", "Mai", "Juni", "Juli", "August", "September", "Oktober", "November", "Dezember"],
        _ => ["gennaio", "febbraio", "marzo", "aprile", "maggio", "giugno", "luglio", "agosto", "settembre", "ottobre", "novembre", "dicembre"],
    }[(n as usize + 11) % 12];
    if lungo { l } else { &l[..l.char_indices().nth(3).map_or(l.len(), |x| x.0)] }
}
/// Monday is 0.
pub fn giorno(n: u32, lungo: bool) -> &'static str {
    let l = match lingua::adesso() {
        "en" => ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
        "de" => ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
        _ => ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
    }[n as usize % 7];
    if lungo { l } else { &l[..if lingua::adesso() == "de" { 2 } else { 3 }] }
}
/// As in the list: the time today, the day this year, the whole date before.
pub fn breve<T: TimeZone>(ms: i64, ora: DateTime<T>) -> String {
    let Some(d) = ora.timezone().timestamp_millis_opt(ms).single() else { return String::new() };
    let (g, oggi) = (d.date_naive(), ora.date_naive());
    if g == oggi { return format!("{:02}:{:02}", chrono::Timelike::hour(&d), chrono::Timelike::minute(&d)) }
    if g.succ_opt() == Some(oggi) { return tr!("ieri") }
    if g.year() == oggi.year() { return giorno_mese(g) }
    format!("{:02}/{:02}/{}", g.day(), g.month(), g.year())
}
pub fn giorno_mese(g: NaiveDate) -> String { match lingua::adesso() { "de" => format!("{}. {}", g.day(), mese(g.month(), false)), _ => format!("{} {}", g.day(), mese(g.month(), false)) } }
/// As in the open message.
pub fn intera(ms: i64) -> String {
    let Some(d) = Local.timestamp_millis_opt(ms).single() else { return String::new() };
    let g = d.date_naive();
    format!("{} {} {}, {}", giorno(g.weekday().num_days_from_monday(), false), giorno_mese(g), g.year(), d.format("%H:%M"))
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn nell_elenco() {
        let ora = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap();
        let d = |s| breve(istante(s).unwrap(), ora);
        assert_eq!((d("2026-03-01T08:05:00Z"), d("2026-02-03T08:05:00.000Z"), d("2025-12-31T23:59:00+00:00")), ("08:05".into(), "3 feb".into(), "31/12/2025".into()));
        assert!(istante("ieri").is_none());
        assert_eq!(iso(istante("2026-03-01T08:05:00Z").unwrap()), "2026-03-01T08:05:00.000Z");
    }
}
