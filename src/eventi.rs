//! The sums of the calendar, the same as web/src/calendario.ts: days, overlaps, and the form of an event. No windows here.
use crate::{foglio::s, tempo};
use chrono::{DateTime, Datelike, Days, Duration, Local, Months, NaiveDate, NaiveDateTime, NaiveTime, TimeZone, Timelike};
use serde_json::{Value, json};

#[derive(Clone, Debug, PartialEq)]
pub struct Evento { pub v: Value, pub intero: bool, /** Local time; a whole-day one starts at midnight. */ pub da: NaiveDateTime, pub a: NaiveDateTime, pub primo: NaiveDate, pub ultimo: NaiveDate }
pub fn data(t: &str) -> Option<NaiveDate> { NaiveDate::parse_from_str(t.get(..10)?, "%Y-%m-%d").ok() }
impl Evento {
    pub fn di<T: TimeZone>(v: Value, z: &T) -> Option<Self> {
        let intero = v["allDay"] == true;
        if intero { let p = data(s(&v, "start"))?; let u = data(s(&v, "end")).and_then(|d| d.pred_opt()).unwrap_or(p).max(p); return Some(Evento { intero, da: p.into(), a: u.succ_opt()?.into(), primo: p, ultimo: u, v }) }
        let t = |k: &str| tempo::istante(s(&v, k)).and_then(|t| z.timestamp_millis_opt(t).single()).map(|d| d.naive_local());
        let (da, a) = (t("start")?, t("end")?);
        // Ending at midnight doesn't take up the day after.
        Some(Evento { intero, da, a, primo: da.date(), ultimo: da.max(a - Duration::milliseconds(1)).date(), v })
    }
    pub fn titolo(&self) -> String { let t = s(&self.v, "title"); if t.trim().is_empty() { tr!("(senza titolo)") } else { t.into() } }
    pub fn si_ripete(&self) -> bool { self.v["recurring"] == true }
    pub fn volta(&self) -> bool { self.v["recurrenceId"].is_string() }
    pub fn cambia(&self) -> bool { self.v["editable"] == true }
    pub fn bersaglio(&self) -> Value { json!({"calendarId": self.v["calendarId"], "href": self.v["href"], "etag": self.v["etag"], "recurrenceId": self.v["recurrenceId"], "occurrence": self.v["start"]}) }
    pub fn quando(&self) -> String {
        let h = |t: NaiveDateTime| t.format("%H:%M").to_string();
        let g = tempo::giorno_mese;
        if self.intero { if self.primo == self.ultimo { tr!("Tutto il giorno") } else { format!("{} – {}", g(self.primo), g(self.ultimo)) } }
        else if self.primo == self.ultimo { format!("{} – {}", h(self.da), h(self.a)) } else { format!("{} {} – {} {}", g(self.primo), h(self.da), g(self.ultimo), h(self.a)) }
    }
}

pub fn lunedi(g: NaiveDate) -> NaiveDate { g - Days::new(g.weekday().num_days_from_monday() as u64) }
pub fn fila(da: NaiveDate, n: u64) -> Vec<NaiveDate> { (0..n).map(|i| da + Days::new(i)).collect() }
/// The whole weeks that cover the month.
pub fn mese(g: NaiveDate) -> Vec<NaiveDate> {
    let primo = g.with_day(1).unwrap(); let da = lunedi(primo);
    let n = (primo + Months::new(1) - da).num_days() as u64;
    fila(da, n.div_ceil(7) * 7)
}
/// One day's: first those of the whole day, then by time.
pub fn del_giorno(l: &[Evento], g: NaiveDate) -> Vec<(usize, &Evento)> {
    let mut o: Vec<_> = l.iter().enumerate().filter(|(_, e)| (e.primo..=e.ultimo).contains(&g)).collect();
    o.sort_by(|(_, a), (_, b)| (!a.intero, a.da, a.titolo()).cmp(&(!b.intero, b.da, b.titolo())));
    o
}
#[derive(Debug, PartialEq, Clone)]
pub struct Posto { pub quale: usize, pub da: i32, pub a: i32, pub colonna: i32, pub colonne: i32 }
/// Those with a time, side by side when they overlap.
pub fn posti(l: &[Evento], g: NaiveDate) -> Vec<Posto> {
    let minuti = |t: NaiveDateTime| if t.date() == g { (t.hour() * 60 + t.minute()) as i32 } else if t.date() < g { 0 } else { 1440 };
    let mut o: Vec<Posto> = del_giorno(l, g).into_iter().filter(|(_, e)| !e.intero).map(|(quale, e)| { let da = minuti(e.da); Posto { quale, da, a: minuti(e.a).max(da + 20).min(1440), colonna: 0, colonne: 1 } }).collect();
    o.sort_by_key(|p| (p.da, -p.a));
    let (mut inizio, mut fine) = (0, 0);
    let chiudi = |g: &mut [Posto]| { let n = g.iter().map(|p| p.colonna + 1).max().unwrap_or(1); for p in g { p.colonne = n } };
    for i in 0..o.len() {
        if o[i].da >= fine { chiudi(&mut o[inizio..i]); inizio = i }
        let da = o[i].da;
        let prese: Vec<i32> = o[inizio..i].iter().filter(|p| p.a > da).map(|p| p.colonna).collect();
        o[i].colonna = (0..).find(|c| !prese.contains(c)).unwrap();
        fine = if i == inizio { o[i].a } else { fine.max(o[i].a) };
    }
    chiudi(&mut o[inizio..]);
    o
}

