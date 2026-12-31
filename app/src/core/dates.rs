//! Dates: the server writes them in UTC, people read them in their own time.
use crate::language;
use chrono::{DateTime, Datelike, Local, NaiveDate, SecondsFormat, TimeZone, Timelike, Utc};

/// Milliseconds from an ISO time.
pub fn instant(s: &str) -> Option<i64> {
    DateTime::parse_from_rfc3339(s).ok().map(|d| d.timestamp_millis())
}
pub fn iso(ms: i64) -> String {
    Utc.timestamp_millis_opt(ms).single().map(|d| d.to_rfc3339_opts(SecondsFormat::Millis, true)).unwrap_or_default()
}
pub fn month(n: u32, long: bool) -> &'static str {
    let l = match language::current() {
        "en" => [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ],
        "de" => [
            "Januar",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ],
        _ => [
            "gennaio",
            "febbraio",
            "marzo",
            "aprile",
            "maggio",
            "giugno",
            "luglio",
            "agosto",
            "settembre",
            "ottobre",
            "novembre",
            "dicembre",
        ],
    }[(n as usize + 11) % 12];
    if long { l } else { &l[..l.char_indices().nth(3).map_or(l.len(), |x| x.0)] }
}
/// Monday is 0.
pub fn day(n: u32, long: bool) -> &'static str {
    let l = match language::current() {
        "en" => ["Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday", "Sunday"],
        "de" => ["Montag", "Dienstag", "Mittwoch", "Donnerstag", "Freitag", "Samstag", "Sonntag"],
        _ => ["lunedì", "martedì", "mercoledì", "giovedì", "venerdì", "sabato", "domenica"],
    }[n as usize % 7];
    if long { l } else { &l[..if language::current() == "de" { 2 } else { 3 }] }
}
/// As in the list: the time today, the day this year, the whole date before.
pub fn short<T: TimeZone>(ms: i64, now: DateTime<T>) -> String {
    let Some(d) = now.timezone().timestamp_millis_opt(ms).single() else { return String::new() };
    let (g, today) = (d.date_naive(), now.date_naive());
    if g == today {
        return format!("{:02}:{:02}", d.hour(), d.minute());
    }
    if g.succ_opt() == Some(today) {
        return tr!("ieri");
    }
    if g.year() == today.year() {
        return day_of_month(g);
    }
    format!("{:02}/{:02}/{}", g.day(), g.month(), g.year())
}
pub fn day_of_month(g: NaiveDate) -> String {
    match language::current() {
        "de" => format!("{}. {}", g.day(), month(g.month(), false)),
        _ => format!("{} {}", g.day(), month(g.month(), false)),
    }
}
/// As in the open message.
pub fn full(ms: i64) -> String {
    let Some(d) = Local.timestamp_millis_opt(ms).single() else { return String::new() };
    let g = d.date_naive();
    format!(
        "{} {} {}, {}",
        day(g.weekday().num_days_from_monday(), false),
        day_of_month(g),
        g.year(),
        d.format("%H:%M")
    )
}

/// When it comes back or leaves: today and tomorrow by name, the coming days by weekday.
pub fn when_due(ms: i64) -> String {
    back_from(ms, Local::now())
}
fn back_from<T: TimeZone>(ms: i64, now: DateTime<T>) -> String {
    let Some(d) = now.timezone().timestamp_millis_opt(ms).single() else { return String::new() };
    let (g, today) = (d.date_naive(), now.date_naive());
    let h = format!("{:02}:{:02}", d.hour(), d.minute());
    match (g - today).num_days() {
        0 => tr!("oggi {0}", h),
        1 => tr!("domani {0}", h),
        2..=5 => format!("{} {h}", day(g.weekday().num_days_from_monday(), false)),
        _ if g.year() == today.year() => format!("{}, {h}", day_of_month(g)),
        _ => format!("{} {}, {h}", day_of_month(g), g.year()),
    }
}
/// The usual moments for putting something off or sending it later.
pub fn postponements<T: TimeZone>(now: DateTime<T>) -> Vec<(String, i64)> {
    let at = |days: u32| {
        now.timezone()
            .from_local_datetime(&(now.date_naive() + chrono::Days::new(days as u64)).and_hms_opt(8, 0, 0).unwrap())
            .earliest()
            .map(|d| d.timestamp_millis())
    };
    let g = now.weekday().number_from_monday();
    let mut o = vec![];
    // Three hours from now, on the hour.
    let h = now.hour() + 3 + (now.minute() > 0) as u32;
    if h < 21
        && let Some(t) =
            now.date_naive().and_hms_opt(h, 0, 0).and_then(|t| now.timezone().from_local_datetime(&t).earliest())
    {
        o.push((tr!("Più tardi oggi"), Some(t.timestamp_millis())))
    }
    o.push((tr!("Domani mattina"), at(1)));
    if g < 5 {
        o.push((tr!("Questo fine settimana"), at(6 - g)))
    }
    if g != 7 {
        o.push((tr!("Lunedì prossimo"), at(8 - g)))
    }
    o.into_iter().filter_map(|(n, t)| Some((n, t?))).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_list() {
        let now = Utc.with_ymd_and_hms(2026, 3, 1, 12, 0, 0).unwrap();
        let d = |s| short(instant(s).unwrap(), now);
        assert_eq!(
            (d("2026-03-01T08:05:00Z"), d("2026-02-03T08:05:00.000Z"), d("2025-12-31T23:59:00+00:00")),
            ("08:05".into(), "3 feb".into(), "31/12/2025".into())
        );
        assert!(instant("ieri").is_none());
        assert_eq!(iso(instant("2026-03-01T08:05:00Z").unwrap()), "2026-03-01T08:05:00.000Z");
    }
    #[test]
    fn later() {
        // A Thursday, at ten past ten.
        let now = Utc.with_ymd_and_hms(2026, 3, 5, 10, 10, 0).unwrap();
        let l: Vec<String> = postponements(now).into_iter().map(|(n, t)| format!("{n}: {}", iso(t))).collect();
        assert_eq!(
            l,
            [
                "Più tardi oggi: 2026-03-05T14:00:00.000Z",
                "Domani mattina: 2026-03-06T08:00:00.000Z",
                "Questo fine settimana: 2026-03-07T08:00:00.000Z",
                "Lunedì prossimo: 2026-03-09T08:00:00.000Z"
            ]
        );
        // On a Sunday evening tomorrow is already Monday.
        assert_eq!(postponements(Utc.with_ymd_and_hms(2026, 3, 8, 22, 0, 0).unwrap()).len(), 1);
        let t = |g, h| back_from(Utc.with_ymd_and_hms(2026, 3, g, h, 30, 0).unwrap().timestamp_millis(), now);
        assert_eq!(
            (t(5, 18), t(6, 8), t(8, 8), t(20, 8)),
            ("oggi 18:30".into(), "domani 08:30".into(), "dom 08:30".into(), "20 mar, 08:30".into())
        );
    }
}
