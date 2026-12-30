//! The notifications drawn by us, in place of the system's: who is in which card is decided in `Queue`, without windows; below
//! it, the small window that shows them. The cards are drawn by `ui/popup.slint`, also in the preview of the settings.
use crate::{C, I, NoticeCard, NoticeLine, Notices, T, app::{App, model, then}, conversations::{MailRef, Message, Row}, language, lock, notifications, sounds, state::{self, Mailbox}, store::Settings, themes};
use serde_json::{Value, json};
use slint::{ComponentHandle, PhysicalPosition, PhysicalSize};
use std::{cell::{Cell, RefCell}, collections::{HashMap, HashSet}, rc::Rc, sync::LazyLock, time::{Duration, Instant}};

pub const SYSTEM: &str = "sistema";
pub const FULL: &str = "completa";
pub const SIMPLE: &str = "semplice";
pub const BY_MAILBOX: &str = "casella";
pub const BY_SENDER: &str = "mittente";
pub const BY_NOTHING: &str = "nessuno";
/// More than these waiting on the screen help nobody.
const MOST: usize = 100;

/// One message to announce. Without `mail` there's nothing to act upon: a summary, a new sign-in, an update.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Item { pub tag: String, pub who: String, pub subject: String, pub body: String, pub url: String, /** Address of the mailbox, if the server said it. */ pub account: String, pub mail: Option<MailRef>, /** The meeting this reminder is about. */ pub join: String, /** Made up, for trying out. */ pub sample: bool }
impl Item {
    fn of(v: &Value, account: &str) -> Item {
        let s = |k: &str| v[k].as_str().unwrap_or("").to_string();
        let (body, url) = (s("body"), s("url"));
        // Two lines: the subject, then how the text starts. In a summary, all of them are one text.
        let mail = state::from_notification(&url).and_then(|m| { let (account_id, uid_validity, uid) = m.which?; Some(MailRef { account_id, folder: m.mail_folder, uid, uid_validity }) });
        let (subject, body) = match (&mail, body.split_once('\n')) { (Some(_), Some((a, b))) => (a.to_string(), b.to_string()), (None, Some(_)) => (String::new(), body), _ => (body, String::new()) };
        let who = Some(s("title")).filter(|t| !t.is_empty()).unwrap_or_else(|| tr!("Nuova posta"));
        let body = if mail.is_some() { own_words(&body) } else { body.trim().into() };
        Item { tag: Some(s("tag")).filter(|t| !t.is_empty()).unwrap_or_else(|| url.clone()), who, subject: subject.trim().into(), body, url, account: account.into(), mail, join: if v["event"] == true { s("join") } else { String::new() }, sample: false }
    }
}
/// Where the message quoted in a reply begins: "Il … ha scritto:" and the like with a date in it, Outlook's headers, the lines with ">".
static QUOTED: LazyLock<regex::Regex> = LazyLock::new(|| regex::Regex::new(concat!(
    r"(?is)(?:^|\s)(?:il|on|am|le|el|op)\s.{0,250}?\d.{0,250}?(?:ha scritto|wrote|a écrit|escribió|schreef|schrieb[^:\n]{0,150})\s*:",
    r"|(?im)-{2,}\s*(?:original message|messaggio originale|ursprüngliche nachricht)\s*-{2,}",
    r"|(?is)(?:^|\s)(?:da|from|von):\s.{0,250}?\s(?:inviato|sent|gesendet):",
    r"|(?m)^\s*>")).expect("regola delle citazioni"));
/// Only what was written in this message: in a reply the server's text goes on with the one quoted, which says nothing new.
fn own_words(t: &str) -> String {
    let own = QUOTED.find(t).map_or(t, |m| &t[..m.start()]).trim();
    // All quote: better that than nothing.
    if own.is_empty() { t.trim() } else { own }.into()
}
/// What the server sent: when several messages come together it also gives them one by one, and only then the summary isn't needed.
fn single(d: &Value) -> Vec<Value> { match d["items"].as_array() { Some(l) if !l.is_empty() => l.clone(), _ => vec![d.clone()] } }
pub fn read(d: &Value) -> Vec<Item> { let account = d["account"].as_str().unwrap_or(""); single(d).iter().map(|v| Item::of(v, account)).collect() }