/// The form of an event, as it's written: here the last day is included.
#[derive(Clone, Debug, PartialEq)]
pub struct Modulo { pub calendario: String, pub titolo: String, pub intero: bool, pub dal: NaiveDate, pub alle_da: NaiveTime, pub al: NaiveDate, pub alle_a: NaiveTime, pub luogo: String, pub note: String, /** "", daily, weekly, monthly, yearly or custom. */ pub ripeti: String, pub fino_al: Option<NaiveDate> }
fn ora(h: u32) -> NaiveTime { NaiveTime::from_hms_opt(h.min(23), 0, 0).unwrap() }
impl Modulo {
    /// Today the next whole hour is offered; on other days, nine.
    pub fn nuovo(calendario: &str, g: NaiveDate, adesso: NaiveDateTime, alle: Option<u32>) -> Self {
        let h = ora(alle.unwrap_or(if g == adesso.date() { adesso.hour() + 1 } else { 9 }));
        let f = g.and_time(h) + Duration::hours(1);
        Modulo { calendario: calendario.into(), titolo: String::new(), intero: false, dal: g, alle_da: h, al: f.date(), alle_a: f.time(), luogo: String::new(), note: String::new(), ripeti: String::new(), fino_al: None }
    }
    pub fn di(e: &Evento) -> Self {
        let t = |k: &str| s(&e.v, k).to_string();
        let (alle_da, alle_a) = if e.intero { (ora(9), ora(10)) } else { let m = |t: NaiveDateTime| t.time().with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap(); (m(e.da), m(e.a)) };
        Modulo { calendario: t("calendarId"), titolo: t("title"), intero: e.intero, dal: e.primo, alle_da, al: if e.intero { e.ultimo } else { e.a.date() }, alle_a, luogo: t("location"), note: t("description"), ripeti: t("repeat"), fino_al: data(s(&e.v, "repeatUntil")) }
    }
    /// Moving the start moves the end too, so it lasts the same.
    pub fn con_inizio(&self, d: NaiveDate, h: NaiveTime) -> Self {
        if self.intero { return Modulo { dal: d, alle_da: h, al: self.al + (d - self.dal), ..self.clone() } }
        let f = d.and_time(h) + (self.al.and_time(self.alle_a) - self.dal.and_time(self.alle_da)).max(Duration::zero());
        Modulo { dal: d, alle_da: h, al: f.date(), alle_a: f.time(), ..self.clone() }
    }
    /// What's wrong, if anything. `prima`: as it was, if it's already there.
    pub fn errore(&self, prima: Option<&Modulo>) -> Option<String> {
        if self.titolo.trim().is_empty() { return Some(tr!("Dai un titolo all’evento.")) }
        if if self.intero { self.al < self.dal } else { self.al.and_time(self.alle_a) < self.dal.and_time(self.alle_da) } { return Some(tr!("La fine viene prima dell’inizio.")) }
        if prima.is_none_or(|p| p.ripeti.is_empty()) && !self.ripeti.is_empty() && self.fino_al.is_some_and(|f| f < self.dal) { return Some(tr!("La ripetizione finisce prima di cominciare.")) }
        None
    }
    pub fn json<T: TimeZone>(&self, prima: Option<&Modulo>, z: &T, fuso: &str) -> Value {
        // In the hour skipped by summer time, the first moment after it.
        let ist = |d: NaiveDate, h: NaiveTime| { let t = d.and_time(h); let x: Option<DateTime<T>> = z.from_local_datetime(&t).earliest().or_else(|| z.from_local_datetime(&(t + Duration::hours(1))).earliest()); x.map(|x| tempo::iso(x.timestamp_millis())).unwrap_or_default() };
        let regola = (!self.ripeti.is_empty() && self.ripeti != "custom").then(|| self.ripeti.clone());
        let mut v = json!({"title": self.titolo.trim(), "allDay": self.intero, "tz": fuso, "location": self.luogo.trim(), "description": self.note.trim(),
            "start": if self.intero { self.dal.to_string() } else { ist(self.dal, self.alle_da) }, "end": if self.intero { (self.al + Days::new(1)).to_string() } else { ist(self.al, self.alle_a) },
            "repeatUntil": self.fino_al.filter(|_| regola.is_some()).map(|d| d.to_string()), "repeat": regola});
        if prima.is_some_and(|p| self.ripeti != "custom" && (self.ripeti != p.ripeti || !self.ripeti.is_empty() && self.fino_al != p.fino_al)) { v["changeRepeat"] = true.into() }
        v
    }
}
/// Typed by hand: "27/12/2026", "27.12.26", "27/12" this year, or 2026-12-27.
pub fn leggi_giorno(t: &str, anno: i32) -> Option<NaiveDate> {
    let l: Vec<i32> = t.trim().trim_end_matches('.').split(['/', '.', '-', ' ']).filter(|x| !x.is_empty()).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let (g, m, a) = match l[..] { [a, m, g] if a > 31 => (g, m, a), [g, m, a] => (g, m, if a < 100 { 2000 + a } else { a }), [g, m] => (g, m, anno), _ => return None };
    NaiveDate::from_ymd_opt(a, m.try_into().ok()?, g.try_into().ok()?)
}
/// "9", "9:30", "9.30", "0930".
pub fn leggi_ora(t: &str) -> Option<NaiveTime> {
    let t = t.trim();
    let (h, m) = match t.split_once([':', '.']) { Some(x) => x, None if t.len() == 4 && t.is_ascii() => t.split_at(2), None => (t, "0") };
    NaiveTime::from_hms_opt(h.parse().ok()?, m.parse().ok()?, 0)
}
pub fn scritto(g: NaiveDate) -> String { g.format("%d/%m/%Y").to_string() }
/// The computer's time zone by name: repetitions need it.
pub fn fuso() -> String { iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into()) }
pub fn oggi() -> NaiveDate { Local::now().date_naive() }

