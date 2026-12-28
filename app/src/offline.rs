//! The mail of the last days kept on this computer, to read and search when the server can't be reached. Off until it's asked for
//! (Settings, Reading); encrypted like the rest of what stays here, deleted on signing out. Same rules as the site
//! (web/src/offline.ts, offlineCollect.ts).
use crate::{api::{Api, Error, Outcome, q}, app::App, attached, conversations::{MailRef, Message, Person}, dates, filters::{Filter, flat}, state::{self, Mail, Page, Where}, stash::{self, Stash}, store::Store};
use serde_json::Value;
use std::{collections::{HashMap, HashSet}, rc::Rc, sync::{Arc, Mutex, atomic::{AtomicBool, AtomicI64, Ordering::Relaxed}}, time::{Duration, Instant}};

pub const DAYS: [u32; 3] = [7, 30, 90];
/// Beyond this no more messages are fetched.
const ROOM: u64 = 400 << 20;
const PAGE: usize = 100;
/// The cursor of a list made here: the server has never seen it.
const HERE: &str = "offline:";
const EVER: u64 = 400 * stash::DAY;
/// How long one waits for the server before looking here: the second time less.
const PATIENCE: Duration = Duration::from_secs(5);
const LITTLE: Duration = Duration::from_millis(1500);

pub struct Copy { store: Arc<Store>, disk: Stash, rows: Mutex<Option<Vec<Message>>>, busy: AtomicBool, away: AtomicBool, last: Mutex<Option<Instant>>, whole: Mutex<Option<Instant>>, at: AtomicI64 }
/// What each folder is for, by mailbox and path.
pub type Uses = HashMap<(String, String), String>;
pub fn uses(p: &Mail) -> Uses { p.mailboxes.iter().flat_map(|m| m.folders.iter().map(|f| ((m.id.clone(), f.path.clone()), f.usage().to_string()))).collect() }
pub fn is_here(caret: Option<&str>) -> bool { caret.is_some_and(|c| c.starts_with(HERE)) }
fn when(m: &Message) -> i64 { dates::instant(&m.date).unwrap_or(m.arrived) }
fn body_key(r: &MailRef) -> String { format!("m {}", state::asked_for(r)) }
fn inside_key(r: &MailRef, via: &str) -> String { format!("{} {via}", body_key(r)) }