/// How they were chosen to look, on this computer.
#[derive(Clone, Debug, PartialEq)]
pub struct Look { pub full: bool, pub by: String, pub rows: usize, pub place: u32, /** None: until closed. */ pub lasts: Option<Duration>, pub wait: bool }
impl Look { pub fn of(i: &Settings) -> Look { Look { full: i.notice_style != SIMPLE, by: i.notice_groups.clone(), rows: i.notice_rows.max(1) as usize, place: i.notice_place, lasts: (!i.notice_stays).then(|| Duration::from_secs(i.notice_seconds as u64)), wait: i.notice_waits } } }

#[derive(Default)]
pub struct Queue { /** The latest first. */ items: Vec<Item>, chosen: Option<String>, asks: Option<String>, waiting: HashSet<String>, errors: HashMap<String, String>, /** Groups shown whole. */ spread: HashSet<String> }
impl Queue {
    pub fn add(&mut self, i: Item) { self.items.retain(|x| x.tag != i.tag); self.items.insert(0, i); self.items.truncate(MOST) }
    fn remove(&mut self, tag: &str) {
        self.items.retain(|x| x.tag != tag); self.waiting.remove(tag); self.errors.remove(tag);
        for x in [&mut self.chosen, &mut self.asks] { if x.as_deref() == Some(tag) { *x = None } }
    }
    fn find(&self, tag: &str) -> Option<&Item> { self.items.iter().find(|x| x.tag == tag) }
    fn mailbox<'a>(i: &Item, l: &'a [Mailbox]) -> Option<&'a Mailbox> { l.iter().find(|c| i.mail.as_ref().is_some_and(|m| m.account_id == c.id) || i.mail.is_none() && !i.account.is_empty() && c.email.eq_ignore_ascii_case(&i.account)) }
    fn key(i: &Item, by: &str, l: &[Mailbox]) -> String {
        match by { BY_NOTHING => format!("una {}", i.tag), BY_SENDER => format!("da {}", i.who.to_lowercase()), _ => format!("in {}", Self::mailbox(i, l).map_or("", |c| c.id.as_str())) }
    }
    /// The groups, the one with the latest message first.
    fn groups(&self, by: &str, l: &[Mailbox]) -> Vec<(String, Vec<&Item>)> {
        let mut o: Vec<(String, Vec<&Item>)> = vec![];
        for i in &self.items { let k = Self::key(i, by, l); match o.iter_mut().find(|x| x.0 == k) { Some(x) => x.1.push(i), None => o.push((k, vec![i])) } }
        o
    }
    fn close(&mut self, key: &str, by: &str, l: &[Mailbox]) { let v: Vec<String> = self.items.iter().filter(|i| Self::key(i, by, l) == key).map(|i| i.tag.clone()).collect(); for t in v { self.remove(&t) } }
    pub fn cards(&self, look: &Look, l: &[Mailbox]) -> Vec<NoticeCard> {
        self.groups(&look.by, l).into_iter().map(|(key, v)| {
            let (alone, by_sender) = (v.len() == 1, look.by == BY_SENDER);
            let first = Self::mailbox(v[0], l);
            let colours = |c: Option<&Mailbox>| { let t = c.map_or(themes::rgb(themes::TINTS[0].1), |c| themes::from_text(&c.color)); (t, themes::ink(t)) };
            let (tint, ink) = colours(first);
            let shown = if self.spread.contains(&key) { v.len() } else { look.rows.min(v.len()) };
            let lines = v[..shown].iter().map(|i| {
                let c = Self::mailbox(i, l); let (tint, ink) = colours(c); let is = |x: &Option<String>| x.as_deref() == Some(i.tag.as_str());
                NoticeLine { id: i.tag.as_str().into(), who: i.who.as_str().into(), subject_line: i.subject.as_str().into(), body: i.body.as_str().into(), place: if by_sender { c.map_or("", |c| c.view()).into() } else { "".into() }, tint, ink, lit: is(&self.chosen), asks: is(&self.asks), waiting: self.waiting.contains(&i.tag), error: self.errors.get(&i.tag).cloned().unwrap_or_default().into(), mail: i.mail.is_some(), join: !i.join.is_empty() }
            }).collect();
            let how_many = if alone { String::new() } else { tr!("{0} nuove", v.len()) };
            // By sender and alone, the card says who once: above there's the mailbox, as always.
            let sender = by_sender && !alone;
            let heading = if sender { v[0].who.clone() } else { first.map_or("Posta".into(), |c| c.view().to_string()) };
            let hint = if alone { first.filter(|c| c.view() != c.email).map_or(String::new(), |c| c.email.clone()) } else { how_many };
            NoticeCard { key: key.into(), initials: themes::initials(&heading).into(), heading: heading.into(), hint: hint.into(), glyph: if sender { "".into() } else { first.map_or("i_bell", |c| if c.logo.is_empty() { "i_mailboxes" } else { c.logo.as_str() }).into() }, tint, ink, full: look.full, alone, rest: (v.len() - shown) as i32, lines: model(lines) }
        }).collect()
    }
}

