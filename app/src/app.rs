//! The window and what happens in it. Everything here runs on the window's thread; the network runs elsewhere and comes back
//! with `fai`. The rules on the mail are in `state.rs`, without windows.
use crate::{offline, Notice, C, MainWindow, I, ListRow, Suggestion, T, FolderEntry, ThreadEntry, PopupEntry, api::{Api, Body, Error, Outcome, q}, conversations::{Person, Row, MailRef, attendees}, store::Store, document::{self, Way}, header, motion::{self, Moving}, smart, file, filters::{self, Filter}, language, page::Page, net, stash::{self, Stash}, state::{self, Where, Mail}, dates, themes};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{cell::{Cell, OnceCell, RefCell}, collections::{HashMap, HashSet}, future::Future, rc::Rc, sync::Arc, time::{Duration, Instant}};

pub type Run = Box<dyn FnOnce(&Rc<App>)>;
type Chosen = Box<dyn FnOnce(&Rc<App>, &str)>;
pub struct App {
    pub f: MainWindow,
    pub api: Arc<Api>, pub store: Arc<Store>, pub stash: Arc<Stash>, /** What can be read without the server. */ pub copy: Arc<offline::Copy>, pub rt: tokio::runtime::Runtime,
    pub p: RefCell<Mail>,
    rows: RefCell<Vec<Row>>, model: Rc<VecModel<ListRow>>, marked: RefCell<HashSet<MailRef>>,
    upload: Cell<bool>, to_reload: Cell<bool>, shut: RefCell<HashMap<String, bool>>,
    pub opened: RefCell<Option<Row>>, pub read: RefCell<Option<Value>>, /** Seen against the theme. */ other_way: Cell<bool>, checker: RefCell<HashMap<MailRef, Value>>,
    pub page: Page, photo: RefCell<HashMap<String, Option<Image>>>, gates: Arc<tokio::sync::Semaphore>,
    menu: RefCell<Option<Chosen>>, question: RefCell<Option<Run>>, notice: RefCell<Option<Run>>, notice_timer: Timer, search_timer: Timer, lookup: Cell<u64>,
    folders_shown: Rc<VecModel<FolderEntry>>, groups: RefCell<Vec<(usize, &'static str)>>, notes: RefCell<Vec<header::Note>>, pub invoice: RefCell<Option<(usize, Value)>>, pub invites: RefCell<Vec<crate::invites::Invite>>, /** The messages around the one being read, if this one is attached. */ pub outer: RefCell<Vec<Value>>, word: String, pub scale: Cell<f32>, pc_tint: Cell<Option<u32>>,
    certificate: RefCell<Option<(String, String)>>, move_step: Cell<Option<Instant>>,
    /** The senders' pictures as they came, for the header of the message: not decrypted from the disk at every opening. */ photo_bytes: RefCell<HashMap<String, Vec<u8>>>,
    /** The list wasn't loaded again while the window was away. */ missed: Cell<bool>, /** Since when nobody sees the window. */ away_since: Cell<Option<Instant>>, refresh_timer: Timer,
}
thread_local!(static APP: OnceCell<Rc<App>> = const { OnceCell::new() });
// Whether the message left halfway has already been looked for, since the last sign-in.
thread_local!(static RESUMED: Cell<bool> = const { Cell::new(false) });
/// From wherever: on the window's thread, as soon as possible.
pub fn then(f: impl FnOnce(&Rc<App>) + Send + 'static) { let _ = slint::invoke_from_event_loop(move || with(f)); }
pub fn with(f: impl FnOnce(&Rc<App>)) { if let Some(a) = APP.with(|a| a.get().cloned()) { f(&a) } }
fn caption(s: &str) -> SharedString { s.into() }
/// From, To, Cc and Bcc of a message, only those with someone, and To always.
fn addresses(d: &Value) -> Vec<(String, Vec<(String, String)>)> {
    [("from", tr!("Da")), ("to", tr!("A")), ("cc", "Cc".into()), ("bcc", tr!("Ccn"))].into_iter()
        .map(|(k, label)| (k, label, serde_json::from_value::<Vec<Person>>(d[k].clone()).unwrap_or_default().into_iter().map(|x| (x.name, x.address)).collect::<Vec<_>>()))
        .filter(|x| x.0 == "to" || !x.2.is_empty()).map(|x| (x.1, x.2)).collect()
}
pub fn model<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(l)) }
const NOTHING: Color = Color::from_argb_encoded(0);
/// After this long with the window away the web view of the message is closed.
const AWAY: Duration = Duration::from_secs(5 * 60);
const PHOTOS_KEPT: usize = 400;