#[cfg(test)]
mod prove {
    use super::*;
    use chrono::{FixedOffset, Utc};
    fn g(m: u32, d: u32) -> NaiveDate { NaiveDate::from_ymd_opt(2026, m, d).unwrap() }
    fn e(t: &str, da: &str, a: &str) -> Evento { Evento::di(json!({"title": t, "start": da, "end": a, "allDay": da.len() == 10, "calendarId": "c", "href": "h", "etag": null, "recurrenceId": null}), &Utc).unwrap() }
    #[test]
    fn mesi_e_settimane() {
        // March 2026 starts on a Sunday.
        let m = mese(g(3, 12)); assert_eq!((m.len(), m[0], m[41]), (42, g(2, 23), g(4, 5)));
        // February 2027 fits four weeks exactly.
        assert_eq!(mese(NaiveDate::from_ymd_opt(2027, 2, 3).unwrap()).len(), 28);
        assert_eq!(lunedi(g(3, 1)), g(2, 23));
    }
    #[test]
    fn giorni_occupati() {
        let x = e("notte", "2026-03-04T22:00:00Z", "2026-03-05T00:00:00Z"); assert_eq!((x.primo, x.ultimo), (g(3, 4), g(3, 4)));
        let x = e("ferie", "2026-03-04", "2026-03-07"); assert_eq!((x.primo, x.ultimo), (g(3, 4), g(3, 6)));
        // Where one is changes the day.
        let v = json!({"start": "2026-03-04T23:30:00Z", "end": "2026-03-04T23:45:00Z", "allDay": false});
        assert_eq!(Evento::di(v, &FixedOffset::east_opt(3600).unwrap()).unwrap().primo, g(3, 5));
        assert!(Evento::di(json!({"start": "boh"}), &Utc).is_none());
    }
    #[test]
    fn affiancati() {
        let l = [e("a", "2026-03-04T09:00:00Z", "2026-03-04T11:00:00Z"), e("b", "2026-03-04T10:00:00Z", "2026-03-04T10:05:00Z"), e("c", "2026-03-04T10:30:00Z", "2026-03-04T12:00:00Z"), e("d", "2026-03-04T12:00:00Z", "2026-03-04T13:00:00Z"), e("tutto", "2026-03-04", "2026-03-05")];
        assert_eq!(posti(&l, g(3, 4)).iter().map(|p| (p.quale, p.da, p.a, p.colonna, p.colonne)).collect::<Vec<_>>(), [(0, 540, 660, 0, 2), (1, 600, 620, 1, 2), (2, 630, 720, 1, 2), (3, 720, 780, 0, 1)]);
        assert_eq!(del_giorno(&l, g(3, 4))[0].0, 4);
        assert!(posti(&l, g(3, 5)).is_empty());
    }
    #[test]
    fn modulo() {
        let adesso = g(3, 4).and_hms_opt(10, 20, 0).unwrap();
        let m = Modulo::nuovo("c", g(3, 4), adesso, None); assert_eq!((m.alle_da, m.alle_a), (ora(11), ora(12)));
        assert_eq!(Modulo::nuovo("c", g(3, 5), adesso, None).alle_da, ora(9));
        // At eleven at night it ends the day after.
        let tardi = Modulo::nuovo("c", g(3, 5), adesso, Some(23)); assert_eq!((tardi.al, tardi.alle_a), (g(3, 6), ora(0)));
        let x = m.con_inizio(g(3, 8), ora(23)); assert_eq!((x.al, x.alle_a), (g(3, 9), ora(0)));
        assert!(m.errore(None).is_some());
        let m = Modulo { titolo: " Cena ".into(), ..m }; assert!(m.errore(None).is_none());
        assert!(Modulo { al: g(3, 3), ..m.clone() }.errore(None).is_some());
        assert!(Modulo { ripeti: "daily".into(), fino_al: Some(g(3, 1)), ..m.clone() }.errore(None).is_some());
        let j = m.json(None, &Utc, "UTC"); assert_eq!((s(&j, "title"), s(&j, "start"), &j["repeat"], j.get("changeRepeat")), ("Cena", "2026-03-04T11:00:00.000Z", &Value::Null, None));
        let r = Modulo { ripeti: "weekly".into(), fino_al: Some(g(5, 1)), intero: true, ..m.clone() }.json(Some(&m), &Utc, "UTC");
        assert_eq!((s(&r, "end"), s(&r, "repeat"), s(&r, "repeatUntil"), &r["changeRepeat"]), ("2026-03-05", "weekly", "2026-05-01", &json!(true)));
    }
    #[test]
    fn avanti_e_indietro() {
        for x in [e("Cena", "2026-03-04T18:00:00Z", "2026-03-04T20:00:00Z"), e("Ferie", "2026-03-04", "2026-03-07")] { let m = Modulo::di(&x); let j = m.json(Some(&m), &Utc, "UTC"); let y = Evento::di(j, &Utc).unwrap(); assert_eq!((x.da, x.a, x.primo, x.ultimo), (y.da, y.a, y.primo, y.ultimo)) }
    }
    #[test]
    fn a_mano() {
        for t in ["27/12/2026", "27.12.26", "27/12", "2026-12-27", " 27-12-2026 ", "27.12."] { assert_eq!(leggi_giorno(t, 2026), Some(g(12, 27)), "{t}") }
        for t in ["", "32/1", "domani", "1/2/3/4"] { assert_eq!(leggi_giorno(t, 2026), None, "{t}") }
        assert_eq!((leggi_ora("9"), leggi_ora("9:30"), leggi_ora("0930"), leggi_ora("25:00")), (Some(ora(9)), NaiveTime::from_hms_opt(9, 30, 0), NaiveTime::from_hms_opt(9, 30, 0), None));
    }
}