// ---- the preview and the samples ----

/// Made-up messages in the user's own mailboxes, so the colours are the real ones; what they show is what the server would send.
fn samples(l: &[Mailbox], content: &str) -> Vec<Item> {
    let one = |n: usize, m: usize, who: &str, subject: String, body: String| {
        let c = &l[m % l.len()];
        let mail = MailRef { account_id: c.id.clone(), folder: "INBOX".into(), uid: n as i64, uid_validity: "0".into() };
        let base = Item { tag: format!("prova:{n}"), account: c.email.clone(), mail: Some(mail), sample: true, ..Default::default() };
        if content == "minimal" { Item { who: tr!("Nuovo messaggio"), subject: c.view().into(), ..base } } else { Item { who: who.into(), subject, body: if content == "preview" { body } else { String::new() }, ..base } }
    };
    vec![
        one(1, 1, "Banca Esempio", tr!("Il tuo estratto conto"), tr!("È disponibile l’estratto conto di dicembre. Lo trovi nella tua area riservata, insieme a quelli dei mesi scorsi.")),
        one(2, 0, "Marco Galli", tr!("Riunione di giovedì"), tr!("Ti va bene spostarla alle 15? La sala grande è libera fino a sera.")),
        one(3, 0, "Ida Neri", tr!("Foto del viaggio"), tr!("Ne ho scelte una ventina, dimmi quali vuoi stampare.")),
        one(4, 0, "Ida Neri", tr!("Preventivo"), tr!("Ciao, ti mando il preventivo di cui parlavamo ieri. Dagli un’occhiata quando puoi e fammi sapere se c’è qualcosa da cambiare.")),
    ]
}
fn boxes(l: &[Mailbox]) -> Vec<Mailbox> {
    if !l.is_empty() { return l.to_vec() }
    [("Casa", "casa@example.com", "#0a64f0"), ("Lavoro", "lavoro@example.com", "#c2570c")].map(|(n, e, c)| Mailbox { id: n.into(), name: n.into(), email: e.into(), color: c.into(), ..Default::default() }).into()
}
fn content(a: &App) -> String { a.p.borrow().preference("notificationContent").as_str().unwrap_or("preview").into() }
/// For the settings: one message by itself, then several together with one of them touched.
pub fn preview(a: &App) -> (Vec<NoticeCard>, Vec<NoticeCard>) {
    let (l, look) = (boxes(&a.p.borrow().mailboxes), Look::of(&a.store.load()));
    let mut v = samples(&l, &content(a));
    let mut one = Queue::default(); one.add(v.remove(0));
    let mut many = Queue::default(); for i in v { many.add(i) }
    many.chosen = many.items.first().map(|i| i.tag.clone());
    (one.cards(&look, &l), many.cards(&look, &l))
}
/// Shows the samples for real, the way they were chosen.
pub fn try_out(a: &Rc<App>) {
    let l = boxes(&a.p.borrow().mailboxes);
    let v = samples(&l, &content(a));
    if a.store.load().notice_style == SYSTEM { for i in v.iter().rev().take(1) { notifications::show(&i.who, &together(i), &i.tag, "/", false) } return }
    S.with_borrow_mut(|s| { for i in v { s.q.add(i) } s.at_once = true });
    draw(a, true)
}
fn together(i: &Item) -> String { if i.subject.is_empty() || i.body.is_empty() { format!("{}{}", i.subject, i.body) } else { format!("{}\n{}", i.subject, i.body) } }

// ---- arriving and leaving ----