impl Copy {
    pub fn new(store: Arc<Store>) -> Self {
        let disk = Stash::with_room(store.dir.join("copia"), store.stash_key(), ROOM + (50 << 20));
        let at = disk.load("aggiornata", EVER).and_then(|b| String::from_utf8(b).ok()?.parse().ok()).unwrap_or(0);
        Copy { store, disk, rows: Mutex::new(None), busy: AtomicBool::new(false), away: AtomicBool::new(false), last: Mutex::new(None), whole: Mutex::new(None), at: AtomicI64::new(at) }
    }
    pub fn on(&self) -> bool { self.store.load().offline }
    pub fn away(&self) -> bool { self.away.load(Relaxed) }
    /// When the inbox was last read from the server.
    pub fn updated(&self) -> i64 { self.at.load(Relaxed) }
    pub fn working(&self) -> bool { self.busy.load(Relaxed) }
    pub fn weight(&self) -> u64 { self.disk.weight() }
    fn cutoff(&self) -> i64 { stash::right_now() as i64 - self.store.load().offline_days as i64 * stash::DAY as i64 }
    pub fn forget(&self) { let mut r = self.rows.lock().unwrap(); self.disk.empty_out(); *r = Some(vec![]); self.at.store(0, Relaxed); *self.whole.lock().unwrap() = None; *self.last.lock().unwrap() = None; self.away.store(false, Relaxed) }
    /// The rows, read once from the disk; what `f` changes is written back.
    fn with_rows<T>(&self, origin: u64, write: bool, f: impl FnOnce(&mut Vec<Message>) -> T) -> T {
        let mut g = self.rows.lock().unwrap();
        let l = g.get_or_insert_with(|| self.disk.load("righe", EVER).and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default());
        if write && origin != self.disk.round() { return f(&mut vec![]) }
        let o = f(l);
        if write && let Ok(b) = serde_json::to_vec(l) { self.disk.write_down("righe", &b, origin) }
        o
    }
    fn rows(&self) -> Vec<Message> { self.with_rows(0, false, |l| l.clone()) }
    /// The rows of a list just arrived from the server.
    pub fn remember(&self, p: &Page, inbox: bool, origin: u64) {
        if !self.on() || p.stale { return }
        let day = self.cutoff();
        let new: HashMap<&MailRef, &Message> = p.messages.iter().chain(&p.related).filter(|m| when(m) >= day).map(|m| (&m.mail_ref, m)).collect();
        self.with_rows(origin, true, |l| { l.retain(|m| !new.contains_key(&m.mail_ref)); l.extend(new.into_values().cloned()) });
        if inbox && origin == self.disk.round() { let now = stash::right_now() as i64; self.at.store(now, Relaxed); self.disk.write_down("aggiornata", now.to_string().as_bytes(), origin) }
    }
    /// Moved or deleted: not to be seen again without the server.
    fn drop_rows(&self, gone: &HashSet<MailRef>, origin: u64) {
        if gone.is_empty() { return }
        self.with_rows(origin, true, |l| l.retain(|m| !gone.contains(&m.mail_ref)));
        for r in gone { self.disk.remove(&body_key(r)); self.disk.remove(&inside_key(r, "busta")) }
    }
    /// An action the server carried out.
    pub fn acted(&self, refs: &[MailRef], action: &Value) {
        if !self.on() { return }
        let (which, yes, origin) = (refs.iter().cloned().collect::<HashSet<_>>(), action["value"] == true, self.disk.round());
        match action["type"].as_str() {
            Some("seen") => self.with_rows(origin, true, |l| l.iter_mut().filter(|m| which.contains(&m.mail_ref)).for_each(|m| m.seen = yes)),
            Some("flagged") => self.with_rows(origin, true, |l| l.iter_mut().filter(|m| which.contains(&m.mail_ref)).for_each(|m| m.flagged = yes)),
            _ => self.drop_rows(&which, origin),
        }
    }
    fn body(&self, r: &MailRef) -> Option<Value> { self.disk.load(&body_key(r), EVER).and_then(|b| serde_json::from_slice(&b).ok()) }
    /// A list made from what is here. None: never collected yet, and an empty list would look like an empty mailbox.
    pub fn page(&self, d: &Where, uses: &Uses, caret: Option<&str>) -> Option<Page> {
        if !self.on() || self.updated() == 0 { return None }
        let from = caret.and_then(|c| c.strip_prefix(HERE)).and_then(|n| n.parse().ok()).unwrap_or(0usize);
        let (here, others) = pick(self.rows(), d, uses, |m| self.body(&m.mail_ref).and_then(|b| b["text"].as_str().map(flat)).unwrap_or_default());
        let more = here.len() > from + PAGE;
        Some(Page { messages: here.into_iter().skip(from).take(PAGE).collect(), related: if from > 0 { vec![] } else { others }, cursor: more.then(|| format!("{HERE}{}", from + PAGE)), reset: true, ..Default::default() })
    }
    /// The server's answer or, if it doesn't come, what is here.
    async fn or_here<T>(&self, long: bool, ask: impl Future<Output = Outcome<T>>, copy: impl Fn() -> Option<T>) -> Outcome<T> {
        if !self.on() { return ask.await }
        let wait = if self.away() { LITTLE } else if long { PATIENCE * 6 } else { PATIENCE };
        tokio::pin!(ask);
        let r = match tokio::time::timeout(wait, &mut ask).await { Ok(r) => r, Err(_) => { if let Some(v) = copy() { self.away.store(true, Relaxed); return Ok(v) } ask.await } };
        match r {
            Err(e) if e.unreachable() => { self.away.store(true, Relaxed); copy().ok_or(e) }
            r => { self.away.store(false, Relaxed); r }
        }
    }
    pub async fn list(&self, d: &Where, uses: &Uses, caret: Option<&str>, ask: impl Future<Output = Outcome<Page>>) -> Outcome<Page> {
        if is_here(caret) { return Ok(self.page(d, uses, caret).unwrap_or_default()) }
        let origin = self.disk.round();
        let inbox = caret.is_none() && d.mailbox.is_none() && d.mail_folder == "INBOX" && d.search.is_empty() && !d.unread_only;
        // A page of the server's list can't go on from here: the list starts again.
        let r = self.or_here(!d.search.is_empty(), ask, || self.page(d, uses, None)).await?;
        if !self.away() { self.remember(&r, inbox, origin) }
        Ok(r)
    }
    pub async fn message(&self, r: &MailRef, ask: impl Future<Output = Outcome<Value>>) -> Outcome<Value> {
        self.or_here(false, ask, || self.body(r).map(|mut v| { v["_copy"] = true.into(); v })).await
    }
    /// The message in a certified mail envelope.
    pub async fn envelope(&self, r: &MailRef, ask: impl Future<Output = Outcome<Value>>) -> Outcome<Value> {
        self.or_here(false, ask, || self.disk.load(&inside_key(r, "busta"), EVER).and_then(|b| serde_json::from_slice(&b).ok())).await
    }

