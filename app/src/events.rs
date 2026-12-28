//! The sums of the calendar, the same as web/src/calendario.ts: days, overlaps, and the form of an event. No windows here.
use crate::{sheet::s, dates};
use chrono::{DateTime, Datelike, Days, Duration, Local, Months, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct EventData { pub v: Value, pub whole: bool, /** Local time; a whole-day one starts at midnight. */ pub origin: NaiveDateTime, pub a: NaiveDateTime, pub first: NaiveDate, pub latest: NaiveDate }
pub fn data(t: &str) -> Option<NaiveDate> { NaiveDate::parse_from_str(t.get(..10)?, "%Y-%m-%d").ok() }
impl EventData {
    pub fn of<T: TimeZone>(v: Value, z: &T) -> Option<Self> {
        let whole = v["allDay"] == true;
        if whole { let p = data(s(&v, "start"))?; let u = data(s(&v, "end")).and_then(|d| d.pred_opt()).unwrap_or(p).max(p); return Some(EventData { whole, origin: p.into(), a: u.succ_opt()?.into(), first: p, latest: u, v }) }
        let t = |k: &str| dates::instant(s(&v, k)).and_then(|t| z.timestamp_millis_opt(t).single()).map(|d| d.naive_local());
        let (origin, a) = (t("start")?, t("end")?);
        // Ending at midnight doesn't take up the day after.
        Some(EventData { whole, origin, a, first: origin.date(), latest: origin.max(a - Duration::milliseconds(1)).date(), v })
    }
    pub fn heading(&self) -> String { let t = s(&self.v, "title"); if t.trim().is_empty() { tr!("(senza titolo)") } else { t.into() } }
    pub fn repeats_on(&self) -> bool { self.v["recurring"] == true }
    pub fn time(&self) -> bool { self.v["recurrenceId"].is_string() }
    pub fn change(&self) -> bool { self.v["editable"] == true }
    pub fn guests(&self) -> Vec<Value> { self.v["guests"].as_array().cloned().unwrap_or_default() }
    /// The same event some days and minutes later. By the clock on the wall: the time stays also across clock changes.
    pub fn moved<T: TimeZone>(&self, days: i64, minutes: i64, z: &T) -> Option<Self> {
        let mut v = self.v.clone();
        if self.whole { for k in ["start", "end"] { v[k] = (data(s(&v, k))? + Duration::days(days)).to_string().into() } return Self::of(v, z) }
        let t = self.origin + Duration::days(days) + Duration::minutes(minutes);
        let from = z.from_local_datetime(&t).earliest().or_else(|| z.from_local_datetime(&(t + Duration::hours(1))).earliest())?.timestamp_millis();
        let long = dates::instant(s(&v, "end"))? - dates::instant(s(&v, "start"))?;
        v["start"] = dates::iso(from).into(); v["end"] = dates::iso(from + long).into();
        Self::of(v, z)
    }
    /// The same event, longer or shorter: at least a quarter of an hour.
    pub fn lengthened<T: TimeZone>(&self, minutes: i64, z: &T) -> Option<Self> {
        if self.whole { return None }
        let mut v = self.v.clone();
        let from = dates::instant(s(&v, "start"))?;
        v["end"] = dates::iso((dates::instant(s(&v, "end"))? + minutes * 60_000).max(from + 900_000)).into();
        Self::of(v, z)
    }
    /// What to send for an event moved with the mouse: all the rest stays as it is.
    pub fn as_moved(&self) -> Value { json!({"title": s(&self.v, "title"), "start": self.v["start"], "end": self.v["end"], "allDay": self.whole, "tz": zone(), "location": s(&self.v, "location"), "description": s(&self.v, "description")}) }
    pub fn target_spot(&self) -> Value { json!({"calendarId": self.v["calendarId"], "href": self.v["href"], "etag": self.v["etag"], "recurrenceId": self.v["recurrenceId"], "occurrence": self.v["start"]}) }
    /// "giovedì 2 luglio 2026 · 11:00 – 11:30"
    pub fn in_full(&self) -> String {
        if self.first != self.latest { return self.moment() }
        let time = if !self.whole && self.origin == self.a { self.origin.format("%H:%M").to_string() } else { self.moment() };
        format!("{} {} {} {} · {time}", dates::day(self.first.weekday().num_days_from_monday(), true), self.first.day(), dates::month(self.first.month(), true), self.first.year())
    }
    pub fn moment(&self) -> String {
        let h = |t: NaiveDateTime| t.format("%H:%M").to_string();
        let g = dates::day_of_month;
        if self.whole { if self.first == self.latest { tr!("Tutto il giorno") } else { format!("{} – {}", g(self.first), g(self.latest)) } }
        else if self.first == self.latest { format!("{} – {}", h(self.origin), h(self.a)) } else { format!("{} {} – {} {}", g(self.first), h(self.origin), g(self.latest), h(self.a)) }
    }
}

pub fn monday(g: NaiveDate) -> NaiveDate { g - Days::new(g.weekday().num_days_from_monday() as u64) }
pub fn file_row(origin: NaiveDate, n: u64) -> Vec<NaiveDate> { (0..n).map(|i| origin + Days::new(i)).collect() }
/// The whole weeks that cover the month.
pub fn month(g: NaiveDate) -> Vec<NaiveDate> {
    let first = g.with_day(1).unwrap(); let origin = monday(first);
    let n = (first + Months::new(1) - origin).num_days() as u64;
    file_row(origin, n.div_ceil(7) * 7)
}
/// One day's: first those of the whole day, then by time.
pub fn del_day(l: &[EventData], g: NaiveDate) -> Vec<(usize, &EventData)> {
    let mut o: Vec<_> = l.iter().enumerate().filter(|(_, e)| (e.first..=e.latest).contains(&g)).collect();
    o.sort_by(|(_, a), (_, b)| (!a.whole, a.origin, a.heading()).cmp(&(!b.whole, b.origin, b.heading())));
    o
}
#[derive(Debug, PartialEq, Clone)]
pub struct Spot { pub which: usize, pub origin: i32, pub a: i32, pub column: i32, pub columns: i32 }
/// Those with a time, side by side when they overlap.
pub fn spots(l: &[EventData], g: NaiveDate) -> Vec<Spot> {
    let minutes = |t: NaiveDateTime| if t.date() == g { (t.hour() * 60 + t.minute()) as i32 } else if t.date() < g { 0 } else { 1440 };
    let mut o: Vec<Spot> = del_day(l, g).into_iter().filter(|(_, e)| !e.whole).map(|(which, e)| { let origin = minutes(e.origin); Spot { which, origin, a: minutes(e.a).max(origin + 20).min(1440), column: 0, columns: 1 } }).collect();
    o.sort_by_key(|p| (p.origin, -p.a));
    let (mut start, mut end) = (0, 0);
    let close = |g: &mut [Spot]| { let n = g.iter().map(|p| p.column + 1).max().unwrap_or(1); for p in g { p.columns = n } };
    for i in 0..o.len() {
        if o[i].origin >= end { close(&mut o[start..i]); start = i }
        let origin = o[i].origin;
        let taken: Vec<i32> = o[start..i].iter().filter(|p| p.a > origin).map(|p| p.column).collect();
        o[i].column = (0..).find(|c| !taken.contains(c)).unwrap();
        end = if i == start { o[i].a } else { end.max(o[i].a) };
    }
    close(&mut o[start..]);
    o
}

/// The form of an event, as it's written: here the last day is included.
#[derive(Clone, Debug, PartialEq)]
pub struct FormBody { pub calendar: String, pub heading: String, pub whole: bool, pub from_the: NaiveDate, pub time_from: NaiveTime, pub to: NaiveDate, pub time_to: NaiveTime, pub location: String, pub notes: String, /** "", daily, weekly, monthly, yearly or custom. */ pub repeat: String, pub until_day: Option<NaiveDate>,
    /** Minutes before the start; negative: after midnight of a whole day. */ pub reminders: Vec<i64>, /** Addresses as in a message, separated by commas. */ pub guests: String, /** The mailbox the invitations leave from; "": the first. */ pub sender: String }
/// As many as the server keeps (calendar.rs).
pub const MOST_REMINDERS: usize = 5;
/// Those that can be chosen. For whole days they're at nine in the morning.
pub fn offered(whole: bool) -> &'static [i64] { if whole { &[-540, 900, 2340, 9540] } else { &[0, 5, 10, 15, 30, 60, 120, 1440, 2880, 10_080] } }
pub fn reminder_name(n: i64, whole: bool) -> String {
    if whole {
        let midnight = n.div_euclid(1440) + (n.rem_euclid(1440) > 0) as i64; let m = midnight * 1440 - n;
        let at = format!("{:02}:{:02}", m / 60, m % 60);
        return match midnight { ..=0 => tr!("Il giorno stesso alle {0}", at), 1 => tr!("Il giorno prima alle {0}", at), d => tr!("{0} giorni prima alle {1}", d, at) };
    }
    match n {
        0 => tr!("All'inizio"), ..0 => tr!("{0} minuti dopo l'inizio", -n), 1 => tr!("Un minuto prima"), 60 => tr!("Un'ora prima"), 1440 => tr!("Un giorno prima"),
        _ if n % 1440 == 0 => tr!("{0} giorni prima", n / 1440), _ if n % 60 == 0 => tr!("{0} ore prima", n / 60), _ => tr!("{0} minuti prima", n),
    }
}
/// Where a map shows this place. None: it isn't a place but a link.
pub fn map_of(location: &str) -> Option<String> {
    let l = location.lines().map(str::trim).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(", ");
    let low = l.to_lowercase();
    (!l.is_empty() && !low.contains("http://") && !low.contains("https://")).then(|| format!("https://www.google.com/maps/search/?api=1&query={}", crate::api::q(&l.chars().take(300).collect::<String>())))
}
fn now(h: u32) -> NaiveTime { NaiveTime::from_hms_opt(h.min(23), 0, 0).unwrap() }
impl FormBody {
    /// Today the next whole hour is offered; on other days, nine.
    pub fn newer(calendar: &str, g: NaiveDate, right_now: NaiveDateTime, at: Option<u32>) -> Self {
        let h = now(at.unwrap_or(if g == right_now.date() { right_now.hour() + 1 } else { 9 }));
        let f = g.and_time(h) + Duration::hours(1);
        FormBody { calendar: calendar.into(), heading: String::new(), whole: false, from_the: g, time_from: h, to: f.date(), time_to: f.time(), location: String::new(), notes: String::new(), repeat: String::new(), until_day: None, reminders: vec![30], guests: String::new(), sender: String::new() }
    }
    pub fn of(e: &EventData) -> Self {
        let t = |k: &str| s(&e.v, k).to_string();
        let (time_from, time_to) = if e.whole { (now(9), now(10)) } else { let m = |t: NaiveDateTime| t.time().with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap(); (m(e.origin), m(e.a)) };
        FormBody { calendar: t("calendarId"), heading: t("title"), whole: e.whole, from_the: e.first, time_from, to: if e.whole { e.latest } else { e.a.date() }, time_to, location: t("location"), notes: t("description"), repeat: t("repeat"), until_day: data(s(&e.v, "repeatUntil")),
            reminders: e.v["reminders"].as_array().into_iter().flatten().filter_map(Value::as_i64).collect(), guests: e.guests().iter().map(|g| crate::recipients::whole(&crate::conversations::Person { name: s(g, "name").into(), address: s(g, "address").into(), photo: None })).collect::<Vec<_>>().join(", "), sender: String::new() }
    }
    /// The form with what a message says; without a day, today and the next hour. `reminders`: the usual ones.
    pub fn proposed<T: TimeZone>(p: &Value, calendar: &str, right_now: NaiveDateTime, reminders: Vec<i64>, z: &T) -> Self {
        let mut m = FormBody { heading: s(p, "title").into(), location: s(p, "location").into(), notes: s(p, "description").into(), reminders, ..Self::newer(calendar, right_now.date(), right_now, None) };
        let Some(e) = EventData::of(p.clone(), z) else { return m };
        m.whole = e.whole; m.from_the = e.first; m.to = if e.whole { e.latest } else { e.a.date() };
        if e.whole { if !m.reminders.is_empty() { m.reminders = vec![900] } } else { m.time_from = e.origin.time(); m.time_to = e.a.time() }
        m
    }
    /// Moving the start moves the end too, so it lasts the same.
    pub fn with_start(&self, d: NaiveDate, h: NaiveTime) -> Self {
        if self.whole { return FormBody { from_the: d, time_from: h, to: self.to + (d - self.from_the), ..self.clone() } }
        let f = d.and_time(h) + (self.to.and_time(self.time_to) - self.from_the.and_time(self.time_from)).max(Duration::zero());
        FormBody { from_the: d, time_from: h, to: f.date(), time_to: f.time(), ..self.clone() }
    }
    /// What's wrong, if anything. `prima`: as it was, if it's already there.
    pub fn error(&self, before: Option<&FormBody>) -> Option<String> {
        if self.heading.trim().is_empty() { return Some(tr!("Dai un titolo all’evento.")) }
        if if self.whole { self.to < self.from_the } else { self.to.and_time(self.time_to) < self.from_the.and_time(self.time_from) } { return Some(tr!("La fine viene prima dell’inizio.")) }
        if before.is_none_or(|p| p.repeat.is_empty()) && !self.repeat.is_empty() && self.until_day.is_some_and(|f| f < self.from_the) { return Some(tr!("La ripetizione finisce prima di cominciare.")) }
        None
    }
    pub fn json<T: TimeZone>(&self, before: Option<&FormBody>, z: &T, zone: &str) -> Value {
        // In the hour skipped by summer time, the first moment after it.
        let ist = |d: NaiveDate, h: NaiveTime| { let t = d.and_time(h); let x: Option<DateTime<T>> = z.from_local_datetime(&t).earliest().or_else(|| z.from_local_datetime(&(t + Duration::hours(1))).earliest()); x.map(|x| dates::iso(x.timestamp_millis())).unwrap_or_default() };
        let rule = (!self.repeat.is_empty() && self.repeat != "custom").then(|| self.repeat.clone());
        let mut v = json!({"title": self.heading.trim(), "allDay": self.whole, "tz": zone, "location": self.location.trim(), "description": self.notes.trim(),
            "start": if self.whole { self.from_the.to_string() } else { ist(self.from_the, self.time_from) }, "end": if self.whole { (self.to + Days::new(1)).to_string() } else { ist(self.to, self.time_to) },
            "repeatUntil": self.until_day.filter(|_| rule.is_some()).map(|d| d.to_string()), "repeat": rule});
        if before.is_some_and(|p| self.repeat != "custom" && (self.repeat != p.repeat || !self.repeat.is_empty() && self.until_day != p.until_day)) { v["changeRepeat"] = true.into() }
        // What wasn't touched isn't sent: other programs' notices and guests stay as they are.
        if before.is_none_or(|p| p.reminders != self.reminders) { v["reminders"] = json!(self.reminders) }
        let g = self.guests.trim().trim_end_matches(',').trim();
        if before.map_or(!g.is_empty(), |p| p.guests.trim() != g) { v["guests"] = if g.is_empty() { json!([]) } else { json!([g]) }; v["from"] = self.sender.as_str().into() }
        v
    }
}
/// Typed by hand: "27/12/2026", "27.12.26", "27/12" this year, or 2026-12-27.
pub fn read_day(t: &str, anno: i32) -> Option<NaiveDate> {
    let l: Vec<i32> = t.trim().trim_end_matches('.').split(['/', '.', '-', ' ']).filter(|x| !x.is_empty()).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let (g, m, a) = match l[..] { [a, m, g] if a > 31 => (g, m, a), [g, m, a] => (g, m, if a < 100 { 2000 + a } else { a }), [g, m] => (g, m, anno), _ => return None };
    NaiveDate::from_ymd_opt(a, m.try_into().ok()?, g.try_into().ok()?)
}
/// "9", "9:30", "9.30", "0930".
pub fn read_time(t: &str) -> Option<NaiveTime> {
    let t = t.trim();
    let (h, m) = match t.split_once([':', '.']) { Some(x) => x, None if t.len() == 4 && t.is_ascii() => t.split_at(2), None => (t, "0") };
    NaiveTime::from_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)
}
pub fn written(g: NaiveDate) -> String { g.format("%d/%m/%Y").to_string() }
/// The computer's time zone by name: repetitions need it.
pub fn zone() -> String { iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()) }
pub fn today() -> NaiveDate { Local::now().date_naive() }

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::{FixedOffset, Utc};
    fn g(m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, d).unwrap() }
    fn e(t: &str, origin: &str, a: &str) -> EventData { EventData::of(json!({"title": t, "start": origin, "end": a, "allDay": origin.len() == 10, "calendarId": "c", "href": "h", "etag": null, "recurrenceId": null}), &Utc).unwrap() }
    #[test]
    fn months_and_weeks() {
        // March 2026 starts on a Sunday.
        let m = month(g(3, 12)); assert_eq!((m.len(), m[0], m[41]), (42, g(2, 23), g(4, 5)));
        // February 2027 fits four weeks exactly.
        assert_eq!(month(NaiveDate::from_ymd_opt(2027, 2, 3).unwrap()).len(), 28);
        assert_eq!(monday(g(3, 1)), g(2, 23));
    }
    #[test]
    fn busy_days() {
        let x = e("notte", "2026-03-04T22:00:00Z", "2026-03-05T00:00:00Z"); assert_eq!((x.first, x.latest), (g(3, 4), g(3, 4)));
        let x = e("ferie", "2026-03-04", "2026-03-07"); assert_eq!((x.first, x.latest), (g(3, 4), g(3, 6)));
        // Where one is changes the day.
        let v = json!({"start": "2026-03-04T23:30:00Z", "end": "2026-03-04T23:45:00Z", "allDay": false});
        assert_eq!(EventData::of(v, &FixedOffset::east_opt(3600).unwrap()).unwrap().first, g(3, 5));
        assert!(EventData::of(json!({"start": "boh"}), &Utc).is_none());
    }
    #[test]
    fn side_by_side() {
        let l = [e("a", "2026-03-04T09:00:00Z", "2026-03-04T11:00:00Z"), e("b", "2026-03-04T10:00:00Z", "2026-03-04T10:05:00Z"), e("c", "2026-03-04T10:30:00Z", "2026-03-04T12:00:00Z"), e("d", "2026-03-04T12:00:00Z", "2026-03-04T13:00:00Z"), e("tutto", "2026-03-04", "2026-03-05")];
        assert_eq!(spots(&l, g(3, 4)).iter().map(|p| (p.which, p.origin, p.a, p.column, p.columns)).collect::<Vec<_>>(), [(0, 540, 660, 0, 2), (1, 600, 620, 1, 2), (2, 630, 720, 1, 2), (3, 720, 780, 0, 1)]);
        assert_eq!(del_day(&l, g(3, 4))[0].0, 4);
        assert!(spots(&l, g(3, 5)).is_empty());
    }
    #[test]
    fn form() {
        let right_now = g(3, 4).and_hms_opt(10, 20, 0).unwrap();
        let m = FormBody::newer("c", g(3, 4), right_now, None); assert_eq!((m.time_from, m.time_to), (now(11), now(12)));
        assert_eq!(FormBody::newer("c", g(3, 5), right_now, None).time_from, now(9));
        // At eleven at night it ends the day after.
        let late = FormBody::newer("c", g(3, 5), right_now, Some(23)); assert_eq!((late.to, late.time_to), (g(3, 6), now(0)));
        let x = m.with_start(g(3, 8), now(23)); assert_eq!((x.to, x.time_to), (g(3, 9), now(0)));
        assert!(m.error(None).is_some());
        let m = FormBody { heading: " Cena ".into(), ..m }; assert!(m.error(None).is_none());
        assert!(FormBody { to: g(3, 3), ..m.clone() }.error(None).is_some());
        assert!(FormBody { repeat: "daily".into(), until_day: Some(g(3, 1)), ..m.clone() }.error(None).is_some());
        let j = m.json(None, &Utc, "UTC"); assert_eq!((s(&j, "title"), s(&j, "start"), &j["repeat"], j.get("changeRepeat")), ("Cena", "2026-03-04T11:00:00.000Z", &Value::Null, None));
        let r = FormBody { repeat: "weekly".into(), until_day: Some(g(5, 1)), whole: true, ..m.clone() }.json(Some(&m), &Utc, "UTC");
        assert_eq!((s(&r, "end"), s(&r, "repeat"), s(&r, "repeatUntil"), &r["changeRepeat"]), ("2026-03-05", "weekly", "2026-05-01", &json!(true)));
    }
    #[test]
    fn forward_and_back() {
        for x in [e("Cena", "2026-03-04T18:00:00Z", "2026-03-04T20:00:00Z"), e("Ferie", "2026-03-04", "2026-03-07")] { let m = FormBody::of(&x); let j = m.json(Some(&m), &Utc, "UTC"); let y = EventData::of(j, &Utc).unwrap(); assert_eq!((x.origin, x.a, x.first, x.latest), (y.origin, y.a, y.first, y.latest)) }
    }
    #[test]
    fn moved_and_longer() {
        let x = e("Cena", "2026-03-04T18:00:00Z", "2026-03-04T20:00:00Z");
        let y = x.moved(2, -30, &Utc).unwrap(); assert_eq!((s(&y.v, "start"), s(&y.v, "end")), ("2026-03-06T17:30:00.000Z", "2026-03-06T19:30:00.000Z"));
        assert_eq!(s(&x.lengthened(45, &Utc).unwrap().v, "end"), "2026-03-04T20:45:00.000Z");
        assert_eq!(s(&x.lengthened(-600, &Utc).unwrap().v, "end"), "2026-03-04T18:15:00.000Z");
        let y = e("Ferie", "2026-03-04", "2026-03-07"); let z = y.moved(-4, 0, &Utc).unwrap(); assert_eq!((z.first, z.latest), (g(2, 28), g(3, 2)));
        assert!(y.lengthened(15, &Utc).is_none());
    }
    #[test]
    fn reminders_and_guests() {
        assert_eq!([0, 5, 60, 120, 1440, 2880, 1, -5].map(|n| reminder_name(n, false)), ["All'inizio", "5 minuti prima", "Un'ora prima", "2 ore prima", "Un giorno prima", "2 giorni prima", "Un minuto prima", "5 minuti dopo l'inizio"]);
        assert_eq!([-540, 900, 2340].map(|n| reminder_name(n, true)), ["Il giorno stesso alle 09:00", "Il giorno prima alle 09:00", "2 giorni prima alle 09:00"]);
        assert!(map_of("Via Roma 1\nMilano").unwrap().ends_with("query=Via%20Roma%201%2C%20Milano") && map_of("https://meet.example.com/x").is_none() && map_of(" ").is_none());
        let m = FormBody { heading: "Cena".into(), ..FormBody::newer("c", g(3, 4), g(3, 4).and_hms_opt(10, 20, 0).unwrap(), None) };
        let j = m.json(None, &Utc, "UTC"); assert_eq!((&j["reminders"], j.get("guests")), (&json!([30]), None));
        assert!(m.json(Some(&m), &Utc, "UTC").get("reminders").is_none());
        let j = FormBody { guests: "bea@example.com, ".into(), sender: "a1".into(), ..m.clone() }.json(Some(&m), &Utc, "UTC"); assert_eq!((&j["guests"], &j["from"]), (&json!(["bea@example.com"]), &json!("a1")));
        let mut x = e("a", "2026-03-04T18:00:00Z", "2026-03-04T19:00:00Z"); x.v["guests"] = json!([{"name": "Bea", "address": "bea@example.com", "state": "accepted"}]);
        let y = FormBody::of(&x); assert!(y.guests.contains("bea@example.com")); assert!(y.json(Some(&y), &Utc, "UTC").get("guests").is_none());
        assert_eq!(FormBody { guests: String::new(), ..y.clone() }.json(Some(&y), &Utc, "UTC")["guests"], json!([]));
    }
    #[test]
    fn from_a_message() {
        let right_now = g(3, 4).and_hms_opt(10, 20, 0).unwrap();
        let m = FormBody::proposed(&json!({"title": "Visita", "start": "2026-03-09T14:30:00Z", "end": "2026-03-09T15:30:00Z", "allDay": false, "location": "Roma", "description": ""}), "c", right_now, vec![10], &Utc);
        assert_eq!((m.heading.as_str(), m.from_the, m.time_from, m.time_to, m.reminders), ("Visita", g(3, 9), NaiveTime::from_hms_opt(14, 30, 0).unwrap(), NaiveTime::from_hms_opt(15, 30, 0).unwrap(), vec![10]));
        let m = FormBody::proposed(&json!({"title": "Fiera", "start": "2026-03-09", "end": "2026-03-11", "allDay": true}), "c", right_now, vec![10], &Utc); assert_eq!((m.whole, m.to, m.reminders), (true, g(3, 10), vec![900]));
        let m = FormBody::proposed(&json!({"title": "Boh", "start": null}), "c", right_now, vec![], &Utc); assert_eq!((m.from_the, m.time_from), (g(3, 4), now(11)));
    }
    #[test]
    fn by_hand() {
        for t in ["27/12/2026", "27.12.26", "27/12", "2026-12-27", " 27-12-2026 ", "27.12."] { assert_eq!(read_day(t, 2026), Some(g(12, 27)), "{t}") }
        for t in ["", "32/1", "domani", "1/2/3/4"] { assert_eq!(read_day(t, 2026), None, "{t}") }
        assert_eq!((read_time("9"), read_time("9:30"), read_time("0930"), read_time("25:00")), (Some(now(9)), NaiveTime::from_hms_opt(9, 30, 0), NaiveTime::from_hms_opt(9, 30, 0), None));
    }
}