/// From any thread: what the server sent.
pub fn arrive(d: Value) { then(move |a| {
    let sound = d["sound"].as_str().filter(|s| sounds::known(s)).map(String::from);
    if a.store.load().notice_style == SYSTEM {
        for i in read(&d) { notifications::show(&i.who, &together(&i), &i.tag, &i.url, sound.is_some()) }
        // The system keeps its own quiet over a game or a film: ours does the same.
        if let Some(s) = sound && !quiet() { sounds::play(&s) }
        return
    }
    // Heard when they are seen: they may have to wait for the end of a film.
    S.with_borrow_mut(|s| { for i in read(&d) { s.q.add(i) } if sound.is_some() { s.sound = sound } });
    draw(a, true)
}) }
/// Something of the program itself: an update.
pub fn say(t: &str) { arrive(json!({"title": "Posta", "body": t, "tag": "aggiornamento", "url": "/"})) }
/// Read or removed elsewhere.
pub fn clear(tag: &str) { notifications::remove(tag); let t = tag.to_string(); then(move |a| { S.with_borrow_mut(|s| s.q.remove(&t)); draw(a, false) }) }
/// Chosen otherwise in the settings: what is on the screen follows. Back to the system's, ours go.
pub fn changed(a: &Rc<App>) { if a.store.load().notice_style == SYSTEM { S.with_borrow_mut(|s| s.q = Queue::default()) } draw(a, true) }

// ---- the window ----

#[derive(Default)]
struct State { q: Queue, look: Option<Look>, window: Option<Notices>, /** Without looking at whether something is full screen. */ at_once: bool, left: Duration, turn: Option<Instant>, checked: Option<Instant>, spot: Option<(i32, i32, u32, u32)>, /** Of the latest arrived, not heard yet. */ sound: Option<String> }
thread_local!(static S: RefCell<State> = Default::default());
thread_local!(static OVER: Cell<bool> = const { Cell::new(false) });
thread_local!(static OPENING: Cell<bool> = const { Cell::new(false) });

/// Before any window: ours, and only ours, is born without taking the keyboard and without a place among the open programs.
pub fn prepare() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new().with_winit_window_attributes_hook(|w| {
        if !OPENING.get() { return w }
        let w = w.with_active(false);
        #[cfg(windows)]
        { use slint::winit_030::winit::platform::windows::{CornerPreference, WindowAttributesExtWindows}; w.with_skip_taskbar(true).with_corner_preference(CornerPreference::Round) }
        // On its own, out of reach of the window manager: it neither moves it nor gives it the keyboard.
        #[cfg(target_os = "linux")]
        { use slint::winit_030::winit::platform::x11::{WindowAttributesExtX11, WindowType}; w.with_override_redirect(true).with_x11_window_type(vec![WindowType::Notification]) }
    }).select()
}
fn open(a: &Rc<App>) -> Result<Notices, slint::PlatformError> {
    use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
    OPENING.set(true);
    // Whoever asks for the window first makes it be born: here, while the sign is up.
    let w = Notices::new().inspect(|w| { w.window(); });
    OPENING.set(false);
    let w = w?;
    w.global::<I>().on_of(|n| themes::glyph(&n));
    w.global::<T>().on_translate(|k, _| language::compose(&k, &[]).into());
    a.dress(&w.global::<C>());
    w.on_tap(|id, what| { let (id, what) = (id.to_string(), what.to_string()); then(move |a| tap(a, &id, &what)) });
    OVER.set(false);
    w.window().on_winit_window_event(|_, e| { match e { WindowEvent::CursorEntered { .. } | WindowEvent::CursorMoved { .. } => OVER.set(true), WindowEvent::CursorLeft { .. } => OVER.set(false), _ => {} } EventResult::Propagate });
    Ok(w)
}
/// `again`: the time they stay starts over.
fn draw(a: &Rc<App>, again: bool) {
    let look = Look::of(&a.store.load());
    let cards = S.with_borrow(|s| s.q.cards(&look, &boxes(&a.p.borrow().mailboxes)));
    let w = S.with_borrow_mut(|s| { if again { s.left = look.lasts.unwrap_or_default() } s.look = Some(look); s.window.as_ref().map(|w| w.clone_strong()) });
    if let Some(w) = w { w.set_cards(model(cards)) }
}
pub fn colors(a: &App) { if let Some(w) = S.with_borrow(|s| s.window.as_ref().map(|w| w.clone_strong())) { a.dress(&w.global::<C>()) } }
fn hide() { let w = S.with_borrow_mut(|s| { s.spot = None; s.at_once = false; s.window.take() }); if let Some(w) = w { let _ = w.hide(); } OVER.set(false) }