impl App {
    pub fn new(store: Arc<Store>) -> Result<Rc<App>, Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
        let i = store.load();
        language::uses(i.language.as_deref());
        let f = MainWindow::new()?;
        let stash = Arc::new(Stash::new(store.dir.join("scorta"), store.stash_key()));
        let model = Rc::new(VecModel::default());
        f.set_rows(model.clone().into());
        let folders_shown = Rc::new(VecModel::default());
        f.set_folders(folders_shown.clone().into());
        // Only the links of our own header know it: see `header.rs`.
        let mut k = [0u8; 16];
        ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k).map_err(|_| "numeri a caso")?;
        let word: String = k.iter().map(|b| format!("{b:02x}")).collect();
        f.set_menu_width(i.menu_width); f.set_list_width(i.list_width);
        f.window().set_size(slint::LogicalSize::new(i.window.0 as f32, i.window.1 as f32));
        f.global::<I>().on_of(|n| themes::glyph(&n));
        f.global::<T>().on_translate(|k, _| language::compose(&k, &[]).into());
        let copy = Arc::new(offline::Copy::new(store.clone()));
        let a = Rc::new(App { f, api: Arc::new(Api::new(store.clone())), store, stash, copy, rt, p: Default::default(), invoice: Default::default(), invites: Default::default(), outer: Default::default(), rows: Default::default(), model, marked: Default::default(), upload: Cell::new(false), to_reload: Cell::new(false), shut: Default::default(), opened: Default::default(), read: Default::default(), other_way: Cell::new(false), checker: Default::default(), page: Page::default(), photo: Default::default(), gates: Arc::new(tokio::sync::Semaphore::new(4)), menu: Default::default(), question: Default::default(), notice: Default::default(), notice_timer: Timer::default(), search_timer: Timer::default(), lookup: Cell::new(0), certificate: Default::default(), move_step: Cell::new(None), folders_shown, groups: Default::default(), notes: Default::default(), word, scale: Cell::new(1.0), pc_tint: Cell::new(None), photo_bytes: Default::default(), missed: Cell::new(false), away_since: Cell::new(None), refresh_timer: Timer::default() });
        APP.with(|x| { let _ = x.set(a.clone()); });
        a.arrange();
        a.colors();
        a.link_up();
        Ok(a)
    }
    /// Off the window's thread, then back on it.
    pub fn run<T: Send + 'static>(&self, via: impl Future<Output = Outcome<T>> + Send + 'static, after: impl FnOnce(&Rc<App>, Outcome<T>) + Send + 'static) {
        self.rt.spawn(async move { let r = via.await; then(move |a| { if matches!(r, Err(Error::GoneOut)) { a.gone_out() } after(a, r) }) });
    }
    /// A request whose answer isn't looked at closely: only what went wrong is said.
    pub fn submit(&self, method: &'static str, via: String, v: Value, after: impl FnOnce(&Rc<App>, Value) + Send + 'static) {
        let api = self.api.clone();
        self.run(async move { api.submit(method, &via, v).await }, |a, r| match r { Ok(v) => after(a, v), Err(e) => a.mistake(&e) });
    }
    pub fn mistake(&self, e: &Error) { if *e != Error::GoneOut { self.of(&e.explain()) } }
    pub fn of(&self, t: &str) { self.notify(t, None) }
    pub fn notify(&self, t: &str, action: Option<(String, Run)>) { let s = if action.is_some() { 9 } else { 5 }; self.notify_for(t, action, s) }
    pub fn notify_for(&self, t: &str, action: Option<(String, Run)>, duration: u64) {
        let (label, run) = match action { Some((n, f)) => (n, Some(f)), None => (String::new(), None) };
        *self.notice.borrow_mut() = run;
        self.f.set_notice(Notice { caption: t.into(), action: label.into() });
        self.f.set_notice_open(true);
        self.notice_timer.start(TimerMode::SingleShot, Duration::from_secs(duration), || with(|a| a.f.set_notice_open(false)));
    }
    pub fn ask(&self, heading: &str, explain: &str, yes: &str, red_one: bool, run: impl FnOnce(&Rc<App>) + 'static) {
        *self.question.borrow_mut() = Some(Box::new(run));
        self.f.set_question(heading.into()); self.f.set_question_text(explain.into()); self.f.set_question_yes(yes.into()); self.f.set_question_danger(red_one); self.f.set_question_open(true);
    }
    pub fn open_menu(&self, x: f32, y: f32, entries: Vec<PopupEntry>, chosen: impl FnOnce(&Rc<App>, &str) + 'static) {
        if entries.is_empty() { return }
        *self.menu.borrow_mut() = Some(Box::new(chosen));
        self.f.set_menu(model(entries)); self.f.set_menu_x(x); self.f.set_menu_y(y); self.f.set_menu_is_open(true);
    }

    // ---- look ----
    /// For what is drawn inside a page: bottom, caption, muted, border, accent, full, danger, veil.
    pub fn tints(&self) -> [slint::Color; 8] { let c = self.f.global::<C>(); [c.get_surface(), c.get_caption(), c.get_muted(), c.get_border(), c.get_accent(), c.get_full(), c.get_danger(), c.get_veil()] }
    pub fn theme(&self) -> &'static themes::Theme { let s = self.f.get_pc_dark(); themes::theme(&self.store.load().theme, s) }
    /// How the window is laid out: chosen on this computer.
    pub fn arrange(&self) {
        let i = self.store.load();
        self.f.set_preview_lines(i.preview_lines as i32); self.f.set_two_chosen(i.two_columns); self.f.set_menu_width(i.menu_width); self.f.set_list_width(i.list_width);
        self.scale.set(i.interface as f32 / 100.0);
    }
    /// Icons, spaces and texts together: on top of what the screen asks for.
    fn follow_scale(&self) {
        use slint::winit_030::WinitWindowAccessor;
        let w = self.f.window();
        if let Some(k) = w.with_winit_window(|w| w.scale_factor() as f32) { scale_window(w, k * self.scale.get()) }
    }
    /// The colour of buttons and links, for this account everywhere: it takes the place of the one of Windows.
    pub fn choose_tint(self: &Rc<Self>, n: usize, then: impl FnOnce(&Rc<App>) + Send + 'static) {
        let Some(t) = themes::TINTS.get(n) else { return };
        self.store.change(|i| i.pc_tint = false); self.colors(); self.set_preference("accent", t.0.into(), then)
    }
    fn draw_tints(&self) {
        let i = self.store.load();
        self.f.set_tints(model(themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect::<Vec<Color>>()));
        self.f.set_tint_names(model(themes::TINTS.iter().map(|t| themes::tint_label(t.0).into()).collect::<Vec<SharedString>>()));
        self.f.set_tint(themes::TINTS.iter().position(|t| i.tint == t.0 && !i.pc_tint).map_or(-1, |n| n as i32));
    }
    pub fn colors(&self) { self.draw_tints(); let i = self.store.load(); self.pc_tint.set(i.pc_tint.then(themes::pc_accent).flatten()); self.dress(&self.f.global::<C>()); crate::popups::colors(self); self.bar(); self.draw_folders(); if self.opened.borrow().is_some() { self.draw_text() } }
    /// Every window has colours of its own: they are all given the same ones.
    pub fn dress(&self, c: &C<'_>) { let t = self.theme(); t.apply(c, self.pc_tint.get().map_or_else(|| t.accent(&self.store.load().tint), |c| t.accent_from(c))) }
    /// What the user chose in Posta, on any device, applies here too.
    fn follow(self: &Rc<Self>) {
        let (theme, tint, l) = { let p = self.p.borrow(); let s = |k: &str| p.preference(k).as_str().map(String::from); (s("theme").unwrap_or("system".into()), s("accent").unwrap_or("blue".into()), s("language")) };
        let i = self.store.load();
        if (&i.theme, &i.tint, &i.language) == (&theme, &tint, &l) { return }
        self.store.change(|i| { i.theme = theme; i.tint = tint; i.language = l.clone() });
        if language::uses(l.as_deref()) { let t = self.f.global::<T>(); t.set_language(t.get_language() + 1); self.draw(); crate::more::reload(self) }
        self.colors();
    }

    // ---- signing in ----
    pub fn begin(self: &Rc<Self>) {
        let i = self.store.load();
        if i.url().is_none() { self.f.set_screen("collega".into()); return }
        if self.store.sign_in().is_none() { self.f.set_screen("accesso".into()); return }
        self.f.set_screen("posta".into());
        self.f.invoke_focus_list();
        self.from_disk();
        self.io();
        self.load(true, false);
    }
    /// As it was last time, while the server answers.
    fn from_disk(self: &Rc<Self>) {
        let l = |k: &str| self.stash.load(k, 30 * stash::DAY).and_then(|b| serde_json::from_slice::<Value>(&b).ok());
        if let Some(v) = l("io") { self.p.borrow_mut().io = v; self.follow() }
        if let Some(v) = l("caselle") { self.put_mailboxes(&v) }
        if let Some(v) = l("cartelle") { self.put_folders(&v) }
    }
    fn gone_out(self: &Rc<Self>) {
        if self.f.get_screen() != "posta" { return }
        self.empty_out();
        self.f.set_screen("accesso".into());
    }
    pub fn empty_out(self: &Rc<Self>) { crate::composer::let_go(self); crate::more::close(self); RESUMED.set(false); self.stash.empty_out(); self.copy.forget(); *self.p.borrow_mut() = Mail::default(); self.close_reading(); self.photo.borrow_mut().clear(); self.photo_bytes.borrow_mut().clear(); self.model.set_vec(vec![]); self.folders_shown.set_vec(vec![]); }
    fn io(self: &Rc<Self>) {
        let api = self.api.clone();
        let s = self.stash.clone();
        self.run(async move { let g = s.round(); let v = api.load("api/me").await?; s.write_down("io", v.to_string().as_bytes(), g); Ok(v) }, |a, r| match r {
            Ok(v) => { a.f.set_user_name(v["name"].as_str().unwrap_or("").into()); a.p.borrow_mut().io = v; a.follow(); a.folders() }
            Err(e) => if !(e.unreachable() && a.copy.on()) { a.mistake(&e) },
        });
    }
    pub fn folders(self: &Rc<Self>) {
        let (api, s) = (self.api.clone(), self.stash.clone());
        self.run(async move { let g = s.round(); let (c, f) = tokio::try_join!(api.load("api/accounts"), api.load("api/folders"))?; s.write_down("caselle", c.to_string().as_bytes(), g); s.write_down("cartelle", f.to_string().as_bytes(), g); Ok((c, f)) }, |a, r| if let Ok((c, f)) = r { a.put_mailboxes(&c); a.put_folders(&f); a.draw(); offline::collect(a, false); if !RESUMED.replace(true) { crate::composer::resume(a) } });
        for (via, which) in [("api/outbox", 0), ("api/topics", 1), ("api/starred/unread", 2), ("api/searches", 3)] {
            let api = self.api.clone();
            self.run(async move { api.load(via).await }, move |a, r| if let Ok(v) = r {
                { let mut p = a.p.borrow_mut(); let l = |v: &Value| v.as_array().cloned().unwrap_or_default();
                  match which { 0 => p.outbox = l(&v), 1 => p.topics = if v["on"] == true { l(&v["topics"]) } else { vec![] }, 2 => p.stars = v["unread"].as_i64().unwrap_or(0), _ => p.lookups = l(&v).iter().filter_map(|x| x.as_str().map(Into::into)).collect() } }
                if which < 3 { a.draw_folders() }
            });
        }
    }
    fn put_mailboxes(&self, v: &Value) {
        let mut l: Vec<state::Mailbox> = serde_json::from_value(v.clone()).unwrap_or_default();
        let mut p = self.p.borrow_mut();
        for c in &mut l { if let Some(x) = p.mailboxes.iter_mut().find(|x| x.id == c.id) { c.folders = std::mem::take(&mut x.folders) } }
        let known = crate::providers::all(&[]);
        for c in &mut l { c.logo = crate::mailboxes::logo(&known, c).into() }
        p.mailboxes = l;
    }
    fn put_folders(&self, v: &Value) {
        { let mut p = self.p.borrow_mut();
          for x in v.as_array().into_iter().flatten() { if let Some(c) = p.mailboxes.iter_mut().find(|c| x["accountId"] == c.id) { c.folders = serde_json::from_value(x["folders"].clone()).unwrap_or_default(); c.error = x["error"].as_str().map(Into::into) } } }
        self.draw_folders();
    }
    fn draw_folders(&self) {
        let p = self.p.borrow();
        let (d, many) = (&p.place, p.mailboxes.len() > 1);
        let entry = |glyph: &str, label: String, number: i64, mailbox: &str, mail_folder: &str| FolderEntry { variant: "posta".into(), id: mailbox.into(), mail_folder: mail_folder.into(), glyph: glyph.into(), label: label.into(), number: number as i32, chosen: d.mailbox.as_deref().unwrap_or("") == mailbox && d.mail_folder == mail_folder, opened: true, ..Default::default() };
        let mut common = vec![];
        if many { common.push(entry("i_all", tr!("Tutte le caselle"), p.unread_count(), "", "INBOX")) }
        if !p.mailboxes.is_empty() { common.push(entry(if p.stars > 0 { "i_star_full" } else { "i_star" }, tr!("Contrassegnate"), p.stars, "", state::STARS)) }
        if many {
            common.push(entry("i_send", tr!("Tutti gli inviati"), 0, "", state::SENT)); common.push(entry("i_drafts", tr!("Tutte le bozze"), 0, "", state::DRAFTS));
            common.push(entry("i_spam", tr!("Tutto lo spam"), p.mailboxes.iter().filter_map(|c| c.for_usage("junk")).map(|f| f.unread_count()).sum(), "", state::SPAM)); common.push(entry("i_delete", tr!("Tutto il cestino"), 0, "", state::TRASH));
        }
        let other = |glyph: &str, label: String, variant: &str| FolderEntry { variant: variant.into(), glyph: glyph.into(), label: label.into(), opened: true, ..Default::default() };
        common.push(other("i_calendar", tr!("Calendario"), "calendario"));
        if !p.mailboxes.is_empty() { common.push(other("i_subscriptions", tr!("Iscrizioni"), "iscrizioni")); common.push(other("i_pixel", tr!("Pixel di lettura"), "pixel")) }
        if !p.outbox.is_empty() { common.push(FolderEntry { number: p.outbox.len() as i32, red: p.outbox.iter().any(|x| x["state"] == "failed"), ..other("i_clock", tr!("Posta in uscita"), "uscita") }) }
        let shut = self.shut.borrow();
        let heading = |id: &str, glyph: &str, label: &str, number: i64, opened: bool| FolderEntry { variant: "titolo".into(), id: id.into(), glyph: glyph.into(), label: label.into(), number: number as i32, opened, ..Default::default() };
        let mut boxes = vec![];
        // Every mailbox in a card of its own colour; the rest in cards without one.
        let card = |mut l: Vec<FolderEntry>, tint: Color| {
            let last = l.len() - 1;
            for (n, x) in l.iter_mut().enumerate() { x.tint = tint; x.card = if last == 0 { 1 } else if n == 0 { 2 } else if n == last { 4 } else { 3 } }
            l
        };
        for c in &p.mailboxes {
            let opened = *shut.get(&c.id).unwrap_or(&(!many || d.mailbox.as_ref() == Some(&c.id)));
            let mut l = vec![heading(&c.id, &c.logo, c.view(), c.for_usage("inbox").map_or(0, |f| f.unread_count()), opened)];
            if let Some(e) = &c.error { l.push(FolderEntry { variant: "errore".into(), id: c.id.as_str().into(), label: e.into(), ..Default::default() }) }
            if opened { for f in c.sorted() { l.push(FolderEntry { indent: if f.usage().is_empty() { f.inner() as i32 } else { 0 }, ..entry(icon_usage(f.usage()), f.label(), f.unread_count(), &c.id, &f.path) }) } }
            boxes.append(&mut card(l, themes::from_text(&c.color)));
        }
        // Next to the shared entries, wherever they are: they are about every mailbox too.
        let mut topics = vec![];
        let themes_shown: Vec<&Value> = p.topics.iter().filter(|t| t["hidden"] != true).collect();
        if !themes_shown.is_empty() {
            let opened = *shut.get(state::TOPIC).unwrap_or(&true);
            let mut l = vec![heading(state::TOPIC, "i_categories", &tr!("Categorie"), 0, opened)];
            if opened { for t in themes_shown { l.push(entry(state::topic_icon(t["id"].as_str().unwrap_or("")), t["name"].as_str().unwrap_or("").into(), t["unread"].as_i64().unwrap_or(0), "", &format!("{}{}", state::TOPIC, t["id"].as_str().unwrap_or("")))) } }
            topics = card(l, Color::default());
        }
        drop(shut);
        if !common.is_empty() { common = card(common, Color::default()) }
        let below = self.store.load().menu_below;
        let l: Vec<FolderEntry> = if below { boxes.into_iter().chain(topics).chain(common).collect() } else { common.into_iter().chain(topics).chain(boxes).collect() };
        if motion::sync(&self.folders_shown, l, 60) { motion::settle(&self.folders_shown) }
        let n = p.unread_count();
        self.f.set_heading(self.list_name(&p).into());
        self.f.set_many(many && d.mailbox.is_none());
        crate::tray::number(n);
    }
    fn list_name(&self, p: &Mail) -> String {
        let d = &p.place;
        if let Some(c) = d.mailbox.as_ref().and_then(|c| p.mailboxes.iter().find(|x| x.id == *c)) { return c.folders.iter().find(|f| f.path == d.mail_folder).map_or_else(|| c.view().into(), |f| f.label()) }
        match d.mail_folder.as_str() { state::STARS => tr!("Contrassegnate"), state::SENT => tr!("Tutti gli inviati"), state::SPAM => tr!("Tutto lo spam"), state::DRAFTS => tr!("Tutte le bozze"), state::TRASH => tr!("Tutto il cestino"),
            c => match c.strip_prefix(state::TOPIC) { Some(id) => p.topics.iter().find(|t| t["id"] == id).and_then(|t| t["name"].as_str()).unwrap_or("").into(), None => tr!("Posta in arrivo") } }
    }

    // ---- list ----
    pub fn go(self: &Rc<Self>, d: Where) {
        self.p.borrow_mut().go(d);
        self.marked.borrow_mut().clear();
        self.upload.set(false); self.to_reload.set(false);
        self.model.set_vec(vec![]);
        self.draw();
        self.load(true, false);
    }
    /// The first page: from the disk, then what the server remembers (`svelta`), then the real one.
    pub fn load(self: &Rc<Self>, quick: bool, fresh: bool) {
        if self.upload.get() { self.to_reload.set(true); return }
        self.upload.set(true);
        let (d, round, placeholder) = { let p = self.p.borrow(); (p.place.clone(), p.round, p.mails.is_empty()) };
        self.f.set_upload(placeholder || fresh);
        let key = format!("elenco {}", d.asked(None, false, false, true));
        if placeholder && let Some(p) = self.stash.load(&key, 7 * stash::DAY).and_then(|b| serde_json::from_slice::<state::Page>(&b).ok()) { self.arrives(&d, round, state::Page { stale: true, ..p }) }
        let (api, s, copy, uses) = (self.api.clone(), self.stash.clone(), self.copy.clone(), offline::uses(&self.p.borrow()));
        let (via, real) = (d.asked(None, quick, fresh, !placeholder), d.asked(None, false, false, false));
        self.rt.spawn(async move {
            let mut r = copy.list(&d, &uses, None, page(&api, &via)).await;
            let soon = !copy.away() && matches!(&r, Ok(p) if p.stale);
            if soon { let (d2, p) = (d.clone(), r.as_ref().ok().cloned().unwrap_or_default()); then(move |a| a.arrives(&d2, round, p)); r = copy.list(&d, &uses, None, page(&api, &real)).await }
            let away = copy.on() && copy.away() && r.is_ok();
            if let Ok(p) = &r && !p.stale && !away && let Ok(b) = serde_json::to_vec(p) { s.write_down(&key, &b, s.round()) }
            then(move |a| {
                if a.p.borrow().place != d { return }
                a.upload.set(false); a.f.set_upload(false);
                a.f.set_away(if away { offline::told(&a.copy).into() } else { "".into() });
                match r { Ok(p) => { let lacking = !p.pending.is_empty() && !d.search.is_empty(); if let Some(e) = p.errors.first().and_then(|e| e["error"].as_str()) { a.of(e) } a.arrives(&d, round, p); if lacking { a.again() } }
                    Err(Error::GoneOut) => a.gone_out(), Err(e) => { a.p.borrow_mut().arrival = true; a.draw(); a.notify(&e.explain(), Some((tr!("Riprova"), Box::new(|a| a.load(false, false))))) } }
                if a.to_reload.replace(false) { a.load(false, false) }
            });
        });
    }
    fn arrives(self: &Rc<Self>, d: &Where, round: u64, x: state::Page) {
        { let mut p = self.p.borrow_mut(); if p.place != *d { return } if p.round != round { drop(p); self.to_reload.set(true); return } p.first_page(x) }
        self.draw();
    }
    fn again(self: &Rc<Self>) {
        if self.upload.get() { return }
        let (d, c) = { let p = self.p.borrow(); let Some(c) = p.caret.clone() else { return }; (p.place.clone(), c) };
        self.upload.set(true); self.f.set_upload(true);
        let (api, via, copy, uses) = (self.api.clone(), d.asked(Some(&c), false, false, false), self.copy.clone(), offline::uses(&self.p.borrow()));
        let d2 = d.clone();
        self.run(async move { copy.list(&d2, &uses, Some(&c), page(&api, &via)).await }, move |a, r| {
            if a.p.borrow().place != d { return }
            a.upload.set(false); a.f.set_upload(false);
            match r { Ok(p) => { let lacking = !p.pending.is_empty(); a.p.borrow_mut().other_page(p); a.draw(); if lacking || a.rows.borrow().len() < 15 { a.again() } } Err(e) => a.mistake(&e) }
            if a.to_reload.replace(false) { a.load(false, false) }
        });
    }
    pub fn draw(self: &Rc<Self>) {
        let (rows, groups) = { let p = self.p.borrow(); if p.smart() { smart::divide(p.rows(), &p.keep) } else { (p.rows(), vec![]) } };
        let (new_ones, photo) = {
            let (p, marked, opened) = (self.p.borrow(), self.marked.borrow(), self.opened.borrow());
            let now = chrono::Local::now();
            let my_ones = matches!(p.place.usage(&p), "sent" | "drafts");
            let with_photo = p.preference("contactPhotos") != false;
            let mut photo = vec![];
            let l: Vec<ListRow> = rows.iter().enumerate().map(|(n, r)| {
                let group = groups.iter().position(|g| g.0 == n);
                let m = &r.lead;
                let who = if my_ones { m.to.first() } else { r.thread.last().and_then(|m| m.from.first()).or(m.from.first()) };
                let (addr, view) = who.map_or(("", String::new()), |c| (c.address.as_str(), c.view().to_string()));
                let label = if my_ones { let a = m.to.iter().map(|x| x.view()).collect::<Vec<_>>().join(", "); tr!("A: {0}", if a.is_empty() { tr!("(nessun destinatario)") } else { a }) } else { let x = attendees(&r.thread, |i| p.own(i)); if x.is_empty() { tr!("(mittente sconosciuto)") } else { x } };
                let picture = if with_photo { who.and_then(|c| self.photo_of(c, &mut photo)) } else { None };
                ListRow { key: row_key(r).into(), who: label.into(), subject_line: if m.subject.trim().is_empty() { tr!("(senza oggetto)").into() } else { caption(&m.subject) }, preview: caption(&m.snippet),
                    data: dates::short(m.snoozed_until.as_deref().and_then(dates::instant).or_else(|| dates::instant(&m.date)).unwrap_or(m.arrived), now).into(), how_many: r.thread.len() as i32, is_read: r.is_read(), star: r.star(), answer: r.answer(), attachments: r.attachments(), draft: m.draft, suspicious: m.spam.as_ref().is_some_and(|s| !s.is_empty()),
                    initials: themes::initials(&view).into(), tint: themes::tint_of(addr), photo: picture.unwrap_or_default(), mailbox: p.mailboxes.iter().find(|c| c.id == m.mail_ref.account_id).map_or(NOTHING, |c| themes::from_text(&c.color)), chosen: opened.as_ref().is_some_and(|a| r.has(&a.lead.mail_ref)), marked_one: marked.contains(&m.mail_ref),
                    group: group.map_or("", |g| groups[g].1).into(), group_label: group.map(|g| smart::label(groups[g].1)).unwrap_or_default().into(), group_count: group.map_or(0, |g| groups.get(g + 1).map_or(rows.len(), |x| x.0) - groups[g].0) as i32, fresh: false, leaving: false }
            }).collect();
            let placeholder = if !p.arrival { String::new() } else if !p.place.search.is_empty() { tr!("Nessun messaggio trovato") } else if p.place.unread_only { tr!("Hai letto tutto") } else { tr!("Nessun messaggio") };
            self.f.set_placeholder(placeholder.into()); self.f.set_others(p.caret.is_some()); self.f.set_unread_only(p.place.unread_only); self.f.set_marked(marked.len() as i32);
            (l, photo)
        };
        *self.rows.borrow_mut() = rows; *self.groups.borrow_mut() = groups;
        if motion::sync(&self.model, new_ones, 5) { motion::settle(&self.model) }
        self.draw_folders();
        for (e, v) in photo { self.ask_photos(e, v) }
    }
    /// The picture if it's here; otherwise it goes among those to ask for.
    fn photo_of(&self, c: &Person, asked_ones: &mut Vec<(String, Option<String>)>) -> Option<Image> {
        if c.address.is_empty() || c.photo.as_deref() == Some("") { return None }
        let k = format!("{} {}", c.address.to_lowercase(), c.photo.as_deref().unwrap_or(""));
        if let Some(x) = self.photo.borrow().get(&k) { return x.clone() }
        self.photo.borrow_mut().insert(k, None);
        asked_ones.push((c.address.clone(), c.photo.clone()));
        None
    }
    fn ask_photos(&self, addr: String, version: Option<String>) {
        let (api, s, gates) = (self.api.clone(), self.stash.clone(), self.gates.clone());
        self.rt.spawn(async move {
            let k = format!("{} {}", addr.to_lowercase(), version.as_deref().unwrap_or(""));
            // Without a version one can't know whether it's still the same one.
            let holds = if version.is_some() { 30 * stash::DAY } else { stash::DAY };
            let label = format!("foto {k}");
            let b = match s.load(&label, holds) { Some(b) => b, None => {
                let Ok(_p) = gates.acquire().await else { return };
                let g = s.round();
                let Ok(b) = api.byte(&format!("api/avatar?email={}{}", q(&addr), version.map(|v| format!("&v={}", q(&v))).unwrap_or_default())).await else { return };
                s.write_down(&label, &b, g); b
            } };
            then(move |a| { let Ok(i) = Image::load_from_data(&b, None) else { return }; a.keep_photo(&k, b); a.photo.borrow_mut().insert(k, Some(i.clone())); a.put_photo(&addr.to_lowercase(), i) });
        });
    }
    fn keep_photo(&self, k: &str, b: Vec<u8>) {
        let mut l = self.photo_bytes.borrow_mut();
        // Small, but not without end: past a few hundred senders it starts again.
        if l.len() >= PHOTOS_KEPT { l.clear() }
        l.insert(k.into(), b);
    }
    /// From memory, or else from the disk, and then kept.
    fn photo_bytes(&self, k: &str) -> Option<Vec<u8>> {
        if let Some(b) = self.photo_bytes.borrow().get(k) { return Some(b.clone()) }
        let b = self.stash.load(&format!("foto {k}"), 30 * stash::DAY)?;
        self.keep_photo(k, b.clone());
        Some(b)
    }
    /// Only the rows of that sender are drawn again.
    fn put_photo(&self, addr: &str, i: Image) {
        let p = self.p.borrow();
        let my_ones = matches!(p.place.usage(&p), "sent" | "drafts");
        for r in self.rows.borrow().iter() {
            let who = if my_ones { r.lead.to.first() } else { r.thread.last().and_then(|m| m.from.first()) };
            if who.is_some_and(|c| c.address.eq_ignore_ascii_case(addr)) && let Some((n, x)) = self.model.iter().enumerate().find(|x| x.1.key == row_key(r).as_str()) { self.model.set_row_data(n, ListRow { photo: i.clone(), ..x }) }
        }
        let thread = self.f.get_thread();
        if let Some(r) = self.opened.borrow().as_ref() { for (n, m) in r.thread.iter().enumerate() { if m.from.first().is_some_and(|c| c.address.eq_ignore_ascii_case(addr)) && let Some(x) = thread.row_data(n) { thread.set_row_data(n, ThreadEntry { photo: i.clone(), ..x }) } } }
    }

    // ---- actions ----
    /// From the place on the screen, where the rows on their way out still count.
    pub fn row(&self, n: i32) -> Option<Row> { let k = self.model.row_data(n as usize)?.key; self.rows.borrow().iter().find(|r| k == row_key(r).as_str()).cloned() }
    fn group_rows(&self, id: &str) -> Vec<Row> { let (g, l) = (self.groups.borrow(), self.rows.borrow()); let Some(n) = g.iter().position(|x| x.1 == id) else { return vec![] }; l[g[n].0..g.get(n + 1).map_or(l.len(), |x| x.0)].to_vec() }
    fn choices(&self) -> Vec<Row> { let s = self.marked.borrow(); self.rows.borrow().iter().filter(|r| s.contains(&r.lead.mail_ref)).cloned().collect() }
    /// It shows at once; if the server says no, everything goes back.
    pub fn act(self: &Rc<Self>, mail_ref: Vec<MailRef>, action: Value, said: Option<String>) {
        if mail_ref.is_empty() { return }
        let before = self.p.borrow_mut().at_once(&mail_ref, &action);
        let via = !matches!(action["type"].as_str(), Some("seen" | "flagged"));
        if via { self.marked.borrow_mut().retain(|r| !mail_ref.contains(r)); if self.opened.borrow().as_ref().is_some_and(|r| r.members.iter().any(|m| mail_ref.contains(&m.mail_ref))) { self.after_open() } }
        else { self.follow_open() }
        self.draw();
        let (api, body) = (self.api.clone(), state::action_body(&mail_ref, &action));
        let before = OnlyHere(before);
        let (copy, refs, done) = (self.copy.clone(), mail_ref.clone(), action.clone());
        self.run(async move { let v = api.submit("POST", "api/messages/actions", body).await?; copy.acted(&refs, &done); Ok(v) }, move |a, r| { let before = before; match r {
            Ok(v) => { if let Some(d) = said { let u = v["undo"].as_array().cloned().unwrap_or_default(); a.notify(&d, (!u.is_empty()).then(|| (tr!("Annulla§disfa"), Box::new(move |a: &Rc<App>| a.cancel(u)) as Run))) } a.folders() }
            Err(e) => { a.p.borrow_mut().come_back(before.0); a.follow_open(); a.draw(); a.mistake(&e) }
        } });
    }
    /// Done, and it can be undone.
    pub fn done_with_undo(self: &Rc<Self>, t: &str, undo: Vec<Value>) { self.notify(t, (!undo.is_empty()).then(|| (tr!("Annulla§disfa"), Box::new(move |a: &Rc<App>| a.cancel(undo)) as Run))) }
    fn cancel(self: &Rc<Self>, l: Vec<Value>) {
        let api = self.api.clone();
        self.run(async move {
            for u in l { let mail_ref: Vec<MailRef> = u["uids"].as_array().into_iter().flatten().filter_map(|n| Some(MailRef { account_id: u["accountId"].as_str()?.into(), folder: u["folder"].as_str()?.into(), uid: n.as_i64()?, uid_validity: u["uidValidity"].as_str()?.into() })).collect(); api.submit("POST", "api/messages/actions", state::action_body(&mail_ref, &json!({"type": "move", "destination": u["restoreTo"]}))).await?; }
            Ok(())
        }, |a, r| { if let Err(e) = r { a.mistake(&e) } a.p.borrow_mut().round += 1; a.load(false, false); a.folders() });
    }
    pub fn mark_read(self: &Rc<Self>, l: &[Row], yes: bool) { self.act(state::to_mark(l, yes), json!({"type": "seen", "value": yes}), None) }
    fn stars(self: &Rc<Self>, l: &[Row], yes: bool) { self.act(state::to_star(l, yes), json!({"type": "flagged", "value": yes}), None) }
    fn archive(self: &Rc<Self>, l: &[Row]) { self.act(state::all(l), json!({"type": "archive"}), Some(tr!("Archiviato"))) }
    fn delete(self: &Rc<Self>, l: Vec<Row>) {
        let forever = { let p = self.p.borrow(); l.iter().any(|r| p.usage(&r.lead.mail_ref.account_id, &r.lead.mail_ref.folder) == "trash") };
        let via = move |a: &Rc<App>| a.act(state::all(&l), json!({"type": "delete"}), Some(tr!("Eliminato")));
        if forever { self.ask(&tr!("Eliminare per sempre?"), &tr!("Il messaggio non si potrà più recuperare."), &tr!("Elimina"), true, via) } else { via(self) }
    }
    fn move_into(self: &Rc<Self>, l: &[Row], mail_folder: &str, label: &str) { self.act(state::all(l), json!({"type": "move", "destination": mail_folder}), Some(tr!("Spostato in {0}", label))) }
    fn for_usage(self: &Rc<Self>, l: &[Row], usage: &str) {
        for r in l { let f = self.p.borrow().mailboxes.iter().find(|c| c.id == r.lead.mail_ref.account_id).and_then(|c| c.for_usage(usage)).map(|f| (f.path.clone(), f.label())); match f { Some((c, n)) => self.move_into(std::slice::from_ref(r), &c, &n), None => self.of(&tr!("Questa casella non ha una cartella Spam.")) } }
    }
    fn move_menu(self: &Rc<Self>, l: Vec<Row>, x: f32, y: f32) {
        let Some(first) = l.first().map(|r| r.lead.mail_ref.clone()) else { return };
        if l.iter().any(|r| r.lead.mail_ref.account_id != first.account_id) { return self.of(&tr!("Scegli messaggi della stessa casella")) }
        let entries: Vec<PopupEntry> = self.p.borrow().mailboxes.iter().find(|c| c.id == first.account_id).map(|c| c.sorted().iter().filter(|f| f.path != first.folder && f.usage() != "snoozed").map(|f| entry(&f.path, icon_usage(f.usage()), f.label())).collect()).unwrap_or_default();
        self.open_menu(x, y, entries, move |a, id| { let n = a.p.borrow().mailboxes.iter().find(|c| c.id == first.account_id).and_then(|c| c.folders.iter().find(|f| f.path == id)).map(|f| f.label()).unwrap_or_default(); a.move_into(&l, id, &n) });
    }
    fn snooze_menu(self: &Rc<Self>, l: Vec<Row>, x: f32, y: f32) {
        let entries = dates::redirects(chrono::Local::now()).into_iter().map(|(n, t)| PopupEntry { hint: dates::come_back(t).into(), ..entry(&t.to_string(), "i_alarm", n) }).collect();
        self.open_menu(x, y, entries, move |a, id| if let Ok(t) = id.parse::<i64>() { a.act(state::all(&l), json!({"type": "snooze", "until": dates::iso(t)}), Some(tr!("Posticipato a {0}", dates::come_back(t)))) });
    }
    fn message_entries(&self, r: &Row, read: bool) -> Vec<PopupEntry> {
        let usage = self.p.borrow().usage(&r.lead.mail_ref.account_id, &r.lead.mail_ref.folder).to_string();
        let my_ones = matches!(usage.as_str(), "sent" | "drafts");
        let mut v = vec![];
        if !read { v.push(entry("rispondi", "i_reply", tr!("Rispondi"))); v.push(entry("tutti", "i_reply_all", tr!("Rispondi a tutti"))); v.push(entry("inoltra", "i_forward", tr!("Inoltra"))) }
        v.push(if r.is_read() { entry("nonletto", "i_unread", tr!("Segna da leggere")) } else { entry("letto", "i_read", tr!("Segna letto")) });
        v.push(if r.star() { PopupEntry { tint: self.f.global::<C>().get_star(), ..entry("nostella", "i_star_full", tr!("Togli il contrassegno")) } } else { entry("stella", "i_star", tr!("Contrassegna")) });
        if usage != "archive" { v.push(entry("archivia", "i_archive", tr!("Archivia"))) }
        v.push(if usage == "snoozed" { entry("riporta", "i_inbox", tr!("Riporta ora")) } else { entry("posticipa", "i_alarm", tr!("Posticipa")) });
        v.push(entry("sposta", "i_move", tr!("Sposta in…")));
        if !my_ones { v.push(entry("gruppo", "i_group", tr!("Gruppo del mittente"))); if !self.p.borrow().topics.is_empty() { v.push(entry("categoria", "i_categories", tr!("Categoria"))) } v.push(if usage == "junk" { entry("nospam", "i_shield", tr!("Non è spam")) } else { entry("spam", "i_spam", tr!("È spam")) }) }
        if read {
            v.push(entry("appuntamento", "i_calendar_add", tr!("Crea appuntamento")));
            v.push(entry("stampa", "i_print", tr!("Stampa")));
            v.push(entry("esporta", "i_pdf", tr!("Esporta in PDF")));
        }
        v.push(PopupEntry { red: true, ..entry("elimina", "i_delete", tr!("Elimina")) });
        v
    }
    fn row_menu(self: &Rc<Self>, r: Row, x: f32, y: f32) { let v = self.message_entries(&r, false); self.open_menu(x, y, v, move |a, id| a.command(id, vec![r], x, y)) }
    /// For the open message, from its header or from the keyboard.
    pub fn open_command(self: &Rc<Self>, id: &str, x: f32, y: f32) {
        let Some(r) = self.opened.borrow().clone() else { return };
        match id {
            "altro" => { let v = self.message_entries(&r, true); self.open_menu(x, y, v, move |a, id| a.open_command(id, x, y)) }
            "chiudi" => { self.close_reading(); self.draw() }
            "controlla" => {
                // Shown already: it closes.
                let shown = { let mut l = self.notes.borrow_mut(); let n = l.len(); l.retain(|n| n.id != "esito"); l.len() < n };
                if shown { self.renew_header(true) } else { self.check(true) }
            }
            "sfondo" => { self.other_way.set(!self.other_way.get()); self.draw_text() }
            // The header may have been drawn before the star changed.
            "stella" | "nostella" => self.command(if r.star() { "nostella" } else { "stella" }, vec![r], x, y),
            id => self.command(id, vec![r], x, y),
        }
    }
    /// As if one had clicked it: for the walk through the screens.
    #[cfg(debug_assertions)]
    pub fn try_header(self: &Rc<Self>, c: &str) { self.header_command(&format!("posta:{}/{c}", self.word)) }
    /// A link of the header, see `header.rs`.
    pub fn header_command(self: &Rc<Self>, u: &str) {
        let Some(c) = header::command(u, &self.word) else { return };
        // The keyboard comes back here.
        self.page.pressed();
        let mut p = c.split('/');
        let (what_is, which, how) = (p.next().unwrap_or(""), p.next().unwrap_or(""), p.next().unwrap_or(""));
        match (what_is, which.parse::<i32>()) {
            ("show", Ok(n)) => self.show(n, None),
            ("file", Ok(n)) if n >= 0 => self.attachment(n as usize, how),
            ("fattura", _) => self.close_invoice(),
            ("invito", Ok(n)) if n >= 0 => crate::invites::tap(self, n as usize, how),
            ("indirizzo", Ok(n)) if n >= 0 => {
                let address = self.read.borrow().as_ref().and_then(|d| addresses(d).into_iter().flat_map(|r| r.1).nth(n as usize)).map(|x| x.1);
                if let Some(t) = address { self.f.invoke_copy(t.into()); self.of(&tr!("Copiato")) }
            }
            ("note", _) => self.hint(which, how == "1"),
            ("pixel", _) => self.pixel(which),
            ("colonne", _) => self.hide_list(!self.f.get_list_hidden()),
            ("back", _) => self.open_command("chiudi", 0.0, 0.0),
            _ => {
                self.open_command(what_is, self.f.get_mail_x() + self.f.get_mail_w() - 276.0, self.f.get_mail_y() + 58.0);
                // The menu closes, and it says what can be done now.
                if self.opened.borrow().is_some() && !matches!(what_is, "rispondi" | "tutti" | "inoltra" | "sfondo" | "controlla") { self.renew_header(!matches!(what_is, "stampa" | "esporta")) }
            }
        }
    }
    /// Who may know that their messages are opened.
    fn pixel(self: &Rc<Self>, which: &str) {
        let n = self.f.get_which();
        let d = self.read.borrow().clone().unwrap_or_default();
        let after = move |a: &Rc<App>, _: Value| { a.stash.empty_out(); a.show(n, None) };
        let who = match which { "sender" => &d["from"][0]["address"], "domain" => &d["senderDomain"]["domain"], "block" => &d["trackers"]["allowedBy"], _ => return self.show(n, Some("&remote=1&pixel=1")) };
        let Some(who) = who.as_str() else { return };
        if which == "block" { self.submit("DELETE", format!("api/pixel-allowed/{}", q(who)), Value::Null, after) } else { self.submit("POST", "api/pixel-allowed".into(), json!({"who": who}), after) }
    }
    pub fn command(self: &Rc<Self>, id: &str, l: Vec<Row>, x: f32, y: f32) {
        match id {
            "letto" => self.mark_read(&l, true), "nonletto" => self.mark_read(&l, false),
            "stella" => self.stars(&l, true), "nostella" => self.stars(&l, false),
            "archivia" => self.archive(&l), "elimina" => self.delete(l), "spam" => self.for_usage(&l, "junk"), "nospam" => self.for_usage(&l, "inbox"),
            "riporta" => self.act(state::all(&l), json!({"type": "unsnooze"}), Some(tr!("Riportato nella posta in arrivo"))),
            "posticipa" => self.snooze_menu(l, x, y), "sposta" => self.move_menu(l, x, y),
            "stampa" => self.page.print_out(),
            "esporta" => crate::export::message(self),
            "appuntamento" => if let Some(m) = self.current().or_else(|| l.first().map(|r| r.lead.mail_ref.clone())) { crate::calendar::from_message(self, &m) },
            "gruppo" => {
                let Some(who) = l.first().and_then(|r| r.thread.last()).and_then(|m| m.from.first()).map(|p| p.address.clone()) else { return };
                let now = l[0].lead.category.clone();
                let choice = |id: &str, i: &str, n: String| PopupEntry { tick: now == id, ..entry(id, i, n) };
                self.open_menu(x, y, vec![choice("person", "i_people", tr!("Persone")), choice("notification", "i_bell", tr!("Notifiche")), choice("newsletter", "i_newsletter", tr!("Newsletter")), choice("", "i_group", tr!("Decidi da solo"))], move |a, id| {
                    let k = if id.is_empty() { Value::Null } else { id.into() };
                    a.submit("POST", "api/categories".into(), json!({"address": who, "category": k}), |a, _| { a.of(&tr!("Fatto: vale anche per i prossimi messaggi.")); a.load(false, false) });
                });
            }
            "categoria" => {
                let mail_ref = state::all(&l);
                let now = l.first().and_then(|r| r.lead.topic.clone()).unwrap_or_default();
                let mut v: Vec<PopupEntry> = self.p.borrow().topics.iter().filter_map(|t| Some(PopupEntry { tick: t["id"] == now.as_str(), ..entry(t["id"].as_str()?, state::topic_icon(t["id"].as_str()?), t["name"].as_str()?.into()) })).collect();
                v.push(PopupEntry { tick: now.is_empty(), ..entry("", "i_close", tr!("Nessuna")) });
                self.open_menu(x, y, v, move |a, id| a.category(mail_ref, id.into(), false));
            }
            "rispondi" | "tutti" | "inoltra" => crate::composer::reply(self, id, &l[0]),
            _ => {}
        }
    }
    /// The server learns from the correction; with `mittente` it holds for everything they send.
    fn category(self: &Rc<Self>, mail_ref: Vec<MailRef>, id: String, sender: bool) {
        let v = json!({"messages": mail_ref, "topic": if id.is_empty() { Value::Null } else { id.as_str().into() }, "sender": sender});
        self.submit("POST", "api/topics/said".into(), v, move |a, _| {
            a.load(false, false); a.folders();
            if sender { return a.of(&tr!("Fatto: vale anche per i prossimi messaggi.")) }
            a.notify(&tr!("Categoria cambiata"), Some((tr!("Sempre, da questo mittente"), Box::new(move |a: &Rc<App>| a.category(mail_ref, id, true)))));
        });
    }
    fn folder_menu(self: &Rc<Self>, v: FolderEntry, x: f32, y: f32) {
        if v.variant != "posta" && v.variant != "titolo" || v.id == state::TOPIC { return }
        let d = Where::of((!v.id.is_empty()).then_some(&v.id), if v.variant == "titolo" { "INBOX" } else { &v.mail_folder });
        self.open_menu(x, y, vec![entry("letto", "i_all_read", tr!("Segna tutto come letto"))], move |a, _| a.mark_all_read(d));
    }
    fn mark_all_read(self: &Rc<Self>, d: Where) {
        self.submit("POST", "api/folders/read".into(), json!({"accountId": d.mailbox, "folder": d.mail_folder}), |a, v| {
            a.p.borrow_mut().round += 1; a.load(false, false); a.folders();
            if v["pending"] == true { return a.of(&tr!("Segno tutto come letto: ti avviso quando ho finito")) }
            let mail_ref: Vec<MailRef> = v["marked"].as_array().into_iter().flatten().flat_map(|m| m["uids"].as_array().cloned().unwrap_or_default().into_iter().filter_map(|n| Some(MailRef { account_id: m["accountId"].as_str()?.into(), folder: m["folder"].as_str()?.into(), uid: n.as_i64()?, uid_validity: m["uidValidity"].as_str()?.into() })).collect::<Vec<_>>()).collect();
            if mail_ref.is_empty() { a.of(&tr!("Era già tutto letto")) } else { a.notify(&tr!("Segnati come letti: {0}", mail_ref.len()), Some((tr!("Annulla§disfa"), Box::new(move |a| for l in mail_ref.chunks(1000) { a.act(l.to_vec(), json!({"type": "seen", "value": false}), None) })))) }
        });
    }

    // ---- reading ----
    pub fn close_reading(&self) { *self.opened.borrow_mut() = None; *self.read.borrow_mut() = None; *self.invoice.borrow_mut() = None; self.invites.borrow_mut().clear(); self.outer.borrow_mut().clear(); self.notes.borrow_mut().clear(); self.f.set_opened(false) }
    /// The next one in its place, as when tidying up one after the other.
    fn after_open(self: &Rc<Self>) {
        let n = self.opened.borrow().as_ref().and_then(|a| self.rows.borrow().iter().position(|r| r.lead.mail_ref == a.lead.mail_ref));
        self.close_reading();
        self.move_step.set(None);
        // With two columns the list comes back in its place.
        if self.f.get_two() { return }
        let p = self.p.borrow().rows();
        let Some(r) = n.and_then(|n| p.get(n).or(p.last()).cloned()) else { return };
        self.open_row(r, false);
    }
    fn follow_open(&self) {
        let mut a = self.opened.borrow_mut();
        let Some(r) = a.as_mut() else { return };
        let p = self.p.borrow();
        for m in r.thread.iter_mut().chain(&mut r.members).chain([&mut r.lead]) { if let Some(x) = p.mails.iter().chain(&p.rest).find(|x| x.mail_ref == m.mail_ref) { *m = x.clone() } }
    }
    pub fn open_row(self: &Rc<Self>, r: Row, mark: bool) {
        if r.lead.draft { return crate::composer::draft(self, &r.lead.mail_ref) }
        // The same one again, already there or on its way: drawing it all again would only make it flicker. After an error it's asked again, and from a message attached to it one goes back to it.
        if self.opened.borrow().as_ref().is_some_and(|o| same_open(o, &r)) && self.f.get_reading_error().is_empty() && self.outer.borrow().is_empty() && (self.read.borrow().is_some() || self.f.get_reading()) { return }
        let n = r.thread.iter().position(|m| !m.seen).unwrap_or(r.thread.len() - 1);
        self.f.set_subject_line(if r.lead.subject.trim().is_empty() { tr!("(senza oggetto)").into() } else { caption(&r.lead.subject) });
        self.f.set_opened(true);
        let mut photo = vec![];
        { let p = self.p.borrow(); let now = chrono::Local::now();
          self.f.set_thread(model(r.thread.iter().map(|m| { let c = m.from.first().cloned().unwrap_or_default(); let a = m.to.iter().map(|x| if p.own(&x.address) { tr!("io") } else { x.view().to_string() }).collect::<Vec<_>>().join(", ");
              ThreadEntry { key: "".into(), who: if p.own(&c.address) { tr!("io").into() } else { caption(c.view()) }, a: tr!("a {0}", if a.is_empty() { tr!("(nascosti)") } else { a }).into(), data: dates::short(dates::instant(&m.date).unwrap_or(m.arrived), now).into(), preview: caption(&m.snippet), initials: themes::initials(c.view()).into(), tint: themes::tint_of(&c.address), photo: self.photo_of(&c, &mut photo).unwrap_or_default(), is_read: m.seen } }).collect())); }
        for (e, v) in photo { self.ask_photos(e, v) }
        let already = r.is_read();
        *self.opened.borrow_mut() = Some(r.clone());
        self.show(n as i32, None);
        if mark && !already && !(self.copy.on() && self.copy.away()) && self.p.borrow().preference("markReadOnOpen") != false { self.mark_read(&[r], true) } else { self.draw() }
    }
    fn read_key(&self, r: &MailRef) -> String { let p = self.p.borrow(); format!("m {} {} {} {}", state::asked_for(r), language::right_now(), p.preference("alwaysShowImages"), p.preference("blockTrackers")) }
    /// `modo`: "&remote=1" with the pictures; None: as the settings say.
    fn show(self: &Rc<Self>, n: i32, way: Option<&'static str>) {
        let Some(m) = self.opened.borrow().as_ref().and_then(|r| r.thread.get(n as usize).cloned()) else { return };
        self.f.set_which(n); self.f.set_reading(true); self.f.set_reading_error("".into()); self.notes.borrow_mut().clear();
        *self.read.borrow_mut() = None; *self.invoice.borrow_mut() = None; self.invites.borrow_mut().clear(); self.outer.borrow_mut().clear(); self.other_way.set(false);
        let copy = self.copy.clone();
        let (api, s, mail_ref, k) = (self.api.clone(), self.stash.clone(), m.mail_ref.clone(), (way.is_none() && state::keepable(&m)).then(|| self.read_key(&m.mail_ref)));
        let r2 = mail_ref.clone();
        self.run(async move {
            if let Some(v) = k.as_ref().and_then(|k| s.load(k, 30 * stash::DAY)).and_then(|b| serde_json::from_slice(&b).ok()) { return Ok(v) }
            let g = s.round();
            let via = format!("api/message?{}{}", state::asked_for(&mail_ref), way.unwrap_or(""));
            let mut v = copy.message(&mail_ref, api.load(&via)).await?;
            if v["_copy"] == true { return Ok(v) }
            embed(&api, &mail_ref, &mut v).await;
            if let Some(k) = k { s.write_down(&k, v.to_string().as_bytes(), g) }
            Ok(v)
        }, move |a, r| {
            // Meanwhile another one may have been opened.
            if a.current().is_none_or(|x| x != r2) { return }
            a.f.set_reading(false);
            match r { Ok(v) => { *a.read.borrow_mut() = Some(v); a.draw_reading(); a.check(false); crate::invites::load(a); if a.read.borrow().as_ref().is_some_and(|d| crate::attached::original(d).is_some()) { crate::attached::envelope(a) } } Err(Error::Server { expired: true, .. }) => a.f.set_reading_error(tr!("Il messaggio non è più qui.").into()), Err(e) => a.f.set_reading_error(e.explain().into()) }
        });
    }
    pub fn current(&self) -> Option<MailRef> { self.opened.borrow().as_ref().and_then(|r| r.thread.get(self.f.get_which() as usize)).map(|m| m.mail_ref.clone()) }
    pub fn draw_reading(&self) { let l = self.read.borrow().as_ref().map(|d| self.notes_for(d)).unwrap_or_default(); *self.notes.borrow_mut() = l; self.draw_text() }
    /// What there is to say, or to decide, about the message.
    fn notes_for(&self, d: &Value) -> Vec<header::Note> {
        let c = self.f.global::<C>();
        let mut notes = crate::attached::notes(self, d);
        let hint = |id: &str, i: &str, t: String, tint: Color, action: String, other: String| header::Note { id: id.into(), glyph: i.into(), caption: t, tint, action, other };
        if let Some(t) = d["snoozedUntil"].as_str().and_then(dates::instant) { notes.push(hint("riporta", "i_alarm", tr!("Posticipato: torna nella posta in arrivo {0}.", dates::come_back(t)), c.get_accent(), tr!("Riporta ora"), String::new())) }
        if let Some(s) = d["spam"].as_array().filter(|s| !s.is_empty()) { notes.push(hint("spam", "i_shield_warning", s.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "), c.get_notification(), tr!("È spam"), tr!("Non è spam"))) }
        if let Some(k) = d["code"].as_str() { notes.push(hint("codice", "i_key", tr!("Codice: {0}", k), c.get_accent(), tr!("Copia"), String::new())) }
        if d["remoteContentBlocked"].as_i64().unwrap_or(0) > 0 && d["remoteContentLoaded"] != true {
            let domain = if d["allowlistSkipped"].is_null() { d["senderDomain"]["display"].as_str() } else { None };
            notes.push(hint("immagini", "i_no_images", tr!("Immagini esterne bloccate"), c.get_muted(), tr!("Mostra"), domain.map(|x| tr!("Sempre da {0}", x)).unwrap_or_default()));
        }
        if d["unsubscribedAt"].is_string() { notes.push(hint("disdetto", "i_done", tr!("Disiscritto: può servire qualche giorno perché smettano."), c.get_successo(), String::new(), String::new())) }
        else if d["unsubscribing"] == true { notes.push(hint("disdetto", "i_newsletter", tr!("Un momento…"), c.get_newsletter(), String::new(), String::new())) }
        else if d["unsubscribe"].is_object() { notes.push(hint("disdici", "i_newsletter", if d["unsubscribeForged"] == true { tr!("È una newsletter, ma il mittente potrebbe essere falso. Disiscriviti solo se lo conosci.") } else { tr!("È una newsletter.") },
                c.get_newsletter(), if d["unsubscribe"]["kind"] == "pagina" { tr!("Disiscriviti sul sito") } else { tr!("Disiscriviti") }, tr!("Non è una newsletter"))) }
        notes
    }
    fn header(&self, d: &Value) -> header::Header {
        let (p, now) = (self.p.borrow(), chrono::Local::now());
        let opened = self.opened.borrow();
        let Some(r) = opened.as_ref() else { return Default::default() };
        let people = |k: &str| serde_json::from_value::<Vec<Person>>(d[k].clone()).unwrap_or_default();
        let mut rest: Vec<String> = [people("from"), people("to"), people("cc")].concat().iter().filter(|x| !p.own(&x.address)).map(|x| x.address.to_lowercase()).collect();
        rest.sort(); rest.dedup();
        let with_photo = p.preference("contactPhotos") != false;
        let inner = d["_root"].is_object();
        let h = header::Header {
            list_hidden: self.f.get_can_hide() && self.f.get_list_hidden(), word: self.word.clone(), subject: self.f.get_subject_line().into(), which: self.f.get_which() as usize, to_all: rest.len() > 1, notes: self.notes.borrow().clone(), pixel: header::Pixel::of(d), invoice: self.invoice.borrow().clone(), invites: crate::invites::cards(self),
            backdrop: d["html"].is_string().then(|| if self.theme().dark == self.other_way.get() { ("i_moon", tr!("Messaggio su sfondo scuro")) } else { ("i_sun", tr!("Messaggio su sfondo bianco")) }),
            shield: Some(self.shield(self.current().and_then(|m| self.checker.borrow().get(&m).cloned()).as_ref())), addresses: addresses(d), when: d["date"].as_str().and_then(dates::instant).map(dates::whole_one).unwrap_or_default(),
            people: r.thread.iter().zip(self.f.get_thread().iter()).map(|(m, x)| { let f = m.from.first().cloned().unwrap_or_default();
                header::Person { who: x.who.into(), to: x.a.into(), date: dates::instant(&m.date).map_or_else(|| x.data.to_string(), |t| dates::short(t, now)), preview: m.snippet.clone(), initials: x.initials.into(), tint: x.tint, photo: if with_photo && f.photo.as_deref() != Some("") { self.photo_bytes(&format!("{} {}", f.address.to_lowercase(), f.photo.as_deref().unwrap_or(""))) } else { None } } }).collect(),
            attachments: d["attachments"].as_array().into_iter().flatten().enumerate().filter(|(_, a)| a["inline"] != true).map(|(position, a)| header::Attachment { position, label: a["filename"].as_str().unwrap_or("").into(), weight: file::weight(a["size"].as_i64().unwrap_or(0)), glyph: file::glyph(a["mimeType"].as_str().unwrap_or("")).into(), invoice: a["invoice"] == true }).collect(),
            menu: self.message_entries(r, true).into_iter().map(|e| header::Entry { id: e.id.into(), glyph: e.glyph.into(), label: e.label.into(), red: e.red }).collect(),
            tints: self.tints(), zoom: self.scale.get(),
            ..Default::default()
        };
        if !inner { return h }
        header::Header { attached: true, subject: Some(d["subject"].as_str().unwrap_or("")).filter(|x| !x.is_empty()).map_or_else(|| tr!("(senza oggetto)"), Into::into), which: 0, people: vec![crate::attached::person(d)], pixel: None, shield: None, addresses: if d["invoice"] == true { vec![] } else { h.addresses.clone() }, ..h }
    }
    /// The list next to the message, away or back: until Posta closes, or until the columns are chosen in the settings.
    pub fn hide_list(&self, yes: bool) { if self.f.get_list_hidden() != yes { self.f.set_list_hidden(yes); self.renew_header(true) } }
    pub fn renew_header(&self, or_all: bool) { self.renew_open(or_all, false) }
    fn renew_open(&self, or_all: bool, keep: bool) {
        let h = match self.read.borrow().as_ref() { Some(d) => self.header(d).inner(), None => return };
        if !self.page.renew(&h, keep) && or_all { self.draw_text() }
    }
    /// The text in the web view, with the theme's colours.
    fn draw_text(&self) {
        let l = self.read.borrow();
        let Some(d) = l.as_ref() else { return };
        let t = self.theme();
        let (html, drawn) = match d["html"].as_str() { Some(h) => (h.to_string(), d["htmlStyle"] == "designed"), None => (document::from_text(d["text"].as_str().unwrap_or("")), false) };
        // The message can be seen the other way round from the theme: on white, or on dark.
        let way = if t.dark != self.other_way.get() { Way::Dark } else { Way::Light };
        // A light theme has no colours for a dark sheet.
        let sheet = if way == Way::Dark && !t.dark { themes::theme("dark", true).sheet() } else { t.sheet() };
        self.page.show(document::reading(&html, d["css"].as_str().unwrap_or(""), way, drawn, &sheet, self.store.load().text_zoom(), &self.header(d).html()));
    }
    /// What is open, for a white sheet: text, style, whether it has a design of its own, header, name.
    pub fn for_paper(&self) -> Option<(String, String, bool, String, String)> {
        let l = self.read.borrow(); let d = l.as_ref()?;
        let (html, drawn) = match d["html"].as_str() { Some(h) => (h.to_string(), d["htmlStyle"] == "designed"), None => (document::from_text(d["text"].as_str().unwrap_or("")), false) };
        let h = header::Header { tints: themes::theme("light", false).paper(), zoom: 1.0, notes: vec![], invoice: None, ..self.header(d) };
        Some((html, d["css"].as_str().unwrap_or("").into(), drawn, h.html(), d["subject"].as_str().unwrap_or("").into()))
    }
    fn hint(self: &Rc<Self>, id: &str, other: bool) {
        let (Some(mail_ref), Some(r)) = (self.current(), self.opened.borrow().clone()) else { return };
        let d = self.read.borrow().clone().unwrap_or_default();
        let n = self.f.get_which();
        let sender = d["from"][0]["address"].as_str().unwrap_or("").to_string();
        match (id, other) {
            ("busta", _) => crate::attached::envelope(self),
            ("immagini", _) if d["_root"].is_object() => crate::attached::images(self),
            ("riporta", _) => self.command("riporta", vec![r], 0.0, 0.0),
            ("spam", false) => self.command("spam", vec![r], 0.0, 0.0),
            ("spam", true) => self.submit("POST", "api/not-spam".into(), json!({"messages": [mail_ref]}), move |a, _| { a.of(&tr!("Fatto: ne terrò conto.")); a.load(false, false); a.show(n, Some("")) }),
            ("codice", _) => { self.f.invoke_copy(d["code"].as_str().unwrap_or("").into()); self.of(&tr!("Copiato")) }
            ("immagini", false) => self.show(n, Some("&remote=1")),
            ("immagini", true) => self.submit("POST", "api/image-domains".into(), json!({"domain": d["senderDomain"]["domain"]}), move |a, _| { a.stash.empty_out(); a.show(n, None) }),
            ("disdici", true) => self.submit("POST", "api/categories".into(), json!({"address": sender, "category": "notification"}), move |a, _| { a.of(&tr!("Fatto: vale anche per i prossimi messaggi.")); a.load(false, false); a.show(n, Some("")) }),
            ("disdici", false) => { let u = d["unsubscribe"].clone(); let s = |k: &str| u[k].as_str().unwrap_or("").to_string(); match u["kind"].as_str() {
                Some("clic") => self.ask(&tr!("Disiscriviti"), &if d["unsubscribeForged"] == true { tr!("Chiedere a {0} di non mandarti più questi messaggi? Il mittente potrebbe essere falso. Se non lo conosci, la richiesta conferma solo che il tuo indirizzo è in uso.", s("host")) }
                    else { tr!("Chiedere a {0} di non mandarti più questi messaggi? Chi li manda saprà che li hai aperti. Se è spam, meglio di no.", s("host")) }, &tr!("Disiscriviti"), false, move |a| a.unsubscribe(mail_ref, d["unsubscribeForged"] == true)),
                Some("mail") => crate::composer::to_whom(self, &s("mailto")),
                _ => file::outside(&s("url")),
            } }
            _ => {}
        }
    }
    /// Its row says at once that it's being asked, then that it's done, and has no button any more: one can't ask twice.
    fn unsubscribe(self: &Rc<Self>, m: MailRef, forged: bool) {
        let mark = move |a: &Rc<App>, m: &MailRef, k: &str, v: Value| {
            if a.current().as_ref() != Some(m) { return }
            { let mut l = a.read.borrow_mut(); let Some(d) = l.as_mut() else { return }; d[k] = v; }
            let l = a.read.borrow().as_ref().map(|d| a.notes_for(d)).unwrap_or_default(); *a.notes.borrow_mut() = l;
            a.renew_header(true)
        };
        mark(self, &m, "unsubscribing", true.into());
        let (api, mut v) = (self.api.clone(), json!(m)); v["forged"] = forged.into();
        self.run(async move { api.submit("POST", "api/message/unsubscribe", v).await }, move |a, r| match r {
            // The other messages of the same sender, kept on the computer, don't know it yet: they're asked for again.
            Ok(_) => { a.stash.empty_out(); mark(a, &m, "unsubscribedAt", chrono::Utc::now().to_rfc3339().into()) }
            Err(e) => { mark(a, &m, "unsubscribing", Value::Null); a.mistake(&e) }
        })
    }
    /// Viruses and signs of fraud: the warning opens by itself when the shield is orange or red; asked, it says what it found.
    pub fn check(self: &Rc<Self>, asked_for: bool) {
        let Some(mail_ref) = self.current() else { return };
        let own = self.read.borrow().as_ref().is_some_and(|d| d["from"].as_array().into_iter().flatten().any(|x| self.p.borrow().own(x["address"].as_str().unwrap_or(""))));
        if own && !asked_for { return }
        if let Some(v) = self.checker.borrow().get(&mail_ref).cloned() { if asked_for || opens_by_itself(&v) { self.outcome(&v) } return }
        if asked_for { self.of(&tr!("Controllo allegati, mittente e collegamenti…")) }
        let (api, body) = (self.api.clone(), { let mut v = json!(mail_ref); v["once"] = true.into(); v });
        self.run(async move { api.submit("POST", "api/message/check", body).await }, move |a, r| match r {
            // The shield takes its colour; whatever is open in the header stays open.
            Ok(v) => { a.checker.borrow_mut().insert(mail_ref.clone(), v.clone()); if a.current() == Some(mail_ref) { if asked_for || opens_by_itself(&v) { a.outcome(&v) } else { a.renew_open(true, true) } } }
            Err(e) => if asked_for { a.of(&tr!("Controllo non riuscito: {0}", e.explain())) },
        });
    }
    fn outcome(&self, v: &Value) {
        let (i, t, tint) = self.shield(Some(v));
        let mut rows = vec![t]; rows.extend(v["notes"].as_array().into_iter().flatten().filter_map(|n| n["text"].as_str()).map(|x| format!("• {x}")));
        { let mut l = self.notes.borrow_mut(); l.retain(|n| n.id != "esito"); l.insert(0, header::Note { id: "esito".into(), glyph: i.into(), caption: rows.join("\n"), tint, ..Default::default() }) }
        self.renew_header(true);
    }
    /// How the shield looks: green, orange or red, as on the site; empty until the check is over.
    fn shield(&self, v: Option<&Value>) -> (&'static str, String, Color) {
        let c = self.f.global::<C>();
        match v.map(|v| v["verdict"].as_str().unwrap_or("")) {
            None => ("i_shield_empty", tr!("Controlla se ci sono virus o truffe"), c.get_text2()),
            Some("ok") => ("i_shield", tr!("Non ho trovato niente di sospetto"), c.get_successo()),
            Some("danger") => ("i_shield_off", tr!("Questo messaggio è pericoloso"), c.get_danger()),
            _ => ("i_shield_warning", tr!("Fai attenzione"), c.get_notification()),
        }
    }
    pub fn about(&self, n: usize) -> Option<(MailRef, String, String)> {
        let (d, mail_ref) = (self.read.borrow(), self.current()?);
        let x = d.as_ref()?["attachments"].get(n)?;
        let via = crate::attached::query(&mail_ref, &crate::attached::place(d.as_ref()?, n)?);
        Some((mail_ref, file::safe_name(x["filename"].as_str().unwrap_or("")), via))
    }
    /// With a virus inside, only after a yes.
    pub fn attachment(self: &Rc<Self>, n: usize, how: &str) {
        let bad = self.current().map(|r| {
            let labels: Vec<String> = self.read.borrow().as_ref().and_then(|d| d["attachments"].as_array().cloned()).unwrap_or_default().iter().enumerate()
                .filter(|(i, a)| if how == "tutti" { a["inline"] != true } else { *i == n }).filter_map(|(_, a)| a["filename"].as_str().map(String::from)).collect();
            blocked(self.checker.borrow().get(&r), &labels)
        }).unwrap_or_default();
        if bad.is_empty() { return self.attachment_now(n, how) }
        let how = how.to_string();
        self.ask(&tr!("Allegato pericoloso"), &tr!("L'antivirus ha bloccato {0}. Aprilo solo se sai per certo cos'è.", bad.join(", ")), &tr!("Scarica lo stesso"), true, move |a| a.attachment_now(n, &how));
    }
    fn attachment_now(self: &Rc<Self>, n: usize, how: &str) {
        match how {
            "tutti" => self.all_attachments(),
            "fattura" => self.read_invoice(n),
            "salva" => { let (d, gone) = file::place(self.store.load().folder.as_deref()); self.download(n, Some(d), gone) }
            "dove" => self.run(async { Ok(rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())) }, move |a, r| if let Ok(Some(d)) = r { a.download(n, Some(d), false) }),
            // What can run isn't opened with a click: it's only saved.
            _ if self.read.borrow().as_ref().and_then(|d| d["attachments"].get(n)).is_some_and(crate::attached::is_eml) => crate::attached::open(self, n),
            _ => match self.about(n) {
                Some(x) if file::executable(&x.1) => self.attachment_now(n, "salva"),
                Some(x) if self.store.load().pdf_inside && (file::kind(&x.1) == Some(file::Kind::Pdf) || self.read.borrow().as_ref().is_some_and(|d| d["attachments"][n]["mimeType"] == "application/pdf")) => self.read_pdf(n),
                _ => self.download(n, None, false),
            },
        }
    }
    fn read_invoice(self: &Rc<Self>, n: usize) {
        let Some((mail_ref, _, via)) = self.about(n) else { return };
        let api = self.api.clone();
        self.of(&tr!("Un momento…"));
        self.run(async move { api.load(&format!("api/attachment/invoice?{via}")).await }, move |a, r| {
            if a.current() != Some(mail_ref) { return }
            a.f.set_notice_open(false);
            match r { Ok(v) => { *a.invoice.borrow_mut() = Some((n, v)); a.renew_header(true) } Err(e) => a.mistake(&e) }
        });
    }
    fn close_invoice(&self) { *self.invoice.borrow_mut() = None; self.renew_header(true) }
    fn read_pdf(self: &Rc<Self>, n: usize) {
        let Some((mail_ref, label, via)) = self.about(n) else { return };
        let api = self.api.clone();
        self.of(&tr!("Scarico {0}…", label));
        self.run(async move { api.byte(&format!("api/attachment?{via}")).await }, move |a, r| {
            if a.current() != Some(mail_ref) { return }
            a.f.set_notice_open(false);
            match r { Ok(b) => if !crate::pdf::open(a, n, &label, b.to_vec()) { a.download(n, None, false) }, Err(e) => a.mistake(&e) }
        });
    }
    /// Into a folder, or only to look at it.
    fn download(self: &Rc<Self>, n: usize, to: Option<std::path::PathBuf>, gone: bool) {
        let Some((mail_ref, label, via)) = self.about(n) else { return };
        let api = self.api.clone();
        self.of(&tr!("Scarico {0}…", label));
        // Nothing opens by itself from the spam.
        // Nor what is already being read here.
        let opens = !crate::pdf::is_open() && file::opens(&label, &self.store.load()) && self.p.borrow().usage(&mail_ref.account_id, &mail_ref.folder) != "junk";
        let save = to.is_some();
        self.run(async move { let b = api.byte(&format!("api/attachment?{via}")).await?; let r = match to { Some(d) => file::save_in(&d, &label, &b), None => file::keep_briefly(&label, &b) }; r.map_err(on_disk) }, move |a, r| match r {
            Ok(f) if save => {
                let d = f.parent().map(|p| p.to_path_buf()).unwrap_or_default(); let label = f.file_name().unwrap_or_default().to_string_lossy().to_string();
                a.notify(&if gone { tr!("La cartella scelta non c’è più: {0} è in Download", label) } else { tr!("Salvato: {0}", label) }, Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d)))));
                if opens { file::open(&f) }
            }
            Ok(f) => { a.f.set_notice_open(false); file::open(&f) }
            Err(e) => a.mistake(&e),
        });
    }
    /// All of them, in a folder with the name of the message. One that fails doesn't stop the others.
    fn all_attachments(self: &Rc<Self>) {
        let l: Vec<_> = self.read.borrow().as_ref().map(|d| d["attachments"].as_array().into_iter().flatten().enumerate().filter(|(_, a)| a["inline"] != true).map(|(n, _)| n).collect::<Vec<_>>()).unwrap_or_default().into_iter().filter_map(|n| self.about(n)).collect();
        if l.is_empty() { return }
        let (dir, gone) = file::place(self.store.load().folder.as_deref());
        let (api, label, total) = (self.api.clone(), file::folder_name(self.read.borrow().as_ref().and_then(|d| d["subject"].as_str()).unwrap_or("")), l.len());
        self.of(&tr!("Scarico {0} allegati…", total));
        self.run(async move {
            let d = file::new_folder(&dir, &label).map_err(on_disk)?;
            let (mut done, mut last) = (0, None);
            for (_, label, via) in l {
                let r = match api.byte(&format!("api/attachment?{via}")).await { Ok(b) => file::save_in(&d, &label, &b).map(|_| ()).map_err(on_disk), Err(Error::GoneOut) => { let _ = std::fs::remove_dir(&d); return Err(Error::GoneOut) } Err(e) => Err(e) };
                match r { Ok(()) => done += 1, Err(e) => last = Some(e) }
            }
            match last { Some(e) if done == 0 => { let _ = std::fs::remove_dir(&d); Err(e) } _ => Ok((d, done)) }
        }, move |a, r| match r {
            Ok((d, done)) => {
                let label = d.file_name().unwrap_or_default().to_string_lossy().to_string();
                let t = if done < total { tr!("Scaricati {0} allegati su {1}, in {2}", done, total, label) } else if gone { tr!("La cartella scelta non c’è più: {0} è in Download", label) } else { tr!("{0} allegati in {1}", done, label) };
                a.notify(&t, Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d)))));
            }
            Err(e) => a.mistake(&e),
        });
    }

    // ---- search ----
    fn searching(self: &Rc<Self>, t: &str) {
        self.draw_filters(t);
        if let Some(l) = self.own_mailboxes().zip(filters::choosing(t)).map(|(l, x)| l.into_iter().filter(|c| [&c.name, &c.email].iter().any(|n| filters::flat(n).contains(&filters::flat(&x)))).collect::<Vec<_>>()) {
            self.lookup.set(self.lookup.get() + 1); self.search_timer.stop();
            return self.f.set_suggestions(model(l.iter().map(|c| Suggestion { variant: "casella".into(), caption: caption(c.view()), hint: if c.view() == c.email { "".into() } else { caption(&c.email) }, initials: themes::initials(c.view()).into(), tint: themes::from_text(&c.color), ..Default::default() }).collect()))
        }
        let (written, _) = filters::typing(t);
        let count = if written.is_empty() { 50 } else { 5 };
        let recents: Vec<Suggestion> = filters::recents(&self.p.borrow().lookups, t, count).iter().map(|x| Suggestion { variant: "recente".into(), caption: x.into(), ..Default::default() }).collect();
        // The contacts found before stay until the new ones arrive: nothing flickers.
        let before: Vec<Suggestion> = if written.is_empty() { vec![] } else { self.f.get_suggestions().iter().filter(|s| s.variant == "contatto").collect() };
        self.f.set_suggestions(model(recents.iter().cloned().chain(before).collect()));
        let round = self.lookup.get() + 1; self.lookup.set(round);
        if written.is_empty() { return self.search_timer.stop() }
        self.search_timer.start(TimerMode::SingleShot, Duration::from_millis(140), move || with(|a| {
            let (api, s) = (a.api.clone(), written.clone());
            a.run(async move { api.load(&format!("api/recipients?q={}", q(&s))).await }, move |a, r| {
                let Ok(v) = r else { return };
                if a.lookup.get() != round || !a.f.get_search_open() { return }
                let l: Vec<Person> = serde_json::from_value(v).unwrap_or_default();
                let mut photo = vec![];
                let mut all: Vec<Suggestion> = a.f.get_suggestions().iter().filter(|s| s.variant == "recente").collect();
                all.extend(l.iter().take(6).map(|p| Suggestion { variant: "contatto".into(), caption: caption(p.view()), hint: if p.name.is_empty() { "".into() } else { caption(&p.address) }, initials: themes::initials(p.view()).into(), tint: themes::tint_of(&p.address), photo: a.photo_of(p, &mut photo).unwrap_or_default() }));
                a.f.set_suggestions(model(all));
                for (e, v) in photo { a.ask_photos(e, v) }
            });
        }));
    }
    /// Those one can choose from: none when looking at a single one, or with a server that doesn't know this filter.
    fn own_mailboxes(&self) -> Option<Vec<state::Mailbox>> { let p = self.p.borrow(); (p.mailboxes.len() > 1 && p.place.mailbox.is_none() && state::at_least(p.io["version"].as_str().unwrap_or(""), (1, 18))).then(|| p.mailboxes.clone()) }
    fn draw_filters(&self, t: &str) {
        let v = |f: Filter, id: &str, i: &str, n: String| { let x = f.value(t); PopupEntry { tick: x.is_some(), hint: if matches!(f, Filter::Attachments | Filter::UnreadOnly | Filter::Star) { "".into() } else { x.unwrap_or_default().into() }, ..entry(id, i, n) } };
        let own = self.own_mailboxes().map(|l| { let mut e = v(Filter::Mailbox, "8", "i_mailboxes", tr!("Casella")); if let Some(c) = l.iter().find(|c| c.email.eq_ignore_ascii_case(&e.hint)) { e.hint = c.view().into() } e });
        self.f.set_filters(model(own.into_iter().chain(vec![v(Filter::From, "0", "i_user", tr!("Da")), v(Filter::A, "1", "i_send", tr!("A")), v(Filter::Subject, "2", "i_text", tr!("Oggetto")), v(Filter::Attachments, "3", "i_attachment", tr!("Allegati")), v(Filter::UnreadOnly, "4", "i_unread", tr!("Da leggere")), v(Filter::Star, "5", "i_star", tr!("Contrassegnate")), v(Filter::After, "6", "i_calendar", tr!("Dopo il")), v(Filter::Before, "7", "i_calendar", tr!("Prima del"))]).collect()));
    }
    fn filter(self: &Rc<Self>, id: &str) {
        let Some(f) = id.parse::<usize>().ok().and_then(|n| filters::ALL.get(n)) else { return };
        let t = self.f.get_search();
        let newer = if f.value(&t).is_some() { f.without(&t) } else { f.with(&t, language::right_now(), "") };
        let ready = f.value(&newer).is_some() || f.value(&t).is_some();
        self.f.set_search(newer.as_str().into());
        // To be completed: the suggestions show who or which mailbox.
        if !ready { self.f.set_search_open(true) }
        self.searching(&newer);
        if ready && !self.f.get_search_open() { self.search(&newer, false) }
    }
    fn suggested(self: &Rc<Self>, s: Suggestion) {
        if s.variant == "recente" { return self.search(&s.caption, true) }
        let addr = if s.hint.is_empty() { &s.caption } else { &s.hint };
        if s.variant == "casella" { let t = filters::with_mailbox(&self.f.get_search(), addr); self.f.set_search(t.as_str().into()); self.searching(&t); return self.f.invoke_continue_search() }
        let t = filters::with_person(&self.f.get_search(), addr);
        self.search(&t, true);
    }
    fn search(self: &Rc<Self>, t: &str, remember: bool) {
        let t = t.trim();
        self.f.set_search_open(false); self.f.set_search(t.into()); self.draw_filters(t); self.f.invoke_focus_list();
        let d = Where { search: t.into(), ..self.p.borrow().place.clone() };
        if remember { self.remember(t) }
        if d != self.p.borrow().place { self.go(d) }
    }
    fn remember(self: &Rc<Self>, t: &str) {
        if t.is_empty() { return }
        { let mut p = self.p.borrow_mut(); p.lookups.retain(|x| !x.eq_ignore_ascii_case(t)); p.lookups.insert(0, t.into()); p.lookups.truncate(50) }
        let (api, v) = (self.api.clone(), json!({"q": t}));
        self.run(async move { api.submit("POST", "api/searches", v).await }, |a, r| if let Ok(v) = r { a.put_lookups(&v) });
    }
    fn put_lookups(&self, v: &Value) { if let Ok(l) = serde_json::from_value(v.clone()) { self.p.borrow_mut().lookups = l } }

    // ---- wiring ----
    fn icon_button(self: &Rc<Self>, t: &str, ctrl: bool, shift_key: bool) -> bool {
        use slint::platform::Key;
        let e = |k: Key| t == SharedString::from(k).as_str();
        // Over everything else: underneath are keys that delete or archive.
        if crate::pdf::is_open() { if e(Key::Escape) { crate::pdf::close() } return true }
        if e(Key::Escape) && self.invoice.borrow().is_some() && !self.f.get_sheet_open() && !self.f.get_composing() && !self.f.get_menu_is_open() { self.close_invoice(); return true }
        if self.f.get_sheet_open() { if e(Key::Escape) { crate::sheet::back(self); return true } return false }
        if self.f.get_composing() { if e(Key::Escape) { crate::composer::close(self); return true } return false }
        let rows = self.rows.borrow().len() as i32;
        let here = self.opened.borrow().as_ref().and_then(|a| self.rows.borrow().iter().position(|r| r.has(&a.lead.mail_ref))).map(|n| n as i32);
        let move_it = |d: i32| if rows > 0 { let n = here.map_or(0, |q| (q + d).clamp(0, rows - 1)); if Some(n) != here && let Some(r) = self.row_at(n) { self.open_row(r, true); self.bring(n) } };
        let opened = self.opened.borrow().clone();
        let up = |id: &str| if let Some(r) = opened.clone() { self.command(id, vec![r], self.f.get_mail_x() + 180.0, 60.0) };
        if e(Key::DownArrow) || t == "j" { move_it(1) } else if e(Key::UpArrow) || t == "k" { move_it(-1) }
        else if e(Key::Escape) { if self.f.get_menu_is_open() { self.f.set_menu_is_open(false) } else if !self.marked.borrow().is_empty() { self.marked.borrow_mut().clear(); self.draw() } else if !self.f.get_search().is_empty() { self.close_search() } else { self.close_reading(); self.draw() } }
        else if e(Key::Delete) || t == "#" { if self.marked.borrow().is_empty() { up("elimina") } else { self.delete(self.choices()) } }
        else if e(Key::F5) || ctrl && t == "r" { self.load(false, true); self.folders() }
        else if ctrl && (t == "f" || t == "k") || t == "/" { self.f.invoke_focus_search(); self.searching(&self.f.get_search()) }
        else if ctrl && t == "n" || t == "c" && !ctrl { crate::composer::newer(self) }
        else if ctrl && t == "p" { self.page.print_out() }
        else if ctrl && t == "a" { let l = self.rows.borrow().iter().map(|r| r.lead.mail_ref.clone()).collect(); *self.marked.borrow_mut() = l; self.draw() }
        else if ctrl { return false }
        else if t == "r" { up("rispondi") } else if t == "a" || shift_key && t == "R" { up("tutti") } else if t == "f" { up("inoltra") }
        else if t == "e" { up("archivia") } else if t == "u" { up("nonletto") } else if t == "s" { if let Some(r) = &opened { self.command(if r.star() { "nostella" } else { "stella" }, vec![r.clone()], 0.0, 0.0) } }
        else if t == "x" { if let Some(r) = here.and_then(|n| self.row_at(n)) { self.mark(r) } } else { return false }
        true
    }
    fn mark(self: &Rc<Self>, r: Row) { { let mut s = self.marked.borrow_mut(); if !s.remove(&r.lead.mail_ref) { s.insert(r.lead.mail_ref); } } self.draw() }
    fn row_at(&self, n: i32) -> Option<Row> { self.rows.borrow().get(n as usize).cloned() }
    fn bring(&self, n: i32) {
        let g = self.groups.borrow();
        let (tall, head) = (self.f.get_row_tall(), 38.0);
        let begins = g.iter().any(|x| x.0 == n as usize);
        self.f.invoke_bring_a(n as f32 * tall + head * g.iter().filter(|x| x.0 < n as usize).count() as f32, tall + if begins { head } else { 0.0 });
    }
    fn close_search(self: &Rc<Self>) { self.f.set_search_open(false); self.f.set_search("".into()); self.f.invoke_focus_list(); if !self.p.borrow().place.search.is_empty() { let d = Where { search: String::new(), ..self.p.borrow().place.clone() }; self.go(d) } }
    fn link_up(self: &Rc<Self>) {
        // A cycle would keep everything alive forever: callbacks look the app up instead of holding it.
        let f = &self.f;
        f.on_pc_changed(|| with(|a| a.colors()));
        f.on_link_up(|t| with(|a| a.test_server(&t, None)));
        f.on_confirm_certificate(|| with(|a| { let c = a.certificate.borrow_mut().take(); if let Some((k, u)) = c { a.f.set_fingerprint("".into()); a.test_server(&u, Some(k)) } }));
        f.on_change_server(|| with(|a| { a.certificate.borrow_mut().take(); a.f.set_fingerprint("".into()); a.f.set_error("".into()); a.f.set_addr("".into()); a.f.set_screen("collega".into()) }));
        f.on_enter(|u, p, k| with(|a| a.enter(&u, &p, &k)));
        f.on_unlock(|| with(|a| crate::lock::unlock(a)));
        f.on_columns(|| with(|a| a.hide_list(!a.f.get_list_hidden())));
        f.on_room_changed(|| with(|a| a.renew_header(true)));
        f.on_widths(|| with(|a| { let (m, e) = (a.f.get_menu_width(), a.f.get_list_width()); a.store.change(|i| { i.menu_width = m; i.list_width = e }) }));
        f.on_go(|v| with(|a| { if crate::composer::is_open() { crate::composer::close(a) } a.entry_menu(v) }));
        f.on_folder_context(|v, x, y| with(|a| a.folder_menu(v, x, y)));
        f.on_tint_chosen(|n| with(|a| a.choose_tint(n as usize, |_| {})));
        f.on_footer(|q| with(|a| a.footer(&q)));
        f.on_open(|n, plus| with(|a| if let Some(r) = a.row(n) { if plus || !a.marked.borrow().is_empty() { return a.mark(r) } if !a.p.borrow().place.search.is_empty() { let t = a.p.borrow().place.search.clone(); a.remember(&t) } a.open_row(r, true) }));
        f.on_mark(|n| with(|a| if let Some(r) = a.row(n) { a.mark(r) }));
        f.on_group_action(|id, q| with(|a| { let l = a.group_rows(&id); if q == "letto" { a.mark_read(&l, true) } else { a.archive(&l) } }));
        f.on_row_context(|n, x, y| with(|a| if let Some(r) = a.row(n) { a.row_menu(r, x, y) }));
        f.on_more_rows(|| with(|a| a.again()));
        f.on_reload(|| with(|a| { a.load(false, true); a.folders() }));
        f.on_only_unread(|| with(|a| { let d = a.p.borrow().place.clone(); a.go(Where { unread_only: !d.unread_only, ..d }) }));
        f.on_mark_all_read(|| with(|a| { let d = a.p.borrow().place.clone(); a.ask(&tr!("Segna tutto come letto"), &a.f.get_heading(), &tr!("Segna letto"), false, move |a| a.mark_all_read(d)) }));
        f.on_write_down(|| with(crate::composer::newer));
        f.on_group(|q| with(|a| if q == "niente" { a.marked.borrow_mut().clear(); a.draw() } else { let l = a.choices(); a.command(&q, l, a.f.get_menu_w() + 180.0, 108.0) }));
        f.on_searching(|t| with(|a| a.searching(&t)));
        f.on_search_now(|t| with(|a| a.search(&t, true)));
        f.on_suggested(|s| with(|a| a.suggested(s)));
        f.on_remove_recent(|t| with(|a| { a.p.borrow_mut().lookups.retain(|x| *x != t.as_str()); a.searching(&a.f.get_search()); a.submit("POST", "api/searches/remove".into(), json!({"q": t.as_str()}), |a, v| a.put_lookups(&v)) }));
        f.on_filter(|id| with(|a| a.filter(&id)));
        f.on_close_search(|| with(|a| a.close_search()));
        f.on_show(|n| with(|a| a.show(n, None)));
        f.on_command(|id, x, y| with(|a| a.open_command(&id, x, y)));
        f.on_chosen(|id| with(|a| { let s = a.menu.borrow_mut().take(); if let Some(s) = s { s(a, &id) } }));
        f.on_answer(|yes| with(|a| { let d = a.question.borrow_mut().take(); if yes && let Some(d) = d { d(a) } }));
        f.on_notice_tap(|| with(|a| { a.f.set_notice_open(false); let v = a.notice.borrow_mut().take(); if let Some(v) = v { v(a) } }));
        f.on_sheet_action(|id, q, x, y| with(|a| crate::sheet::tap(a, &id, &q, (x, y))));
        f.on_sheet_typed(|k, t| crate::sheet::write_down(&k, t.as_str()));
        f.on_sheet_close(|| with(crate::sheet::back));
        f.on_s_action(|q, x, y| with(|a| crate::composer::tap(a, &q, x, y)));
        f.on_s_typed(|q, t| with(|a| crate::composer::written(a, &q, &t)));
        f.on_s_contact(|t| with(|a| crate::composer::contact(a, &t)));
        f.on_s_remove(|n| with(|a| crate::composer::remove(a, n as usize)));
        f.on_icon_button(|t, c, m| { let mut r = false; with(|a| r = a.icon_button(&t, c, m)); r });
    }
    fn entry_menu(self: &Rc<Self>, v: FolderEntry) {
        match v.variant.as_str() {
            "titolo" => { let id = v.id.to_string(); let yes = !v.opened; self.shut.borrow_mut().insert(id, yes); self.draw_folders() }
            "posta" => { crate::more::close(self); self.f.set_search("".into()); self.f.set_search_open(false); self.close_reading(); self.go(Where::of((!v.id.is_empty()).then_some(&v.id), &v.mail_folder)) }
            t => crate::more::open(self, t),
        }
    }
    fn footer(self: &Rc<Self>, q: &str) {
        match q {
            "esci" => self.ask(&tr!("Esci"), &tr!("Uscire da Posta su questo computer?"), &tr!("Esci"), true, |a| { let api = a.api.clone(); a.rt.spawn(async move { let _ = api.open("POST", "auth/logout", Body::Nothing, 10).await; then(|a| { a.store.enter(None); a.gone_out() }) }); }),
            q => crate::more::open(self, q),
        }
    }
    /// The server wants them all together, and gives them back as they are now.
    pub fn preference(self: &Rc<Self>, k: &str, v: Value) { self.set_preference(k, v, |_| {}) }
    pub fn set_preference(self: &Rc<Self>, k: &str, v: Value, then: impl FnOnce(&Rc<App>) + Send + 'static) {
        let mut all_ones = self.p.borrow().io["preferences"].clone();
        if !all_ones.is_object() { return }
        all_ones[k] = v;
        let after = all_ones.clone();
        self.submit("PUT", "api/preferences".into(), all_ones, move |a, r| { a.p.borrow_mut().io["preferences"] = if r["theme"].is_string() { r } else { after }; a.follow(); then(a) });
    }
    fn test_server(self: &Rc<Self>, t: &str, key: Option<String>) {
        let u = match net::addr(t) { Ok(u) => u, Err(e) => return self.f.set_error(e.into()) };
        self.f.set_error("".into()); self.f.set_waiting(true);
        self.rt.spawn(async move { let r = net::try_out(&u, key.as_deref()).await; then(move |a| {
            a.f.set_waiting(false);
            match r {
                Ok(None) => { a.store.change(|i| { i.addr = u.to_string(); i.key = key; i.latest = 0 }); a.f.set_addr("".into()); a.f.set_screen("accesso".into()) }
                Ok(Some(c)) => { *a.certificate.borrow_mut() = Some((c.key, u.to_string())); a.f.set_fingerprint(c.fingerprint.into()) }
                Err(e) => a.f.set_error(e.into()),
            }
        }) });
    }
    fn enter(self: &Rc<Self>, u: &str, p: &str, k: &str) {
        self.f.set_error("".into()); self.f.set_waiting(true);
        let (api, v) = (self.api.clone(), json!({"username": u.trim(), "password": p, "code": k.trim()}));
        self.rt.spawn(async move { let r = api.submit("POST", "auth/password/login", v).await; then(move |a| {
            a.f.set_waiting(false);
            match r {
                Ok(_) if a.store.sign_in().is_some() => { a.f.set_code(false); a.begin(); crate::notices::wake() }
                Ok(_) => a.f.set_error(Error::GoneOut.explain().into()),
                Err(Error::Server { code: true, caption, .. }) => { if a.f.get_code() { a.f.set_error(caption.into()) } a.f.set_code(true) }
                Err(e) => a.f.set_error(e.explain().into()),
            }
        }) });
    }
    // ---- the window ----
    /// The title bar follows the theme too.
    fn bar(&self) {
        #[cfg(windows)]
        {
            use windows::Win32::{Foundation::HWND, Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute}};
            let h = crate::lock::window(self);
            if h == 0 { return }
            let t = self.theme(); let (dark, f) = (t.dark as i32, t.tints[0]);
            // Windows wants the colour the other way round; before Windows 11 it ignores it.
            let bgr = (f & 0xff) << 16 | f & 0xff00 | f >> 16;
            unsafe { let _ = DwmSetWindowAttribute(HWND(h as *mut _), DWMWA_USE_IMMERSIVE_DARK_MODE, (&raw const dark).cast(), 4); let _ = DwmSetWindowAttribute(HWND(h as *mut _), DWMWA_CAPTION_COLOR, (&raw const bgr).cast(), 4); }
        }
    }
    /// The first time it's shown: all of it on the screen, whole if the screen is small.
    fn on_screen_area(&self) {
        use slint::winit_030::{WinitWindowAccessor, winit::dpi::PhysicalPosition};
        self.f.window().with_winit_window(|w| {
            let (Some(m), Ok(p)) = (w.current_monitor(), w.outer_position()) else { return };
            match right_spot((p.x, p.y), w.outer_size().into(), m.position().into(), m.size().into()) { None => w.set_maximized(true), Some((x, y)) if (x, y) != (p.x, p.y) => w.set_outer_position(PhysicalPosition::new(x, y)), _ => {} }
        });
    }
    pub fn front(self: &Rc<Self>) { self.front_as(self.store.load().open_large) }
    /// Large only counts when the window wasn't on the screen: one already open stays as it was left.
    pub fn front_as(self: &Rc<Self>, large: bool) {
        let large = large && !self.f.window().is_visible();
        thread_local!(static VIEW: Cell<bool> = const { Cell::new(false) });
        let before = !VIEW.replace(true);
        let _ = self.f.show();
        if self.missed.get() { self.refresh() }
        if self.page.gone() { self.draw_text() }
        // Windows may have changed its colour meanwhile.
        if self.pc_tint.get().is_some_and(|c| themes::pc_accent().is_some_and(|n| n != c)) { self.colors() } else { self.bar() }
        if large { self.f.window().set_maximized(true) }
        // Again a moment later: before the window is really there, not every system listens.
        if before || large { slint::Timer::single_shot(Duration::from_millis(60), move || with(|a| { a.bar(); if large { use slint::winit_030::WinitWindowAccessor; a.f.window().with_winit_window(|w| w.set_maximized(true)); } else { a.on_screen_area() } })) }
        self.f.window().set_minimized(false);
        #[cfg(windows)]
        { let h = crate::lock::window(self); if h != 0 { unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(windows::Win32::Foundation::HWND(h as *mut _)); } } }
        if crate::lock::closed(self) { self.lock_it(); crate::lock::unlock(self) }
    }
    pub fn hide(&self) {
        let w = self.f.window();
        if !w.is_maximized() && !w.is_minimized() { let s = w.size().to_logical(w.scale_factor() / self.scale.get()); self.store.change(|i| i.window = (s.width as u32, s.height as u32)) }
        let _ = self.f.hide();
    }
    /// The mail goes off the screen, and out of the web view too.
    pub fn lock_it(&self) { self.f.set_error("".into()); self.f.set_screen("blocco".into()) }
    pub fn writes(&self) -> bool { crate::composer::is_open() }
    pub fn busy(&self) -> bool { self.writes() || self.f.window().is_visible() && !self.f.window().is_minimized() }
    /// Something may have changed on the server.
    pub fn refresh(self: &Rc<Self>) { if self.f.get_screen() == "posta" && self.store.sign_in().is_some() { self.missed.set(false); self.load(false, false); self.folders() } }
    /// From the server's line and from the check every two minutes. With the window away only the numbers of the folders are
    /// asked for, for the one next to the clock, and the rest when it comes back; a burst of news makes one refresh a second.
    pub fn refresh_later(self: &Rc<Self>) {
        if self.f.get_screen() != "posta" || self.store.sign_in().is_none() { return }
        if !self.busy() { self.missed.set(true); return self.folder_numbers() }
        if self.refresh_timer.running() { return }
        self.refresh_timer.start(TimerMode::SingleShot, Duration::from_secs(1), || with(|a| if a.busy() { a.refresh() } else { a.refresh_later() }));
    }
    fn folder_numbers(self: &Rc<Self>) {
        let (api, s) = (self.api.clone(), self.stash.clone());
        self.run(async move { let g = s.round(); let f = api.load("api/folders").await?; s.write_down("cartelle", f.to_string().as_bytes(), g); Ok(f) }, |a, r| if let Ok(f) = r { a.put_folders(&f); offline::collect(a, false) });
    }
    /// Every few seconds. Back on the screen: what was missed. Away for a while: the web view of the message goes, and with it
    /// its processes and their memory; it's made again with the next look.
    pub fn watch_away(self: &Rc<Self>) {
        if self.busy() {
            self.away_since.set(None);
            if self.missed.get() { self.refresh() }
            if self.page.gone() { self.draw_text() }
            return
        }
        let since = self.away_since.get().unwrap_or_else(Instant::now);
        self.away_since.set(Some(since));
        if since.elapsed() >= AWAY { self.page.let_go() }
    }
    /// A notification was touched: "/?open=account.validity.uid", in some folder.
    pub fn open_notice(self: &Rc<Self>, u: &str) {
        self.front();
        if self.f.get_screen() != "posta" { return }
        let Some(x) = state::from_notification(u) else { return };
        if x.settings { return crate::more::open(self, "impostazioni") }
        if x.calendar { return crate::calendar::open_at(self, x.day) }
        let Some((mailbox, validity, uid)) = x.which else { return };
        // A page left open would stay above the message.
        crate::more::close(self);
        self.go(Where::of(x.choice.then_some(mailbox.as_str()), &x.mail_folder));
        let mail_ref = MailRef { account_id: mailbox, folder: x.mail_folder, uid, uid_validity: validity };
        let api = self.api.clone();
        let r2 = mail_ref.clone();
        self.run(async move { api.load(&format!("api/message?{}", state::asked_for(&r2))).await }, move |a, r| match r {
            Ok(v) => { let m = state::from_read(&mail_ref, &v); let r = Row::alone(m); a.open_row(r, true) }
            Err(e) => a.mistake(&e),
        });
    }
    /// Whether the window can go slowly: nobody sees it and nothing on it moves.
    pub fn still(&self) -> bool { !self.busy() && crate::popups::quiet_now() }
    /// At every turn of the window: the web view follows its place.
    pub fn round(self: &Rc<Self>) { self.follow_scale(); let f = &self.f; let k = f.window().scale_factor(); self.page.follow(f, (f.get_mail_x() * k, f.get_mail_y() * k, f.get_mail_w() * k, f.get_mail_h() * k), f.get_mail_visible() && !crate::pdf::is_open(), file::outside_page); crate::pdf::follow(self); crate::composer::follow(self); crate::popups::follow(self) }
}
/// The conversation open is still the one clicked: same lead and same messages.
fn same_open(open: &Row, clicked: &Row) -> bool { open.lead.mail_ref == clicked.lead.mail_ref && open.thread.iter().map(|m| &m.mail_ref).eq(clicked.thread.iter().map(|m| &m.mail_ref)) }
pub fn scale_window(w: &slint::Window, k: f32) {
    use slint::platform::WindowEvent;
    if (w.scale_factor() - k).abs() < 0.001 { return }
    let size = w.size();
    w.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: k });
    w.dispatch_event(WindowEvent::Resized { size: size.to_logical(k) });
}
/// Goes to the network's thread and back without being touched there.
struct OnlyHere<T>(T);
unsafe impl<T> Send for OnlyHere<T> {}

