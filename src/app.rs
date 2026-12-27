//! The window and what happens in it. Everything here runs on the window's thread; the network runs elsewhere and comes back
//! with `fai`. The rules on the mail are in `state.rs`, without windows.
use crate::{Attachment, Notice, C, MainWindow, I, Note, ListRow, Suggestion, T, FolderEntry, ThreadEntry, PopupEntry, api::{Api, Body, Error, Outcome, q}, conversations::{Person, Row, MailRef, attendees}, store::Store, document::{self, Way}, file, filters::{self, Filter}, language, page::Page, net, stash::{self, Stash}, state::{self, Where, Mail}, dates, themes};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{cell::{Cell, OnceCell, RefCell}, collections::{HashMap, HashSet}, future::Future, rc::Rc, sync::Arc, time::{Duration, Instant}};

pub type Run = Box<dyn FnOnce(&Rc<App>)>;
type Chosen = Box<dyn FnOnce(&Rc<App>, &str)>;
pub struct App {
    pub f: MainWindow,
    pub api: Arc<Api>, pub store: Arc<Store>, pub stash: Arc<Stash>, pub rt: tokio::runtime::Runtime,
    pub p: RefCell<Mail>,
    rows: RefCell<Vec<Row>>, model: Rc<VecModel<ListRow>>, marked: RefCell<HashSet<MailRef>>,
    upload: Cell<bool>, to_reload: Cell<bool>, shut: RefCell<HashMap<String, bool>>,
    pub opened: RefCell<Option<Row>>, pub read: RefCell<Option<Value>>, white: Cell<bool>, checker: RefCell<HashMap<MailRef, Value>>,
    pub page: Page, photo: RefCell<HashMap<String, Option<Image>>>, gates: Arc<tokio::sync::Semaphore>,
    menu: RefCell<Option<Chosen>>, question: RefCell<Option<Run>>, notice: RefCell<Option<Run>>, notice_timer: Timer, search_timer: Timer, lookup: Cell<u64>,
    certificate: RefCell<Option<(String, String)>>, move_step: Cell<Option<Instant>>,
}
thread_local!(static APP: OnceCell<Rc<App>> = const { OnceCell::new() });
// Whether the message left halfway has already been looked for, since the last sign-in.
thread_local!(static RESUMED: Cell<bool> = const { Cell::new(false) });
/// From wherever: on the window's thread, as soon as possible.
pub fn then(f: impl FnOnce(&Rc<App>) + Send + 'static) { let _ = slint::invoke_from_event_loop(move || with(f)); }
pub fn with(f: impl FnOnce(&Rc<App>)) { if let Some(a) = APP.with(|a| a.get().cloned()) { f(&a) } }
fn caption(s: &str) -> SharedString { s.into() }
pub fn model<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(l)) }
const NOTHING: Color = Color::from_argb_encoded(0);