/// At every turn of the window: opens it, keeps it in its corner, and closes it in time.
/// No notification waiting or on the screen.
pub fn quiet_now() -> bool { S.with_borrow(|s| s.q.items.is_empty() && s.window.is_none()) }
pub fn follow(a: &Rc<App>) {
    let now = Instant::now();
    let (empty, shown) = S.with_borrow(|s| (s.q.items.is_empty(), s.window.is_some()));
    if empty { if shown { hide() } return S.with_borrow_mut(|s| s.sound = None) }
    if !shown {
        // Something is full screen: they wait, all of them, and it's looked at again in a second.
        let wait = S.with_borrow_mut(|s| { if s.checked.is_some_and(|t| now - t < Duration::from_secs(1)) && !s.at_once { return true } s.checked = Some(now); !s.at_once && s.look.as_ref().is_some_and(|l| l.wait) && quiet() });
        if wait { return }
        match open(a) {
            Ok(w) => { S.with_borrow_mut(|s| { s.window = Some(w.clone_strong()); s.turn = None }); draw(a, true); settle(a, &w); if let Err(e) = w.show() { eprintln!("avviso non mostrato: {e}") } }
            Err(e) => { eprintln!("avviso non mostrato: {e}"); S.with_borrow_mut(|s| s.q = Queue::default()) }
        }
        return
    }
    if let Some(s) = S.with_borrow_mut(|s| s.sound.take()) { sounds::play(&s) }
    let (over, w) = S.with_borrow_mut(|s| {
        let passed = s.turn.replace(now).map_or(Duration::ZERO, |t| now - t);
        let stays = s.look.as_ref().is_none_or(|l| l.lasts.is_none());
        // With the mouse on them, or while something is being done, the time stands still.
        if !stays && !OVER.get() && s.q.waiting.is_empty() { s.left = s.left.saturating_sub(passed) }
        (!stays && s.left.is_zero(), s.window.as_ref().map(|w| w.clone_strong()))
    });
    if over { S.with_borrow_mut(|s| s.q = Queue::default()); return hide() }
    if let Some(w) = w { settle(a, &w) }
}
/// Its size and its place, in the corner chosen; both change with what it shows.
fn settle(a: &Rc<App>, w: &Notices) {
    use slint::winit_030::WinitWindowAccessor;
    // Before it exists, the scale is that of the main window.
    let base = w.window().with_winit_window(|x| x.scale_factor() as f32).or_else(|| a.f.window().with_winit_window(|x| x.scale_factor() as f32)).unwrap_or(1.0);
    crate::app::scale_window(w.window(), base * a.scale.get());
    let k = base * a.scale.get();
    let Some(area) = area() else { return };
    let margin = (12.0 * base) as i32;
    let size = ((420.0 * k) as i32, (w.get_tall() * k).ceil() as i32);
    let place = S.with_borrow(|s| s.look.as_ref().map_or(5, |l| l.place));
    let to = spot(place, area, size, margin);
    if S.with_borrow_mut(|s| s.spot.replace(to) != Some(to)) { w.window().set_size(PhysicalSize::new(to.2, to.3)); w.window().set_position(PhysicalPosition::new(to.0, to.1)) }
    #[cfg(windows)]
    never_in_front(lock::handle(w.window()));
}
/// Where it goes, and how big it can be. `place` from the top left, in rows of three.
fn spot(place: u32, (x, y, w, h): (i32, i32, i32, i32), (wide, tall): (i32, i32), margin: i32) -> (i32, i32, u32, u32) {
    let (wide, tall) = (wide.clamp(1, (w - 2 * margin).max(1)), tall.clamp(1, (h - 2 * margin).max(1)));
    let left = match place % 3 { 0 => x + margin, 1 => x + (w - wide) / 2, _ => x + w - wide - margin };
    let top = if place < 3 { y + margin } else { y + h - tall - margin };
    (left, top, wide as u32, tall as u32)
}
/// The part of the main screen the bar leaves free.
#[cfg(windows)]
fn area() -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::{Foundation::RECT, UI::WindowsAndMessaging::{SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW}};
    let mut r = RECT::default();
    unsafe { SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut r).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0)) }.ok()?;
    Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
}
#[cfg(target_os = "linux")]
fn area() -> Option<(i32, i32, i32, i32)> {
    use gtk::gdk::{self, prelude::*};
    let d = gdk::Display::default()?;
    let m = d.primary_monitor().or_else(|| d.monitor(0))?;
    let (r, k) = (m.workarea(), m.scale_factor());
    Some((r.x() * k, r.y() * k, r.width() * k, r.height() * k))
}
/// A click on it must not take the keyboard from whoever is typing elsewhere. The library writes these again now and then.
#[cfg(windows)]
fn never_in_front(h: isize) {
    use windows::Win32::{Foundation::HWND, UI::WindowsAndMessaging::{GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW}};
    if h == 0 { return }
    let h = HWND(h as *mut _);
    unsafe { let x = GetWindowLongPtrW(h, GWL_EXSTYLE); let y = (x | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize) & !(WS_EX_APPWINDOW.0 as isize); if x != y { SetWindowLongPtrW(h, GWL_EXSTYLE, y); } }
}
/// A game, a film or a presentation has the whole screen, or the screen is locked.
#[cfg(windows)]
fn quiet() -> bool {
    use windows::Win32::UI::Shell::{QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState};
    unsafe { SHQueryUserNotificationState() }.is_ok_and(|s| [QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN].contains(&s))
}
#[cfg(not(windows))]
fn quiet() -> bool { false }