/// Where a window goes so that it stays on its screen; None: it doesn't fit. The bar at the bottom takes some room.
fn right_spot(p: (i32, i32), g: (u32, u32), display: (i32, i32), measure: (u32, u32)) -> Option<(i32, i32)> {
    let (l, a) = (measure.0 as i32 - g.0 as i32, measure.1 as i32 - 60 - g.1 as i32);
    (l >= 0 && a >= 0).then(|| (p.0.clamp(display.0, display.0 + l), p.1.clamp(display.1, display.1 + a)))
}
pub fn entry(id: &str, glyph: &str, label: String) -> PopupEntry { PopupEntry { id: id.into(), glyph: glyph.into(), label: label.into(), hint: "".into(), red: false, tick: false, tint: NOTHING } }
pub fn on_disk(e: std::io::Error) -> Error { Error::Server { caption: e.to_string(), status: 0, expired: false, code: false } }
fn icon_usage(u: &str) -> &'static str { match u { "inbox" => "i_inbox", "sent" => "i_send", "drafts" => "i_drafts", "archive" => "i_archive", "all" => "i_all", "junk" => "i_spam", "trash" => "i_delete", "flagged" => "i_star", "snoozed" => "i_alarm", _ => "i_folder" } }
async fn page(api: &Api, via: &str) -> Outcome<state::Page> { let v = api.load(via).await?; serde_json::from_value(v).map_err(|e| Error::Server { caption: e.to_string(), status: 0, expired: false, code: false }) }
/// In large messages the pictures inside the text come apart: they are put back in their place.
pub async fn embed(api: &Api, mail_ref: &MailRef, v: &mut Value) {
    use base64::{Engine, engine::general_purpose::STANDARD};
    if v["partial"] != true { return }
    let Some(mut html) = v["html"].as_str().map(String::from) else { return };
    for a in v["attachments"].as_array().cloned().unwrap_or_default() {
        let (Some(p), Some(t)) = (a["part"].as_str(), a["mimeType"].as_str().filter(|t| t.starts_with("image/") && !t.contains('"'))) else { continue };
        let tick = format!("data-posta-part=\"{p}\"");
        if !html.contains(&tick) || a["size"].as_i64().unwrap_or(0) > 20 << 20 { continue }
        if let Ok(b) = api.byte(&format!("api/attachment?{}&part={}", state::asked_for(mail_ref), q(p))).await { html = html.replace(&tick, &format!("src=\"data:{t};base64,{}\"", STANDARD.encode(b))) }
    }
    v["html"] = html.into();
}
/// The warning shows without being asked when the shield is orange or red.
fn opens_by_itself(check: &Value) -> bool { check["verdict"] != "ok" }
fn row_key(r: &Row) -> String { format!("{:?}", r.lead.mail_ref) }
impl Moving for ListRow { fn key(&self) -> String { self.key.to_string() } fn fresh(&mut self) -> &mut bool { &mut self.fresh } fn leaving(&mut self) -> &mut bool { &mut self.leaving } }
impl Moving for FolderEntry { fn key(&self) -> String { format!("{} {} {}", self.variant, self.id, self.mail_folder) } fn fresh(&mut self) -> &mut bool { &mut self.fresh } fn leaving(&mut self) -> &mut bool { &mut self.leaving } }