    /// In the background: the lists of the last days, then the messages still missing.
    async fn round(&self, api: &Api, uses: &Uses) -> Outcome<()> {
        let (origin, day) = (self.disk.round(), self.cutoff());
        let due = self.whole.lock().unwrap().is_none_or(|t| t.elapsed() > Duration::from_secs(3600));
        if due {
            let well = self.read_all(api, "INBOX", uses, day, origin).await? & self.read_all(api, state::SENT, uses, day, origin).await?;
            if well { *self.whole.lock().unwrap() = Some(Instant::now()) }
        } else { let p = ask(api, "INBOX", None).await?; self.remember(&p, true, origin) }
        let rows = self.rows();
        self.drop_rows(&rows.iter().filter(|m| when(m) < day).map(|m| m.mail_ref.clone()).collect(), origin);
        let mut l: Vec<_> = rows.into_iter().filter(|m| when(m) >= day && !self.disk.has(&body_key(&m.mail_ref))).collect();
        l.sort_by_key(|m| -m.arrived);
        let mut bad = 0;
        for (n, m) in l.iter().enumerate() {
            if origin != self.disk.round() || !self.on() || (n % 50 == 0 && self.weight() > ROOM) { return Ok(()) }
            let r = &m.mail_ref;
            // This way the server doesn't take it as opened.
            match api.load(&format!("api/offline/message?{}", state::asked_for(r))).await {
                Ok(v) => { bad = 0; let mut whole = v.clone(); crate::app::embed(api, r, &mut whole).await;
                    if let Some(s) = attached::original(&v).and_then(|n| attached::place(&v, n)) && let Ok(o) = api.load(&format!("api/eml?{}", attached::query(r, &s))).await { self.disk.write_down(&inside_key(r, "busta"), o.to_string().as_bytes(), origin) }
                    self.disk.write_down(&body_key(r), whole.to_string().as_bytes(), origin);
                    // Too large with its pictures: at least the text.
                    if !self.disk.has(&body_key(r)) { self.disk.write_down(&body_key(r), v.to_string().as_bytes(), origin) } }
                Err(Error::Server { expired: true, .. } | Error::Server { status: 404, .. }) => self.drop_rows(&HashSet::from([r.clone()]), origin),
                Err(e) if e == Error::GoneOut || e.unreachable() => return Err(e),
                Err(_) => { bad += 1; if bad > 5 { return Ok(()) } }
            }
            tokio::time::sleep(Duration::from_millis(120)).await;
        }
        Ok(())
    }
    /// All the pages, back to the day; what the server no longer has there goes from here too. False: something was missing.
    async fn read_all(&self, api: &Api, folder: &str, uses: &Uses, day: i64, origin: u64) -> Outcome<bool> {
        let start: Vec<MailRef> = self.rows().into_iter().map(|m| m.mail_ref).collect();
        let (mut seen, mut failed, mut caret) = (HashSet::new(), HashSet::new(), None);
        for n in 0.. {
            if n > 60 || origin != self.disk.round() { return Ok(false) }
            let p = ask(api, folder, caret.as_deref()).await?;
            if p.stale || (p.reset && n > 0) { return Ok(false) }
            self.remember(&p, folder == "INBOX", origin);
            failed.extend(p.errors.iter().filter_map(|e| e["accountId"].as_str().map(String::from)).chain(p.pending.iter().cloned()));
            seen.extend(p.messages.iter().map(|m| m.mail_ref.clone()));
            caret = p.cursor;
            if caret.is_none() || (!p.messages.is_empty() && p.messages.iter().all(|m| when(m) < day)) { break }
        }
        // Only among those already here when it began: one arrived meanwhile isn't missing, it is new.
        let usage = if folder == "INBOX" { "inbox" } else { "sent" };
        self.drop_rows(&start.into_iter().filter(|r| !seen.contains(r) && !failed.contains(&r.account_id) && uses.get(&(r.account_id.clone(), r.folder.clone())).is_some_and(|u| u == usage)).collect(), origin);
        Ok(failed.is_empty())
    }
}
async fn ask(api: &Api, folder: &str, caret: Option<&str>) -> Outcome<Page> {
    let v = api.load(&format!("api/messages?limit=100{}{}", if folder == "INBOX" { String::new() } else { format!("&folder={}", q(folder)) }, caret.map(|c| format!("&cursor={}", q(c))).unwrap_or_default())).await?;
    serde_json::from_value(v).map_err(|_| Error::Unreachable)
}