// ---- what is touched ----

pub fn tap(a: &Rc<App>, id: &str, what: &str) {
    let item = S.with_borrow(|s| s.q.find(id).cloned());
    match (what, item) {
        ("chiudi", _) => { let (by, l) = (a.store.load().notice_groups, boxes(&a.p.borrow().mailboxes)); S.with_borrow_mut(|s| s.q.close(id, &by, &l)) }
        ("altre", _) => S.with_borrow_mut(|s| { s.q.spread.insert(id.into()); }),
        ("riga", Some(_)) => S.with_borrow_mut(|s| { let q = &mut s.q; q.asks = None; q.chosen = if q.chosen.as_deref() == Some(id) { None } else { Some(id.into()) } }),
        ("elimina", Some(_)) => S.with_borrow_mut(|s| { s.q.errors.remove(id); s.q.asks = Some(id.into()) }),
        ("no", Some(_)) => S.with_borrow_mut(|s| s.q.asks = None),
        (_, Some(i)) if i.sample => S.with_borrow_mut(|s| s.q.remove(id)),
        // Locked: first the window, that asks for the check.
        ("letto" | "sì" | "rispondi", Some(_)) if lock::closed(a) => a.front(),
        ("letto", Some(i)) => send(a, i, json!({"type": "seen", "value": true})),
        ("sì", Some(i)) => send(a, i, json!({"type": "delete"})),
        ("rispondi", Some(Item { mail: Some(m), .. })) => {
            S.with_borrow_mut(|s| s.q.remove(id));
            a.front();
            // A page left open would stay above what one writes.
            if a.f.get_screen() == "posta" { crate::more::close(a) }
            crate::composer::reply(a, "rispondi", &Row::alone(Message { mail_ref: m, ..Default::default() }))
        }
        ("partecipa", Some(i)) => { S.with_borrow_mut(|s| s.q.remove(id)); crate::file::outside(&i.join) }
        ("apri", Some(i)) => { S.with_borrow_mut(|s| s.q.remove(id)); a.open_notice(&i.url) }
        _ => return,
    }
    draw(a, true)
}
/// The line goes away when the server has done it; if it says no, it stays and says why.
fn send(a: &Rc<App>, i: Item, action: Value) {
    let Some(m) = i.mail else { return };
    let tag = i.tag;
    if !S.with_borrow_mut(|s| { s.q.errors.remove(&tag); s.q.waiting.insert(tag.clone()) }) { return }
    let (api, body) = (a.api.clone(), state::action_body(&[m], &action));
    a.run(async move { api.submit("POST", "api/messages/actions", body).await }, move |a, r| {
        S.with_borrow_mut(|s| { s.q.waiting.remove(&tag); match &r { Ok(_) => s.q.remove(&tag), Err(e) => { s.q.asks = None; if s.q.find(&tag).is_some() { s.q.errors.insert(tag.clone(), e.explain()); } } } });
        if r.is_ok() { a.refresh() }
        draw(a, true)
    });
}
/// For the walk through the screens: the first message on them, and where the window is.
#[cfg(debug_assertions)]
pub fn first() -> Option<String> { S.with_borrow(|s| s.q.items.first().map(|i| i.tag.clone())) }
#[cfg(debug_assertions)]
pub fn where_is() -> Option<(i32, i32, u32, u32)> { S.with_borrow(|s| s.spot) }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_what_was_written() {
        for (t, own) in [
            ("Ok Il lun 28 dic 2026, 19:19 Vincenzo Raia <v@example.com> ha scritto:", "Ok"),
            ("Va bene, ci sentiamo.\nIl giorno mer 3 gen 2026 alle ore 10:02 Ida Neri\n<ida@example.org> ha scritto:\n> Ci sei?", "Va bene, ci sentiamo."),
            ("Sure! On Mon, Dec 28, 2026 at 7:19 PM Ida <ida@example.org> wrote: > hi", "Sure!"),
            ("Ja. Am Mo., 28. Dez. 2026 um 19:19 Uhr schrieb Ida <ida@example.org>:", "Ja."),
            ("Ricevuto -----Messaggio originale----- Da: Ida", "Ricevuto"),
            ("Grazie Da: Ida Neri <ida@example.org> Inviato: lunedì 28 dicembre 2026 19:19 A: me", "Grazie"),
            ("sì\n> la tua domanda", "sì"),
            // Nothing quoted, or nothing else: as it is.
            ("Il pacco è in consegna oggi tra le 14 e le 18.", "Il pacco è in consegna oggi tra le 14 e le 18."),
            ("Il libro che ha scritto: bello", "Il libro che ha scritto: bello"),
            ("On Mon, Dec 28, 2026 Ida wrote: hi", "On Mon, Dec 28, 2026 Ida wrote: hi"),
        ] { assert_eq!(own_words(t), own, "{t}") }
        let v = json!({"title": "Vincenzo", "body": "Re: Ok\nOk Il lun 28 dic 2026, 19:19 Vincenzo <v@example.com> ha scritto:", "tag": "Casa:1", "url": "/?open=Casa.7.1"});
        assert_eq!((read(&v)[0].subject.as_str(), read(&v)[0].body.as_str()), ("Re: Ok", "Ok"));
    }
    use slint::Model;
    fn mailboxes() -> Vec<Mailbox> { boxes(&[]) }
    fn look(by: &str) -> Look { Look { full: true, by: by.into(), rows: 2, place: 5, lasts: None, wait: true } }
    fn mail(n: i64, mailbox: &str, who: &str) -> Value { json!({"title": who, "body": format!("Oggetto {n}\nTesto {n}"), "tag": format!("{mailbox}:{n}"), "url": format!("/?open={mailbox}.7.{n}")}) }
    fn queue() -> Queue { let mut q = Queue::default(); for v in [mail(1, "Casa", "Ida"), mail(2, "Lavoro", "Ida"), mail(3, "Casa", "Marco"), mail(4, "Casa", "Ada")] { for i in read(&v) { q.add(i) } } q }
    #[test]
    fn what_the_server_sends() {
        let i = &read(&mail(12, "Casa", "Ida"))[0];
        assert_eq!((i.who.as_str(), i.subject.as_str(), i.body.as_str()), ("Ida", "Oggetto 12", "Testo 12"));
        assert_eq!(i.mail, Some(MailRef { account_id: "Casa".into(), folder: "INBOX".into(), uid: 12, uid_validity: "7".into() }));
        assert_eq!(together(i), "Oggetto 12\nTesto 12");
        // Several together: one by one. From an older server only the summary, whole and with nothing to act upon.
        let mut v = json!({"title": "2 nuovi messaggi in Casa", "body": "Ida: a\nMarco: b", "tag": "Casa:batch", "url": "/", "account": "casa@example.com", "items": [mail(1, "Casa", "Ida"), mail(2, "Casa", "Marco")]});
        assert_eq!(read(&v).iter().map(|i| i.tag.as_str()).collect::<Vec<_>>(), ["Casa:1", "Casa:2"]);
        v["items"] = json!([]);
        let i = &read(&v)[0];
        assert_eq!((i.mail.is_none(), i.subject.as_str(), i.body.as_str()), (true, "", "Ida: a\nMarco: b"));
        assert_eq!(Queue::mailbox(i, &mailboxes()).map(|c| c.id.as_str()), Some("Casa"));
        let i = &read(&json!({"title": "Riunione", "body": "Fra 30 minuti · 11:00", "tag": "evento:c:u", "url": "/calendar?day=2026-07-02", "event": true, "join": "https://meet.example.com/x"}))[0];
        assert_eq!((i.join.as_str(), i.mail.is_none()), ("https://meet.example.com/x", true));
        assert!(read(&json!({"title": "Nuovo accesso", "body": "da qui", "tag": "sicurezza:login", "url": "/?settings=sicurezza"}))[0].mail.is_none());
    }
    #[test]
    fn grouped_as_chosen() {
        let (q, l) = (queue(), mailboxes());
        let keys = |by: &str| q.groups(by, &l).into_iter().map(|(k, v)| (k, v.iter().map(|i| i.mail.as_ref().unwrap().uid).collect::<Vec<_>>())).collect::<Vec<_>>();
        assert_eq!(keys(BY_MAILBOX), [("in Casa".into(), vec![4, 3, 1]), ("in Lavoro".into(), vec![2])]);
        assert_eq!(keys(BY_SENDER), [("da ada".into(), vec![4]), ("da marco".into(), vec![3]), ("da ida".into(), vec![2, 1])]);
        assert_eq!(keys(BY_NOTHING).len(), 4);
    }
    #[test]
    fn cards_have_the_colour_of_the_mailbox() {
        let (mut q, l) = (queue(), mailboxes());
        let c = q.cards(&look(BY_MAILBOX), &l);
        assert_eq!((c[0].heading.as_str(), c[0].alone, c[0].rest, c[0].lines.row_count()), ("Casa", false, 1, 2));
        assert_eq!((c[1].tint, c[1].alone, c[1].hint.as_str()), (themes::from_text("#c2570c"), true, "lavoro@example.com"));
        // By sender, every line keeps the colour and the name of its own mailbox.
        let c = q.cards(&look(BY_SENDER), &l);
        let two: Vec<_> = c[2].lines.iter().map(|x| (x.place.to_string(), x.tint)).collect();
        assert_eq!(two, [("Lavoro".to_string(), themes::from_text("#c2570c")), ("Casa".to_string(), themes::from_text("#0a64f0"))]);
        q.spread.insert("in Casa".into());
        assert_eq!(q.cards(&look(BY_MAILBOX), &l)[0].rest, 0);
        q.close("in Casa", BY_MAILBOX, &l);
        assert_eq!(q.items.len(), 1);
    }
    #[test]
    fn the_same_one_is_not_repeated() {
        let mut q = queue();
        q.chosen = Some("Casa:1".into()); q.asks = q.chosen.clone();
        q.add(read(&mail(1, "Casa", "Ida")).remove(0));
        assert_eq!((q.items.len(), q.items[0].tag.as_str()), (4, "Casa:1"));
        q.remove("Casa:1");
        assert!(q.items.len() == 3 && q.chosen.is_none() && q.asks.is_none());
    }
    #[test]
    fn in_every_corner() {
        let area = (0, 0, 1000, 700);
        let at = |p| spot(p, area, (400, 200), 10);
        assert_eq!((at(0), at(1), at(5)), ((10, 10, 400, 200), (300, 10, 400, 200), (590, 490, 400, 200)));
        assert_eq!(spot(3, (100, 50, 300, 300), (400, 900), 10), (110, 60, 280, 280));
    }
    #[test]
    fn samples_show_what_was_chosen() {
        let l = mailboxes();
        assert!(samples(&l, "preview").iter().all(|i| !i.body.is_empty() && i.sample));
        assert!(samples(&l, "full").iter().all(|i| i.body.is_empty() && !i.subject.is_empty()));
        assert!(samples(&l, "minimal").iter().all(|i| i.who == tr!("Nuovo messaggio")));
    }
}