impl App {
    pub fn new(store: Arc<Store>) -> Result<Rc<App>, Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
        let i = store.load();
        language::uses(i.language.as_deref());
        let f = MainWindow::new()?;
        let stash = Arc::new(Stash::new(store.dir.join("scorta"), store.stash_key()));
        let model = Rc::new(VecModel::default());
        f.set_rows(model.clone().into());
        f.set_menu_width(i.menu_width); f.set_list_width(i.list_width);
        f.window().set_size(slint::LogicalSize::new(i.window.0 as f32, i.window.1 as f32));
        f.global::<I>().on_of(|n| themes::glyph(&n));
        f.global::<T>().on_translate(|k, _| language::compose(&k, &[]).into());
        let a = Rc::new(App { f, api: Arc::new(Api::new(store.clone())), store, stash, rt, p: Default::default(), rows: Default::default(), model, marked: Default::default(), upload: Cell::new(false), to_reload: Cell::new(false), shut: Default::default(), opened: Default::default(), read: Default::default(), white: Cell::new(false), checker: Default::default(), page: Page::default(), photo: Default::default(), gates: Arc::new(tokio::sync::Semaphore::new(4)), menu: Default::default(), question: Default::default(), notice: Default::default(), notice_timer: Timer::default(), search_timer: Timer::default(), lookup: Cell::new(0), certificate: Default::default(), move_step: Cell::new(None) });
        APP.with(|x| { let _ = x.set(a.clone()); });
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
    pub fn theme(&self) -> &'static themes::Theme { let s = self.f.get_pc_dark(); themes::theme(&self.store.load().theme, s) }
    pub fn colors(&self) { let i = self.store.load(); self.theme().apply(&self.f, &i.tint); self.bar(); if self.opened.borrow().is_some() { self.draw_text() } }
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
    pub fn empty_out(self: &Rc<Self>) { crate::composer::let_go(self); crate::more::close(self); RESUMED.set(false); self.stash.empty_out(); *self.p.borrow_mut() = Mail::default(); self.close_reading(); self.photo.borrow_mut().clear(); self.model.set_vec(vec![]); self.f.set_folders(model(vec![])); }
    fn io(self: &Rc<Self>) {
        let api = self.api.clone();
        let s = self.stash.clone();
        self.run(async move { let g = s.round(); let v = api.load("api/me").await?; s.write_down("io", v.to_string().as_bytes(), g); Ok(v) }, |a, r| match r {
            Ok(v) => { a.f.set_user_name(v["name"].as_str().unwrap_or("").into()); a.p.borrow_mut().io = v; a.follow(); a.folders() }
            Err(e) => a.mistake(&e),
        });
    }
    pub fn folders(self: &Rc<Self>) {
        let (api, s) = (self.api.clone(), self.stash.clone());
        self.run(async move { let g = s.round(); let (c, f) = tokio::try_join!(api.load("api/accounts"), api.load("api/folders"))?; s.write_down("caselle", c.to_string().as_bytes(), g); s.write_down("cartelle", f.to_string().as_bytes(), g); Ok((c, f)) }, |a, r| if let Ok((c, f)) = r { a.put_mailboxes(&c); a.put_folders(&f); a.draw(); if !RESUMED.replace(true) { crate::composer::resume(a) } });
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
        let mut l = vec![];
        let entry = |glyph: &str, label: String, number: i64, mailbox: &str, mail_folder: &str| FolderEntry { variant: "posta".into(), id: mailbox.into(), mail_folder: mail_folder.into(), glyph: glyph.into(), label: label.into(), number: number as i32, chosen: d.mailbox.as_deref().unwrap_or("") == mailbox && d.mail_folder == mail_folder, opened: true, ..Default::default() };
        if many { l.push(entry("i_all", tr!("Tutte le caselle"), p.unread_count(), "", "INBOX")) }
        if !p.mailboxes.is_empty() { l.push(entry(if p.stars > 0 { "i_star_full" } else { "i_star" }, tr!("Contrassegnate"), p.stars, "", state::STARS)) }
        if many {
            l.push(entry("i_send", tr!("Tutti gli inviati"), 0, "", state::SENT)); l.push(entry("i_drafts", tr!("Tutte le bozze"), 0, "", state::DRAFTS));
            l.push(entry("i_spam", tr!("Tutto lo spam"), p.mailboxes.iter().filter_map(|c| c.for_usage("junk")).map(|f| f.unread_count()).sum(), "", state::SPAM)); l.push(entry("i_delete", tr!("Tutto il cestino"), 0, "", state::TRASH));
        }
        let other = |glyph: &str, label: String, variant: &str| FolderEntry { variant: variant.into(), glyph: glyph.into(), label: label.into(), opened: true, ..Default::default() };
        l.push(other("i_calendar", tr!("Calendario"), "calendario"));
        if !p.mailboxes.is_empty() { l.push(other("i_subscriptions", tr!("Iscrizioni"), "iscrizioni")); l.push(other("i_pixel", tr!("Pixel di lettura"), "pixel")) }
        if !p.outbox.is_empty() { l.push(FolderEntry { number: p.outbox.len() as i32, red: p.outbox.iter().any(|x| x["state"] == "failed"), ..other("i_clock", tr!("Posta in uscita"), "uscita") }) }
        let shut = self.shut.borrow();
        let heading = |id: &str, label: &str, number: i64, tint: Color, opened: bool| FolderEntry { variant: "titolo".into(), id: id.into(), label: label.into(), number: number as i32, tint, opened, ..Default::default() };
        let themes_shown: Vec<&Value> = p.topics.iter().filter(|t| t["hidden"] != true).collect();
        if !themes_shown.is_empty() {
            let opened = *shut.get(state::TOPIC).unwrap_or(&true);
            l.push(heading(state::TOPIC, &tr!("Categorie"), 0, self.f.global::<C>().get_newsletter(), opened));
            if opened { for t in themes_shown { l.push(entry("i_categories", t["name"].as_str().unwrap_or("").into(), t["unread"].as_i64().unwrap_or(0), "", &format!("{}{}", state::TOPIC, t["id"].as_str().unwrap_or("")))) } }
        }
        for c in &p.mailboxes {
            let opened = *shut.get(&c.id).unwrap_or(&(!many || d.mailbox.as_ref() == Some(&c.id)));
            l.push(heading(&c.id, c.view(), c.for_usage("inbox").map_or(0, |f| f.unread_count()), themes::from_text(&c.color), opened));
            if let Some(e) = &c.error { l.push(FolderEntry { variant: "errore".into(), label: e.into(), ..Default::default() }) }
            if opened { for f in c.sorted() { l.push(FolderEntry { indent: if f.usage().is_empty() { f.inner() as i32 } else { 0 }, ..entry(icon_usage(f.usage()), f.label(), f.unread_count(), &c.id, &f.path) }) } }
        }
        drop(shut);
        self.f.set_folders(model(l));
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
        let (api, s) = (self.api.clone(), self.stash.clone());
        let (via, real) = (d.asked(None, quick, fresh, !placeholder), d.asked(None, false, false, false));
        self.rt.spawn(async move {
            let mut r = page(&api, &via).await;
            let soon = matches!(&r, Ok(p) if p.stale);
            if soon { let (d2, p) = (d.clone(), r.as_ref().ok().cloned().unwrap_or_default()); then(move |a| a.arrives(&d2, round, p)); r = page(&api, &real).await }
            if let Ok(p) = &r && !p.stale && let Ok(b) = serde_json::to_vec(p) { s.write_down(&key, &b, s.round()) }
            then(move |a| {
                if a.p.borrow().place != d { return }
                a.upload.set(false); a.f.set_upload(false);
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
        let (api, via) = (self.api.clone(), d.asked(Some(&c), false, false, false));
        self.run(async move { page(&api, &via).await }, move |a, r| {
            if a.p.borrow().place != d { return }
            a.upload.set(false); a.f.set_upload(false);
            match r { Ok(p) => { let lacking = !p.pending.is_empty(); a.p.borrow_mut().other_page(p); a.draw(); if lacking || a.rows.borrow().len() < 15 { a.again() } } Err(e) => a.mistake(&e) }
            if a.to_reload.replace(false) { a.load(false, false) }
        });
    }
    pub fn draw(self: &Rc<Self>) {
        let rows = self.p.borrow().rows();
        let (new_ones, photo) = {
            let (p, marked, opened) = (self.p.borrow(), self.marked.borrow(), self.opened.borrow());
            let now = chrono::Local::now();
            let my_ones = matches!(p.place.usage(&p), "sent" | "drafts");
            let with_photo = p.preference("contactPhotos") != false;
            let mut photo = vec![];
            let l: Vec<ListRow> = rows.iter().map(|r| {
                let m = &r.lead;
                let who = if my_ones { m.to.first() } else { r.thread.last().and_then(|m| m.from.first()).or(m.from.first()) };
                let (addr, view) = who.map_or(("", String::new()), |c| (c.address.as_str(), c.view().to_string()));
                let label = if my_ones { let a = m.to.iter().map(|x| x.view()).collect::<Vec<_>>().join(", "); tr!("A: {0}", if a.is_empty() { tr!("(nessun destinatario)") } else { a }) } else { let x = attendees(&r.thread, |i| p.own(i)); if x.is_empty() { tr!("(mittente sconosciuto)") } else { x } };
                let picture = if with_photo { who.and_then(|c| self.photo_of(c, &mut photo)) } else { None };
                ListRow { key: format!("{:?}", m.mail_ref).into(), who: label.into(), subject_line: if m.subject.trim().is_empty() { tr!("(senza oggetto)").into() } else { caption(&m.subject) }, preview: caption(&m.snippet),
                    data: dates::short(m.snoozed_until.as_deref().and_then(dates::instant).or_else(|| dates::instant(&m.date)).unwrap_or(m.arrived), now).into(), how_many: r.thread.len() as i32, is_read: r.is_read(), star: r.star(), answer: r.answer(), attachments: r.attachments(), draft: m.draft, suspicious: m.spam.as_ref().is_some_and(|s| !s.is_empty()),
                    initials: themes::initials(&view).into(), tint: themes::tint_of(addr), photo: picture.unwrap_or_default(), mailbox: p.mailboxes.iter().find(|c| c.id == m.mail_ref.account_id).map_or(NOTHING, |c| themes::from_text(&c.color)), chosen: opened.as_ref().is_some_and(|a| r.has(&a.lead.mail_ref)), marked_one: marked.contains(&m.mail_ref) }
            }).collect();
            let placeholder = if !p.arrival { String::new() } else if !p.place.search.is_empty() { tr!("Nessun messaggio trovato") } else if p.place.unread_only { tr!("Hai letto tutto") } else { tr!("Nessun messaggio") };
            self.f.set_placeholder(placeholder.into()); self.f.set_others(p.caret.is_some()); self.f.set_unread_only(p.place.unread_only); self.f.set_marked(marked.len() as i32);
            (l, photo)
        };
        *self.rows.borrow_mut() = rows;
        update(&self.model, new_ones);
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
            then(move |a| { let Ok(i) = Image::load_from_data(&b, None) else { return }; a.photo.borrow_mut().insert(k, Some(i.clone())); a.put_photo(&addr.to_lowercase(), i) });
        });
    }
    /// Only the rows of that sender are drawn again.
    fn put_photo(&self, addr: &str, i: Image) {
        let p = self.p.borrow();
        let my_ones = matches!(p.place.usage(&p), "sent" | "drafts");
        for (n, r) in self.rows.borrow().iter().enumerate() {
            let who = if my_ones { r.lead.to.first() } else { r.thread.last().and_then(|m| m.from.first()) };
            if who.is_some_and(|c| c.address.eq_ignore_ascii_case(addr)) && let Some(x) = self.model.row_data(n) { self.model.set_row_data(n, ListRow { photo: i.clone(), ..x }) }
        }
        let thread = self.f.get_thread();
        if let Some(r) = self.opened.borrow().as_ref() { for (n, m) in r.thread.iter().enumerate() { if m.from.first().is_some_and(|c| c.address.eq_ignore_ascii_case(addr)) && let Some(x) = thread.row_data(n) { thread.set_row_data(n, ThreadEntry { photo: i.clone(), ..x }) } } }
    }

    // ---- actions ----
    pub fn row(&self, n: i32) -> Option<Row> { self.rows.borrow().get(n as usize).cloned() }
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
        self.run(async move { api.submit("POST", "api/messages/actions", body).await }, move |a, r| { let before = before; match r {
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
    fn row_menu(self: &Rc<Self>, r: Row, x: f32, y: f32, read: bool) {
        let usage = self.p.borrow().usage(&r.lead.mail_ref.account_id, &r.lead.mail_ref.folder).to_string();
        let my_ones = matches!(usage.as_str(), "sent" | "drafts");
        let mut v = vec![];
        if !read { v.push(entry("rispondi", "i_reply", tr!("Rispondi"))); v.push(entry("inoltra", "i_forward", tr!("Inoltra"))) }
        v.push(if r.is_read() { entry("nonletto", "i_unread", tr!("Segna da leggere")) } else { entry("letto", "i_read", tr!("Segna letto")) });
        v.push(if r.star() { PopupEntry { tint: self.f.global::<C>().get_star(), ..entry("nostella", "i_star_full", tr!("Togli il contrassegno")) } } else { entry("stella", "i_star", tr!("Contrassegna")) });
        if usage != "archive" { v.push(entry("archivia", "i_archive", tr!("Archivia"))) }
        v.push(if usage == "snoozed" { entry("riporta", "i_inbox", tr!("Riporta ora")) } else { entry("posticipa", "i_alarm", tr!("Posticipa")) });
        v.push(entry("sposta", "i_move", tr!("Sposta in…")));
        if !my_ones { v.push(entry("gruppo", "i_group", tr!("Gruppo del mittente"))); if !self.p.borrow().topics.is_empty() { v.push(entry("categoria", "i_categories", tr!("Categoria"))) } v.push(if usage == "junk" { entry("nospam", "i_shield", tr!("Non è spam")) } else { entry("spam", "i_spam", tr!("È spam")) }) }
        if read { v.push(entry("stampa", "i_print", tr!("Stampa"))) }
        v.push(PopupEntry { red: true, ..entry("elimina", "i_delete", tr!("Elimina")) });
        self.open_menu(x, y, v, move |a, id| a.command(id, vec![r], x, y));
    }
    pub fn command(self: &Rc<Self>, id: &str, l: Vec<Row>, x: f32, y: f32) {
        match id {
            "letto" => self.mark_read(&l, true), "nonletto" => self.mark_read(&l, false),
            "stella" => self.stars(&l, true), "nostella" => self.stars(&l, false),
            "archivia" => self.archive(&l), "elimina" => self.delete(l), "spam" => self.for_usage(&l, "junk"), "nospam" => self.for_usage(&l, "inbox"),
            "riporta" => self.act(state::all(&l), json!({"type": "unsnooze"}), Some(tr!("Riportato nella posta in arrivo"))),
            "posticipa" => self.snooze_menu(l, x, y), "sposta" => self.move_menu(l, x, y),
            "stampa" => self.page.print_out(),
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
                let mut v: Vec<PopupEntry> = self.p.borrow().topics.iter().filter_map(|t| Some(PopupEntry { tick: t["id"] == now.as_str(), ..entry(t["id"].as_str()?, "i_categories", t["name"].as_str()?.into()) })).collect();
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
    pub fn close_reading(&self) { *self.opened.borrow_mut() = None; *self.read.borrow_mut() = None; self.f.set_opened(false) }
    /// The next one in its place, as when tidying up one after the other.
    fn after_open(self: &Rc<Self>) {
        let n = self.opened.borrow().as_ref().and_then(|a| self.rows.borrow().iter().position(|r| r.lead.mail_ref == a.lead.mail_ref));
        self.close_reading();
        self.move_step.set(None);
        let p = self.p.borrow().rows();
        let Some(r) = n.and_then(|n| p.get(n).or(p.last()).cloned()) else { return };
        self.open_row(r, false);
    }
    fn follow_open(&self) {
        let mut a = self.opened.borrow_mut();
        let Some(r) = a.as_mut() else { return };
        let p = self.p.borrow();
        for m in r.thread.iter_mut().chain(&mut r.members).chain([&mut r.lead]) { if let Some(x) = p.mails.iter().chain(&p.rest).find(|x| x.mail_ref == m.mail_ref) { *m = x.clone() } }
        self.f.set_open_star(r.star());
    }
    pub fn open_row(self: &Rc<Self>, r: Row, mark: bool) {
        if r.lead.draft { return crate::composer::draft(self, &r.lead.mail_ref) }
        let n = r.thread.iter().position(|m| !m.seen).unwrap_or(r.thread.len() - 1);
        self.f.set_subject_line(if r.lead.subject.trim().is_empty() { tr!("(senza oggetto)").into() } else { caption(&r.lead.subject) });
        self.f.set_open_star(r.star()); self.f.set_opened(true);
        let mut photo = vec![];
        { let p = self.p.borrow(); let now = chrono::Local::now();
          self.f.set_thread(model(r.thread.iter().map(|m| { let c = m.from.first().cloned().unwrap_or_default(); let a = m.to.iter().map(|x| if p.own(&x.address) { tr!("io") } else { x.view().to_string() }).collect::<Vec<_>>().join(", ");
              ThreadEntry { key: "".into(), who: if p.own(&c.address) { tr!("io").into() } else { caption(c.view()) }, a: tr!("a {0}", if a.is_empty() { tr!("(nascosti)") } else { a }).into(), data: dates::short(dates::instant(&m.date).unwrap_or(m.arrived), now).into(), preview: caption(&m.snippet), initials: themes::initials(c.view()).into(), tint: themes::tint_of(&c.address), photo: self.photo_of(&c, &mut photo).unwrap_or_default(), is_read: m.seen } }).collect())); }
        for (e, v) in photo { self.ask_photos(e, v) }
        let already = r.is_read();
        *self.opened.borrow_mut() = Some(r.clone());
        self.show(n as i32, None);
        if mark && !already && self.p.borrow().preference("markReadOnOpen") != false { self.mark_read(&[r], true) } else { self.draw() }
    }
    fn read_key(&self, r: &MailRef) -> String { let p = self.p.borrow(); format!("m {} {} {} {}", state::asked_for(r), language::right_now(), p.preference("alwaysShowImages"), p.preference("blockTrackers")) }
    /// `modo`: "&remote=1" with the pictures; None: as the settings say.
    fn show(self: &Rc<Self>, n: i32, way: Option<&'static str>) {
        let Some(m) = self.opened.borrow().as_ref().and_then(|r| r.thread.get(n as usize).cloned()) else { return };
        self.f.set_which(n); self.f.set_reading(true); self.f.set_reading_error("".into()); self.f.set_attachments(model(vec![])); self.f.set_notes(model(vec![])); self.f.set_to_all(false); self.shield(&Value::Null);
        *self.read.borrow_mut() = None; self.white.set(false);
        let (api, s, mail_ref, k) = (self.api.clone(), self.stash.clone(), m.mail_ref.clone(), (way.is_none() && state::keepable(&m)).then(|| self.read_key(&m.mail_ref)));
        let r2 = mail_ref.clone();
        self.run(async move {
            if let Some(v) = k.as_ref().and_then(|k| s.load(k, 30 * stash::DAY)).and_then(|b| serde_json::from_slice(&b).ok()) { return Ok(v) }
            let g = s.round();
            let mut v = api.load(&format!("api/message?{}{}", state::asked_for(&mail_ref), way.unwrap_or(""))).await?;
            embed(&api, &mail_ref, &mut v).await;
            if let Some(k) = k { s.write_down(&k, v.to_string().as_bytes(), g) }
            Ok(v)
        }, move |a, r| {
            // Meanwhile another one may have been opened.
            if a.current().is_none_or(|x| x != r2) { return }
            a.f.set_reading(false);
            match r { Ok(v) => { *a.read.borrow_mut() = Some(v); a.draw_reading(); a.check(false) } Err(Error::Server { expired: true, .. }) => a.f.set_reading_error(tr!("Il messaggio non è più qui.").into()), Err(e) => a.f.set_reading_error(e.explain().into()) }
        });
    }
    pub fn current(&self) -> Option<MailRef> { self.opened.borrow().as_ref().and_then(|r| r.thread.get(self.f.get_which() as usize)).map(|m| m.mail_ref.clone()) }
    fn draw_reading(&self) {
        self.draw_text();
        let l = self.read.borrow();
        let Some(d) = l.as_ref() else { return };
        let p = self.p.borrow();
        let c = self.f.global::<C>();
        self.f.set_attachments(model(d["attachments"].as_array().into_iter().flatten().enumerate().filter(|(_, a)| a["inline"] != true).map(|(n, a)| Attachment { position: n as i32, label: a["filename"].as_str().unwrap_or("").into(), weight: file::weight(a["size"].as_i64().unwrap_or(0)).into(), glyph: file::glyph(a["mimeType"].as_str().unwrap_or("")).into() }).collect()));
        let people = |k: &str| serde_json::from_value::<Vec<Person>>(d[k].clone()).unwrap_or_default();
        let mut rest: Vec<String> = [people("from"), people("to"), people("cc")].concat().iter().filter(|x| !p.own(&x.address)).map(|x| x.address.to_lowercase()).collect();
        rest.sort(); rest.dedup();
        self.f.set_to_all(rest.len() > 1);
        let mut notes = vec![];
        let hint = |id: &str, i: &str, t: String, tint: Color, action: String, other: String| Note { id: id.into(), glyph: i.into(), caption: t.into(), tint, action: action.into(), other: other.into() };
        if let Some(t) = d["snoozedUntil"].as_str().and_then(dates::instant) { notes.push(hint("riporta", "i_alarm", tr!("Posticipato: torna nella posta in arrivo {0}.", dates::come_back(t)), c.get_accent(), tr!("Riporta ora"), String::new())) }
        if let Some(s) = d["spam"].as_array().filter(|s| !s.is_empty()) { notes.push(hint("spam", "i_shield_warning", s.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(" "), c.get_notification(), tr!("È spam"), tr!("Non è spam"))) }
        if let Some(k) = d["code"].as_str() { notes.push(hint("codice", "i_key", tr!("Codice: {0}", k), c.get_accent(), tr!("Copia"), String::new())) }
        if d["remoteContentBlocked"].as_i64().unwrap_or(0) > 0 {
            let domain = if d["allowlistSkipped"].is_null() { d["senderDomain"]["display"].as_str() } else { None };
            notes.push(hint("immagini", "i_no_images", tr!("Immagini esterne bloccate"), c.get_muted(), tr!("Mostra"), domain.map(|x| tr!("Sempre da {0}", x)).unwrap_or_default()));
        }
        if let Some(t) = d["trackers"].as_object() { let who = t["names"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>().join(", "); notes.push(hint("pixel", "i_pixel", if t["blocked"] == true { tr!("Pixel di tracciamento bloccati: {0}", who) } else { tr!("Pixel di tracciamento: {0}", who) }, c.get_muted(), String::new(), String::new())) }
        if d["unsubscribe"].is_object() { notes.push(hint("disdici", "i_newsletter", tr!("È una newsletter."), c.get_newsletter(), tr!("Disiscriviti"), tr!("Non è una newsletter"))) }
        self.f.set_notes(model(notes));
    }
    /// The text in the web view, with the theme's colours.
    fn draw_text(&self) {
        let l = self.read.borrow();
        let Some(d) = l.as_ref() else { return };
        let t = self.theme();
        let (html, drawn) = match d["html"].as_str() { Some(h) => (h.to_string(), d["htmlStyle"] == "designed"), None => (document::from_text(d["text"].as_str().unwrap_or("")), false) };
        let way = if t.dark && !self.white.get() { Way::Dark } else { Way::Light };
        self.page.show(document::document(&html, d["css"].as_str().unwrap_or(""), way, drawn, &t.sheet(), self.store.load().zoom as f32 / 100.0));
    }
    fn hint(self: &Rc<Self>, id: &str, other: bool) {
        let (Some(mail_ref), Some(r)) = (self.current(), self.opened.borrow().clone()) else { return };
        let d = self.read.borrow().clone().unwrap_or_default();
        let n = self.f.get_which();
        let sender = d["from"][0]["address"].as_str().unwrap_or("").to_string();
        match (id, other) {
            ("riporta", _) => self.command("riporta", vec![r], 0.0, 0.0),
            ("spam", false) => self.command("spam", vec![r], 0.0, 0.0),
            ("spam", true) => self.submit("POST", "api/not-spam".into(), json!({"messages": [mail_ref]}), move |a, _| { a.of(&tr!("Fatto: ne terrò conto.")); a.load(false, false); a.show(n, Some("")) }),
            ("codice", _) => { self.f.invoke_copy(d["code"].as_str().unwrap_or("").into()); self.of(&tr!("Copiato")) }
            ("immagini", false) => self.show(n, Some("&remote=1")),
            ("immagini", true) => self.submit("POST", "api/image-domains".into(), json!({"domain": d["senderDomain"]["domain"]}), move |a, _| { a.stash.empty_out(); a.show(n, None) }),
            ("disdici", true) => self.submit("POST", "api/categories".into(), json!({"address": sender, "category": "notification"}), move |a, _| { a.of(&tr!("Fatto: vale anche per i prossimi messaggi.")); a.load(false, false); a.show(n, Some("")) }),
            ("disdici", false) => { let u = d["unsubscribe"].clone(); let s = |k: &str| u[k].as_str().unwrap_or("").to_string(); match u["kind"].as_str() {
                Some("clic") => self.ask(&tr!("Disiscriviti"), &tr!("Chiedere a {0} di non mandarti più questi messaggi? Chi li manda saprà che li hai aperti. Se è spam, meglio di no.", s("host")), &tr!("Disiscriviti"), false, move |a| a.submit("POST", "api/message/unsubscribe".into(), json!(mail_ref), |a, _| a.of(&tr!("Richiesta accettata. Può servire qualche giorno perché smettano.")))),
                Some("mail") => crate::composer::to_whom(self, &s("mailto")),
                _ => file::outside(&s("url")),
            } }
            _ => {}
        }
    }
    /// Viruses and signs of fraud: by itself it only colours the shield; touched, it says what it found.
    fn check(self: &Rc<Self>, asked_for: bool) {
        let Some(mail_ref) = self.current() else { return };
        let own = self.read.borrow().as_ref().is_some_and(|d| d["from"].as_array().into_iter().flatten().any(|x| self.p.borrow().own(x["address"].as_str().unwrap_or(""))));
        if own && !asked_for { return }
        if let Some(v) = self.checker.borrow().get(&mail_ref).cloned() { self.shield(&v); if asked_for { self.outcome(&v) } return }
        let (api, body) = (self.api.clone(), { let mut v = json!(mail_ref); v["once"] = true.into(); v });
        self.run(async move { api.submit("POST", "api/message/check", body).await }, move |a, r| match r {
            Ok(v) => { a.checker.borrow_mut().insert(mail_ref.clone(), v.clone()); if a.current() == Some(mail_ref) { a.shield(&v); if asked_for || v["verdict"] == "danger" { a.outcome(&v) } } }
            Err(e) => if asked_for { a.of(&tr!("Controllo non riuscito: {0}", e.explain())) },
        });
    }
    fn shield(&self, v: &Value) { let c = self.f.global::<C>(); let (i, t) = match v["verdict"].as_str() { Some("ok") => ("i_shield", c.get_successo()), Some("danger") => ("i_shield_off", c.get_danger()), Some(_) => ("i_shield_warning", c.get_notification()), None => ("i_shield_empty", c.get_text2()) }; self.f.set_shield(i.into()); self.f.set_shield_tint(t) }
    fn outcome(&self, v: &Value) {
        let c = self.f.global::<C>();
        let (t, tint) = match v["verdict"].as_str() { Some("ok") => (tr!("Non ho trovato niente di sospetto"), c.get_successo()), Some("danger") => (tr!("Questo messaggio è pericoloso"), c.get_danger()), _ => (tr!("Fai attenzione"), c.get_notification()) };
        let mut rows = vec![t]; rows.extend(v["notes"].as_array().into_iter().flatten().filter_map(|n| n["text"].as_str()).map(|x| format!("• {x}")));
        let mut l: Vec<Note> = self.f.get_notes().iter().filter(|n| n.id != "esito").collect();
        l.insert(0, Note { id: "esito".into(), glyph: self.f.get_shield(), caption: rows.join("\n").into(), tint, action: "".into(), other: "".into() });
        self.f.set_notes(model(l));
    }
    fn attachment(self: &Rc<Self>, n: i32, save: bool) {
        let Some(mail_ref) = self.current() else { return };
        let Some(x) = self.read.borrow().as_ref().and_then(|d| d["attachments"].get(n as usize).cloned()) else { return };
        let label = file::safe_name(x["filename"].as_str().unwrap_or(""));
        let which = match x["part"].as_str() { Some(p) => format!("part={}", q(p)), None => format!("index={}", x["index"].as_i64().unwrap_or(n as i64)) };
        let api = self.api.clone();
        self.of(&tr!("Scarico {0}…", label));
        // What can run isn't opened from here.
        let save = save || file::executable(&label);
        self.run(async move { let b = api.byte(&format!("api/attachment?{}&{which}", state::asked_for(&mail_ref))).await?; file::save(&label, &b, !save).map_err(|e| Error::Server { caption: e.to_string(), status: 0, expired: false, code: false }) }, move |a, r| match r {
            Ok(f) if save => { let d = f.parent().map(|p| p.to_path_buf()).unwrap_or_default(); a.notify(&tr!("Salvato: {0}", f.file_name().unwrap_or_default().to_string_lossy()), Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d))))) }
            Ok(f) => { a.f.set_notice_open(false); file::open(&f) }
            Err(e) => a.mistake(&e),
        });
    }

    // ---- search ----
    fn searching(self: &Rc<Self>, t: &str) {
        self.draw_filters(t);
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
    fn draw_filters(&self, t: &str) {
        let v = |f: Filter, id: &str, i: &str, n: String| { let x = f.value(t); PopupEntry { tick: x.is_some(), hint: if matches!(f, Filter::Attachments | Filter::UnreadOnly | Filter::Star) { "".into() } else { x.unwrap_or_default().into() }, ..entry(id, i, n) } };
        self.f.set_filters(model(vec![v(Filter::From, "0", "i_user", tr!("Da")), v(Filter::A, "1", "i_send", tr!("A")), v(Filter::Subject, "2", "i_text", tr!("Oggetto")), v(Filter::Attachments, "3", "i_attachment", tr!("Allegati")), v(Filter::UnreadOnly, "4", "i_unread", tr!("Da leggere")), v(Filter::Star, "5", "i_star", tr!("Contrassegnate")), v(Filter::After, "6", "i_calendar", tr!("Dopo il")), v(Filter::Before, "7", "i_calendar", tr!("Prima del"))]));
    }
    fn filter(self: &Rc<Self>, id: &str) {
        let Some(f) = id.parse::<usize>().ok().and_then(|n| filters::ALL.get(n)) else { return };
        let t = self.f.get_search();
        let newer = if f.value(&t).is_some() { f.without(&t) } else { f.with(&t, language::right_now(), "") };
        let ready = f.value(&newer).is_some() || f.value(&t).is_some();
        self.f.set_search(newer.as_str().into());
        self.searching(&newer);
        if ready && !self.f.get_search_open() { self.search(&newer, false) }
    }
    fn suggested(self: &Rc<Self>, s: Suggestion) {
        if s.variant == "recente" { return self.search(&s.caption, true) }
        let addr = if s.hint.is_empty() { &s.caption } else { &s.hint };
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
        if self.f.get_sheet_open() { if e(Key::Escape) { crate::sheet::back(self); return true } return false }
        if self.f.get_composing() { if e(Key::Escape) { crate::composer::close(self); return true } return false }
        let rows = self.rows.borrow().len() as i32;
        let here = self.opened.borrow().as_ref().and_then(|a| self.rows.borrow().iter().position(|r| r.has(&a.lead.mail_ref))).map(|n| n as i32);
        let move_it = |d: i32| if rows > 0 { let n = here.map_or(0, |q| (q + d).clamp(0, rows - 1)); if Some(n) != here && let Some(r) = self.row(n) { self.open_row(r, true); self.f.invoke_bring_a(n) } };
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
        else if t == "x" { if let Some(n) = here { self.mark(n) } } else { return false }
        true
    }
    fn mark(self: &Rc<Self>, n: i32) { if let Some(r) = self.row(n) { let mut s = self.marked.borrow_mut(); if !s.remove(&r.lead.mail_ref) { s.insert(r.lead.mail_ref); } drop(s); self.draw() } }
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
        f.on_widths(|| with(|a| { let (m, e) = (a.f.get_menu_width(), a.f.get_list_width()); a.store.change(|i| { i.menu_width = m; i.list_width = e }) }));
        f.on_go(|v| with(|a| { if crate::composer::is_open() { crate::composer::close(a) } a.entry_menu(v) }));
        f.on_folder_context(|v, x, y| with(|a| a.folder_menu(v, x, y)));
        f.on_footer(|q| with(|a| a.footer(&q)));
        f.on_open(|n, plus| with(|a| if plus || !a.marked.borrow().is_empty() { a.mark(n) } else if let Some(r) = a.row(n) { if !a.p.borrow().place.search.is_empty() { let t = a.p.borrow().place.search.clone(); a.remember(&t) } a.open_row(r, true) }));
        f.on_mark(|n| with(|a| a.mark(n)));
        f.on_star(|n| with(|a| if let Some(r) = a.row(n) { let yes = !r.star(); a.stars(&[r], yes) }));
        f.on_archive(|n| with(|a| if let Some(r) = a.row(n) { a.archive(&[r]) }));
        f.on_delete(|n| with(|a| if let Some(r) = a.row(n) { a.delete(vec![r]) }));
        f.on_row_context(|n, x, y| with(|a| if let Some(r) = a.row(n) { a.row_menu(r, x, y, false) }));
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
        f.on_command(|id, x, y| with(|a| { let Some(r) = a.opened.borrow().clone() else { return }; match id.as_str() { "altro" => a.row_menu(r, x, y, true), "controlla" => a.check(true), "sfondo" => { a.white.set(!a.white.get()); a.draw_text() } "stella" if r.star() => a.command("nostella", vec![r], x, y), id => a.command(id, vec![r], x, y) } }));
        f.on_attachment(|n, q| with(|a| a.attachment(n, q == "salva")));
        f.on_hint(|id, other| with(|a| a.hint(&id, other)));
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
            "tema" => { let now = self.store.load().theme; let entries = std::iter::once("system").chain(themes::THEMES.iter().map(|t| t.id)).map(|id| PopupEntry { tick: now == id, ..entry(id, if id == "system" { "i_computer" } else if themes::theme(id, false).dark { "i_moon" } else { "i_sun" }, themes::label(id)) }).collect(); self.open_menu(self.f.get_menu_width() - 40.0, 54.0, entries, |a, id| a.preference("theme", id.into())) }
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
    pub fn front(self: &Rc<Self>) {
        thread_local!(static VIEW: Cell<bool> = const { Cell::new(false) });
        let before = !VIEW.replace(true);
        let _ = self.f.show();
        self.bar();
        if before { slint::Timer::single_shot(Duration::from_millis(60), || with(|a| { a.bar(); a.on_screen_area() })) }
        self.f.window().set_minimized(false);
        #[cfg(windows)]
        { let h = crate::lock::window(self); if h != 0 { unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(windows::Win32::Foundation::HWND(h as *mut _)); } } }
        if crate::lock::closed(self) { self.lock_it(); crate::lock::unlock(self) }
    }
    pub fn hide(&self) {
        let w = self.f.window();
        if !w.is_maximized() && !w.is_minimized() { let s = w.size().to_logical(w.scale_factor()); self.store.change(|i| i.window = (s.width as u32, s.height as u32)) }
        let _ = self.f.hide();
    }
    /// The mail goes off the screen, and out of the web view too.
    pub fn lock_it(&self) { self.f.set_error("".into()); self.f.set_screen("blocco".into()) }
    pub fn writes(&self) -> bool { crate::composer::is_open() }
    pub fn busy(&self) -> bool { self.writes() || self.f.window().is_visible() && !self.f.window().is_minimized() }
    /// Something may have changed on the server.
    pub fn refresh(self: &Rc<Self>) { if self.f.get_screen() == "posta" && self.store.sign_in().is_some() { self.load(false, false); self.folders() } }
    /// A notification was touched: "/?open=account.validity.uid", in some folder.
    pub fn open_notice(self: &Rc<Self>, u: &str) {
        self.front();
        if self.f.get_screen() != "posta" { return }
        let Some(x) = state::from_notification(u) else { return };
        if x.settings { return crate::more::open(self, "impostazioni") }
        let Some((mailbox, validity, uid)) = x.which else { return };
        self.go(Where::of(x.choice.then_some(mailbox.as_str()), &x.mail_folder));
        let mail_ref = MailRef { account_id: mailbox, folder: x.mail_folder, uid, uid_validity: validity };
        let api = self.api.clone();
        let r2 = mail_ref.clone();
        self.run(async move { api.load(&format!("api/message?{}", state::asked_for(&r2))).await }, move |a, r| match r {
            Ok(v) => { let m = state::from_read(&mail_ref, &v); let r = Row::alone(m); a.open_row(r, true) }
            Err(e) => a.mistake(&e),
        });
    }
    /// At every turn of the window: the web view follows its place.
    pub fn round(self: &Rc<Self>) { let f = &self.f; let k = f.window().scale_factor(); self.page.follow(f, (f.get_mail_x() * k, f.get_mail_y() * k, f.get_mail_w() * k, f.get_mail_h() * k), f.get_mail_visible(), file::outside_page); crate::composer::follow(self) }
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
/// Only the rows that changed are touched, so the list stays where it is.
fn update<T: Clone + PartialEq + 'static>(m: &VecModel<T>, l: Vec<T>) {
    let before = m.row_count();
    for (n, x) in l.iter().take(before).enumerate() { if m.row_data(n).as_ref() != Some(x) { m.set_row_data(n, x.clone()) } }
    if l.len() > before { m.extend(l.into_iter().skip(before)) } else { while m.row_count() > l.len() { m.remove(m.row_count() - 1); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn window_on_the_screen() {
        let s = (1920, 1080);
        assert_eq!(right_spot((900, 500), (1280, 820), (0, 0), s), Some((640, 200)));
        assert_eq!(right_spot((100, 50), (1280, 820), (0, 0), s), Some((100, 50)));
        assert_eq!(right_spot((0, 0), (1280, 820), (-1920, 0), s), Some((-1280, 0)));
        assert_eq!(right_spot((0, 0), (1280, 820), (0, 0), (1024, 768)), None);
    }
}