/// 2026-12-01, 1/12/2026 or 1.12.26, as the server reads them (query.rs).
fn day_of(s: &str) -> Option<i64> {
    use chrono::{Local, NaiveDate, TimeZone};
    let n: Vec<i32> = s.split(['-', '/', '.']).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let [a, m, b] = n[..] else { return None };
    let (y, d) = if s.find('-') == Some(4) { (a, b) } else { (if b < 100 { b + 2000 } else { b }, a) };
    Local.from_local_datetime(&NaiveDate::from_ymd_opt(y, m as u32, d as u32)?.and_hms_opt(0, 0, 0)?).earliest().map(|t| t.timestamp_millis())
}
fn people(l: &[Person]) -> String { flat(&l.iter().map(|p| format!("{} {}", p.name, p.address)).collect::<Vec<_>>().join(" ")) }
/// The rows of a view, newest first, and the rest of the conversations. `text`: a message's own words, for searching.
fn pick(rows: Vec<Message>, d: &Where, uses: &Uses, text: impl Fn(&Message) -> String) -> (Vec<Message>, Vec<Message>) {
    let usage = |m: &Message| uses.get(&(m.mail_ref.account_id.clone(), m.mail_ref.folder.clone())).map_or("", String::as_str).to_string();
    let in_view = |m: &Message| match (&d.mailbox, d.mail_folder.as_str()) {
        (Some(c), f) => m.mail_ref.account_id == *c && m.mail_ref.folder == f,
        (_, state::STARS) => m.flagged,
        (_, state::SENT) => usage(m) == "sent", (_, state::SPAM) => usage(m) == "junk", (_, state::TRASH) => usage(m) == "trash", (_, state::DRAFTS) => usage(m) == "drafts",
        (_, f) => match f.strip_prefix(state::TOPIC) { Some(t) => m.topic.as_deref() == Some(t), None => m.mail_ref.folder == "INBOX" },
    };
    let of = |f: Filter| f.value(&d.search);
    let (from, to, subject) = (of(Filter::From).map(|x| flat(&x)), of(Filter::A).map(|x| flat(&x)), of(Filter::Subject).map(|x| flat(&x)));
    let (after, before) = (of(Filter::After).and_then(|x| day_of(&x)), of(Filter::Before).and_then(|x| day_of(&x)));
    let (unread, star, attachments) = (d.unread_only || of(Filter::UnreadOnly).is_some(), of(Filter::Star).is_some(), of(Filter::Attachments).is_some());
    let words: Vec<String> = flat(&crate::filters::ALL.iter().fold(d.search.clone(), |q, f| f.without(&q))).split_whitespace().map(|w| w.replace('"', "")).filter(|w| !w.is_empty()).collect();
    let good = |m: &Message| {
        if (unread && m.seen) || (star && !m.flagged) || (attachments && !m.has_attachments) { return false }
        if from.as_ref().is_some_and(|x| !people(&m.from).contains(x)) || to.as_ref().is_some_and(|x| !people(&m.to).contains(x)) || subject.as_ref().is_some_and(|x| !flat(&m.subject).contains(x)) { return false }
        if after.is_some_and(|t| when(m) < t) || before.is_some_and(|t| when(m) >= t) { return false }
        let near = format!("{} {} {} {}", flat(&m.subject), flat(&m.snippet), people(&m.from), people(&m.to));
        let missing: Vec<_> = words.iter().filter(|w| !near.contains(*w)).collect();
        missing.is_empty() || { let t = text(m); missing.iter().all(|w| t.contains(*w)) }
    };
    let (mut here, mut others) = (vec![], vec![]);
    for m in rows { if in_view(&m) && good(&m) { here.push(m) } else if !matches!(usage(&m).as_str(), "trash" | "junk" | "drafts") { others.push(m) } }
    here.sort_by_key(|m| (-m.arrived, -m.mail_ref.uid));
    (here, others)
}