/// Which of these the antivirus of the server has blocked; an older one doesn't say.
fn blocked(check: Option<&Value>, labels: &[String]) -> Vec<String> {
    let l: Vec<&str> = check.and_then(|v| v["blocked"].as_array()).into_iter().flatten().filter_map(Value::as_str).collect();
    labels.iter().filter(|x| l.contains(&x.as_str())).cloned().collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_same_one_isnt_opened_again() {
        let m = |uid| crate::conversations::Message { mail_ref: MailRef { uid, ..Default::default() }, ..Default::default() };
        let one = Row::alone(m(1));
        assert!(same_open(&one, &Row::alone(m(1))) && !same_open(&one, &Row::alone(m(2))));
        // A reply arrived in the meantime: it's opened again, with the new one.
        let mut two = Row::alone(m(1)); two.thread.push(m(3));
        assert!(!same_open(&one, &two));
    }
    #[test]
    fn attachments_with_a_virus() {
        let l = ["a.pdf".to_string(), "b.doc".to_string()];
        assert_eq!(blocked(Some(&json!({"blocked": ["b.doc"]})), &l), ["b.doc"]);
        assert_eq!(["ok", "warning", "danger"].map(|x| opens_by_itself(&json!({"verdict": x}))), [false, true, true]);
        assert!(blocked(Some(&json!({"verdict": "ok"})), &l).is_empty() && blocked(None, &l).is_empty());
    }
    #[test]
    fn window_on_the_screen() {
        let s = (1920, 1080);
        assert_eq!(right_spot((900, 500), (1280, 820), (0, 0), s), Some((640, 200)));
        assert_eq!(right_spot((100, 50), (1280, 820), (0, 0), s), Some((100, 50)));
        assert_eq!(right_spot((0, 0), (1280, 820), (-1920, 0), s), Some((-1280, 0)));
        assert_eq!(right_spot((0, 0), (1280, 820), (0, 0), (1024, 768)), None);
    }
}
