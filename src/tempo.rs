//! Dates: the server writes them in UTC, people read them in their own time.
use chrono::{DateTime, Datelike, Local, NaiveDate, SecondsFormat, TimeZone, Timelike, Utc};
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
    if g == oggi { return format!("{:02}:{:02}", d.hour(), d.minute()) }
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

/// When it comes back or leaves: today and tomorrow by name, the coming days by weekday.
pub fn torna(ms: i64) -> String { torna_da(ms, Local::now()) }
fn torna_da<T: TimeZone>(ms: i64, ora: DateTime<T>) -> String {
    let Some(d) = ora.timezone().timestamp_millis_opt(ms).single() else { return String::new() };
    let (g, oggi) = (d.date_naive(), ora.date_naive());
    let h = format!("{:02}:{:02}", d.hour(), d.minute());
    match (g - oggi).num_days() {
        0 => tr!("oggi {0}", h), 1 => tr!("domani {0}", h), 2..=5 => format!("{} {h}", giorno(g.weekday().num_days_from_monday(), false)),
        _ if g.year() == oggi.year() => format!("{}, {h}", giorno_mese(g)), _ => format!("{} {}, {h}", giorno_mese(g), g.year()),
    }
}
/// The usual moments for putting something off or sending it later.
pub fn rinvii<T: TimeZone>(ora: DateTime<T>) -> Vec<(String, i64)> {
    let alle = |giorni: u32| ora.timezone().from_local_datetime(&(ora.date_naive() + chrono::Days::new(giorni as u64)).and_hms_opt(8, 0, 0).unwrap()).earliest().map(|d| d.timestamp_millis());
    let g = ora.weekday().number_from_monday();
    let mut o = vec![];
    // Three hours from now, on the hour.
    let h = ora.hour() + 3 + (ora.minute() > 0) as u32;
    if h < 21 && let Some(t) = ora.date_naive().and_hms_opt(h, 0, 0).and_then(|t| ora.timezone().from_local_datetime(&t).earliest()) { o.push((tr!("Più tardi oggi"), Some(t.timestamp_millis()))) }
    o.push((tr!("Domani mattina"), alle(1)));
    if g < 5 { o.push((tr!("Questo fine settimana"), alle(6 - g))) }
    if g != 7 { o.push((tr!("Lunedì prossimo"), alle(8 - g))) }
    o.into_iter().filter_map(|(n, t)| Some((n, t?))).collect()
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
    #[test]
    fn piu_tardi() {
        // A Thursday, at ten past ten.
        let ora = Utc.with_ymd_and_hms(2026, 3, 5, 10, 10, 0).unwrap();
        let l: Vec<String> = rinvii(ora).into_iter().map(|(n, t)| format!("{n}: {}", iso(t))).collect();
        assert_eq!(l, ["Più tardi oggi: 2026-03-05T14:00:00.000Z", "Domani mattina: 2026-03-06T08:00:00.000Z", "Questo fine settimana: 2026-03-07T08:00:00.000Z", "Lunedì prossimo: 2026-03-09T08:00:00.000Z"]);
        // On a Sunday evening tomorrow is already Monday.
        assert_eq!(rinvii(Utc.with_ymd_and_hms(2026, 3, 8, 22, 0, 0).unwrap()).len(), 1);
        let t = |g, h| torna_da(Utc.with_ymd_and_hms(2026, 3, g, h, 30, 0).unwrap().timestamp_millis(), ora);
        assert_eq!((t(5, 18), t(6, 8), t(8, 8), t(20, 8)), ("oggi 18:30".into(), "domani 08:30".into(), "dom 08:30".into(), "20 mar, 08:30".into()));
    }
}