/// Looks for what is missing, at most every two minutes. `now`: also if it was done a moment ago.
pub fn collect(a: &Rc<App>, now: bool) {
    let c = a.copy.clone();
    if !c.on() || a.store.sign_in().is_none() || a.p.borrow().mailboxes.is_empty() { return }
    if now { *c.whole.lock().unwrap() = None } else if c.last.lock().unwrap().is_some_and(|t| t.elapsed() < Duration::from_secs(120)) { return }
    if c.busy.swap(true, Relaxed) { return }
    let (api, uses) = (a.api.clone(), uses(&a.p.borrow()));
    a.rt.spawn(async move {
        if let Err(e) = c.round(&api, &uses).await && e != Error::GoneOut { eprintln!("copia per leggere senza server: {}", e.explain()) }
        *c.last.lock().unwrap() = Some(Instant::now());
        c.busy.store(false, Relaxed);
        crate::app::then(|a| if crate::sheet::here("impostazioni/lettura") { crate::settings::reading(a) });
    });
}
/// Its place in the settings, as on the site.
pub fn draw(a: &Rc<App>, c: &mut crate::sheet::Card) {
    let i = a.store.load();
    c.tab();
    c.yes(tr!("Leggi la posta anche senza server"), tr!("Tiene su questo dispositivo i messaggi degli ultimi giorni, protetti dal suo blocco. Si cancellano quando esci."), i.offline, |a, yes| {
        a.store.change(|i| i.offline = yes);
        if yes { collect(a, true) } else { a.copy.forget() }
        crate::settings::reading(a)
    });
    if !i.offline { return }
    c.chosen("", DAYS.iter().map(|n| (n.to_string(), tr!("{0} giorni", n))).collect(), &i.offline_days.to_string(), |a, k| { if let Ok(n) = k.parse() { a.store.change(|i| i.offline_days = n); collect(a, true); crate::settings::reading(a) } });
    let k = &a.copy;
    c.caption(if k.working() { tr!("Scarico i messaggi…") } else {
        let mut l = vec![tr!("Occupa {0}.", crate::file::weight(k.weight() as i64))];
        if k.updated() > 0 { l.push(tr!("Aggiornata: {0}.", dates::short(k.updated(), chrono::Local::now()))) }
        l.join(" ")
    });
}
/// How old is what one sees, said when the server doesn't answer.
pub fn told(c: &Copy) -> String { format!("{} · {}", tr!("Senza collegamento"), tr!("aggiornata {0}", dates::short(c.updated(), chrono::Local::now()))) }

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    fn m(uid: i64, folder: &str, subject: &str, from: &str, at: i64) -> Message {
        serde_json::from_value(json!({"accountId": "c", "folder": folder, "uid": uid, "uidValidity": "1", "subject": subject, "from": [{"name": from, "address": format!("{from}@example.com")}], "to": [], "date": "", "arrived": at})).unwrap()
    }
    fn uses() -> Uses { [("INBOX", "inbox"), ("Sent", "sent"), ("Trash", "trash")].into_iter().map(|(f, u)| (("c".into(), f.into()), u.into())).collect() }
    fn uids(l: &[Message]) -> Vec<i64> { l.iter().map(|m| m.mail_ref.uid).collect() }
    #[test]
    fn days() {
        assert!(day_of("2026-12-01").is_some() && day_of("2026-12-01") == day_of("1/12/2026") && day_of("1.12.26") == day_of("2026-12-01"));
        assert!(day_of("31/2/2026").is_none() && day_of("ieri").is_none() && day_of("12/2026").is_none());
    }
    #[test]
    fn what_a_view_shows() {
        let l = vec![m(1, "INBOX", "Perché no", "anna", 10), m(2, "INBOX", "Ciao", "marco", 30), m(3, "Sent", "Ciao", "io", 20), m(4, "Trash", "Ciao", "anna", 40)];
        let see = |d: &Where| { let (h, o) = pick(l.clone(), d, &uses(), |m| if m.mail_ref.uid == 2 { "la strada e qui".into() } else { String::new() }); (uids(&h), uids(&o)) };
        let q = |s: &str| see(&Where { search: s.into(), ..Default::default() }).0;
        assert_eq!(see(&Where::default()), (vec![2, 1], vec![3]));
        assert_eq!(see(&Where::of(None, state::SENT)).0, [3]);
        assert_eq!(see(&Where::of(Some("c"), "Trash")).0, [4]);
        assert_eq!((q("perche"), q("STRADA ciao"), q("da:anna"), q("from:anna ciao"), q("è:contrassegnata")), (vec![1], vec![2], vec![1], vec![], vec![]));
    }
    #[test]
    fn kept_and_forgotten() {
        let dir = crate::store::test_folder("copia");
        let store = Arc::new(Store::open(dir.clone()));
        let now = stash::right_now() as i64;
        let p = Page { messages: vec![m(1, "INBOX", "Uno", "anna", now), m(2, "INBOX", "Due", "anna", now - 40 * stash::DAY as i64)], ..Default::default() };
        let c = Copy::new(store.clone());
        c.remember(&p, true, c.disk.round());
        assert!(c.page(&Where::default(), &uses(), None).is_none(), "off until it's asked for");
        store.change(|i| i.offline = true);
        c.remember(&p, true, c.disk.round());
        // Too old ones stay out; read again after a restart.
        let c = Copy::new(store.clone());
        assert_eq!(uids(&c.page(&Where::default(), &uses(), None).unwrap().messages), [1]);
        let r = p.messages[0].mail_ref.clone();
        c.disk.write_down(&body_key(&r), br#"{"text":"ciao"}"#, c.disk.round());
        c.acted(&[r.clone()], &json!({"type": "seen", "value": true}));
        assert!(c.rows()[0].seen && c.body(&r).is_some());
        c.acted(&[r.clone()], &json!({"type": "archive"}));
        assert!(c.rows().is_empty() && c.body(&r).is_none());
        c.remember(&p, true, c.disk.round()); c.forget();
        assert!(c.page(&Where::default(), &uses(), None).is_none() && std::fs::read_dir(dir.join("copia")).unwrap().next().is_none());
        std::fs::remove_dir_all(dir).unwrap();
    }
    #[test]
    fn many_pages_and_the_server_away() {
        let dir = crate::store::test_folder("lontano");
        let store = Arc::new(Store::open(dir.clone())); store.change(|i| i.offline = true);
        let now = stash::right_now() as i64;
        let c = Copy::new(store);
        c.remember(&Page { messages: (0..150).map(|n| m(n, "INBOX", "x", "anna", now - n)).collect(), ..Default::default() }, true, c.disk.round());
        tokio::runtime::Builder::new_current_thread().enable_time().build().unwrap().block_on(async {
            let d = Where::default();
            let p = c.list(&d, &uses(), None, async { Err(Error::Unreachable) }).await.unwrap();
            assert!(c.away() && p.messages.len() == 100 && is_here(p.cursor.as_deref()));
            let p = c.list(&d, &uses(), p.cursor.as_deref(), async { panic!("the server has never seen it") }).await.unwrap();
            assert_eq!((p.messages.len(), p.cursor), (50, None));
            // A refusal is an answer; and the server is back.
            assert!(c.list(&d, &uses(), None, async { Err(Error::GoneOut) }).await.is_err() && !c.away());
            assert!(c.message(&MailRef::default(), async { Err(Error::Slow) }).await.is_err());
        });
        std::fs::remove_dir_all(dir).unwrap();
    }
}
