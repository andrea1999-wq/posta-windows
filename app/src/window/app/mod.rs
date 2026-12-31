//! The window and what happens in it. Everything here runs on the window's thread; the network runs elsewhere and comes back
//! with `run`. The rules on the mail are in `state.rs`, without windows.
use crate::{
    C, FolderEntry, I, ListRow, MainWindow, Notice, PopupEntry, Suggestion, T, ThreadEntry,
    api::{Api, Body, Error, Outcome, escape},
    conversations::{MailRef, Person, Row, attendees},
    dates,
    document::{self, Way},
    file,
    filters::{self, Filter},
    header, language,
    motion::{self, Moving},
    net,
    page::Page,
    smart,
    stash::{self, Stash},
    state::{self, Mail, Where},
    store::Store,
    themes,
};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::{HashMap, HashSet},
    future::Future,
    rc::Rc,
    sync::Arc,
    time::{Duration, Instant},
};

mod actions;
mod attachments;
mod folders;
mod list;
mod look;
mod reading;
mod search;
mod signing_in;
#[cfg(test)]
mod tests;
mod window;
mod wiring;

pub use reading::*;
pub use window::*;

pub type Run = Box<dyn FnOnce(&Rc<App>)>;
type Chosen = Box<dyn FnOnce(&Rc<App>, &str)>;
pub struct App {
    pub f: MainWindow,
    pub api: Arc<Api>,
    pub store: Arc<Store>,
    pub stash: Arc<Stash>,
    /** The copy for when the server is away. */
    pub kept: Arc<crate::kept::Kept>,
    pub rt: tokio::runtime::Runtime,
    pub p: RefCell<Mail>,
    rows: RefCell<Vec<Row>>,
    model: Rc<VecModel<ListRow>>,
    marked: RefCell<HashSet<MailRef>>,
    upload: Cell<bool>,
    to_reload: Cell<bool>,
    shut: RefCell<HashMap<String, bool>>,
    pub opened: RefCell<Option<Row>>,
    pub read: RefCell<Option<Value>>,
    /** Seen against the theme. */
    other_way: Cell<bool>,
    checker: RefCell<HashMap<MailRef, Value>>,
    pub page: Page,
    photo: RefCell<HashMap<String, Option<Image>>>,
    gates: Arc<tokio::sync::Semaphore>,
    menu: RefCell<Option<Chosen>>,
    question: RefCell<Option<Run>>,
    notice: RefCell<Option<Run>>,
    notice_also: RefCell<Option<Run>>,
    notice_timer: Timer,
    search_timer: Timer,
    lookup: Cell<u64>,
    folders_shown: Rc<VecModel<FolderEntry>>,
    groups: RefCell<Vec<(usize, &'static str)>>,
    notes: RefCell<Vec<header::Note>>,
    invoice: RefCell<Option<(usize, Value)>>,
    word: String,
    pub scale: Cell<f32>,
    pc_tint: Cell<Option<u32>>,
    certificate: RefCell<Option<(String, String)>>,
    move_step: Cell<Option<Instant>>,
    /** The senders' pictures as they came, for the header of the message: not decrypted from the disk at every opening. */
    photo_bytes: RefCell<HashMap<String, Vec<u8>>>,
    /** The list wasn't loaded again while the window was away. */
    missed: Cell<bool>,
    /** Since when nobody sees the window. */
    away_since: Cell<Option<Instant>>,
    refresh_timer: Timer,
}
thread_local!(static APP: OnceCell<Rc<App>> = const { OnceCell::new() });
// Whether the message left halfway has already been looked for, since the last sign-in.
thread_local!(static RESUMED: Cell<bool> = const { Cell::new(false) });
/// From wherever: on the window's thread, as soon as possible.
pub fn then(f: impl FnOnce(&Rc<App>) + Send + 'static) {
    let _ = slint::invoke_from_event_loop(move || with(f));
}
pub fn with(f: impl FnOnce(&Rc<App>)) {
    if let Some(a) = APP.with(|a| a.get().cloned()) {
        f(&a)
    }
}
fn caption(s: &str) -> SharedString {
    s.into()
}
/// From, To, Cc and Bcc of a message, only those with someone, and To always.
fn addresses(d: &Value) -> Vec<(String, Vec<(String, String)>)> {
    [("from", tr!("Da")), ("to", tr!("A")), ("cc", "Cc".into()), ("bcc", tr!("Ccn"))]
        .into_iter()
        .map(|(k, label)| {
            (
                k,
                label,
                serde_json::from_value::<Vec<Person>>(d[k].clone())
                    .unwrap_or_default()
                    .into_iter()
                    .map(|x| (x.name, x.address))
                    .collect::<Vec<_>>(),
            )
        })
        .filter(|x| x.0 == "to" || !x.2.is_empty())
        .map(|x| (x.1, x.2))
        .collect()
}
pub fn model<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(l))
}
const NOTHING: Color = Color::from_argb_encoded(0);
/// After this long without being seen the web view of the message is closed: alone it weighs more than all the rest.
const AWAY: Duration = Duration::from_secs(60);
const PHOTOS_KEPT: usize = 400;
const CHECKS_KEPT: usize = 300;
/// After the server didn't answer, before a sender's picture is asked for again.
const PHOTO_AGAIN: Duration = Duration::from_secs(60);

impl App {
    pub fn new(store: Arc<Store>) -> Result<Rc<App>, Box<dyn std::error::Error>> {
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(3).enable_all().build()?;
        let i = store.load();
        language::set(i.language.as_deref());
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
        f.set_menu_width(i.menu_width);
        f.set_list_width(i.list_width);
        f.window().set_size(slint::LogicalSize::new(i.window.0 as f32, i.window.1 as f32));
        f.global::<I>().on_of(|n| themes::glyph(&n));
        f.global::<T>().on_translate(|k, _| language::compose(&k, &[]).into());
        let a = Rc::new(App {
            f,
            api: Arc::new(Api::new(store.clone())),
            kept: Arc::new(crate::kept::Kept::new(store.clone())),
            store,
            stash,
            rt,
            p: Default::default(),
            invoice: Default::default(),
            rows: Default::default(),
            model,
            marked: Default::default(),
            upload: Cell::new(false),
            to_reload: Cell::new(false),
            shut: Default::default(),
            opened: Default::default(),
            read: Default::default(),
            other_way: Cell::new(false),
            checker: Default::default(),
            page: Page::default(),
            photo: Default::default(),
            gates: Arc::new(tokio::sync::Semaphore::new(4)),
            menu: Default::default(),
            question: Default::default(),
            notice: Default::default(),
            notice_also: Default::default(),
            notice_timer: Timer::default(),
            search_timer: Timer::default(),
            lookup: Cell::new(0),
            certificate: Default::default(),
            move_step: Cell::new(None),
            folders_shown,
            groups: Default::default(),
            notes: Default::default(),
            word,
            scale: Cell::new(1.0),
            pc_tint: Cell::new(None),
            photo_bytes: Default::default(),
            missed: Cell::new(false),
            away_since: Cell::new(None),
            refresh_timer: Timer::default(),
        });
        APP.with(|x| {
            let _ = x.set(a.clone());
        });
        a.arrange();
        a.colors();
        a.wire();
        Ok(a)
    }
    /// Off the window's thread, then back on it.
    pub fn run<T: Send + 'static>(
        &self,
        work: impl Future<Output = Outcome<T>> + Send + 'static,
        after: impl FnOnce(&Rc<App>, Outcome<T>) + Send + 'static,
    ) {
        self.rt.spawn(async move {
            let r = work.await;
            then(move |a| {
                if matches!(r, Err(Error::GoneOut)) {
                    a.gone_out()
                }
                after(a, r)
            })
        });
    }
    /// A request whose answer isn't looked at closely: only what went wrong is said.
    pub fn submit(
        &self,
        method: &'static str,
        route: String,
        v: Value,
        after: impl FnOnce(&Rc<App>, Value) + Send + 'static,
    ) {
        let api = self.api.clone();
        self.run(async move { api.submit(method, &route, v).await }, |a, r| match r {
            Ok(v) => after(a, v),
            Err(e) => a.mistake(&e),
        });
    }
    pub fn mistake(&self, e: &Error) {
        if *e != Error::GoneOut {
            self.say(&e.explain())
        }
    }
    pub fn say(&self, t: &str) {
        self.notify(t, None)
    }
    pub fn notify(&self, t: &str, action: Option<(String, Run)>) {
        let s = if action.is_some() { 9 } else { 5 };
        self.notify_for(t, action, s)
    }
    pub fn notify_for(&self, t: &str, action: Option<(String, Run)>, duration: u64) {
        let (label, run) = match action {
            Some((n, f)) => (n, Some(f)),
            None => (String::new(), None),
        };
        *self.notice.borrow_mut() = run;
        *self.notice_also.borrow_mut() = None;
        self.f.set_notice(Notice { caption: t.into(), action: label.into(), also: "".into() });
        self.f.set_notice_open(true);
        self.notice_timer
            .start(TimerMode::SingleShot, Duration::from_secs(duration), || with(|a| a.f.set_notice_open(false)));
    }
    /// A message about to leave: the seconds go by until then, and it can still be stopped, or sent right away.
    pub fn notify_leaving(&self, leaves: Instant, stop: (String, Run), now: (String, Run)) {
        let left = move || leaves.saturating_duration_since(Instant::now());
        self.notify_for(&crate::wait::said(left()), Some(stop), 1);
        self.f.set_notice(Notice { also: now.0.into(), ..self.f.get_notice() });
        *self.notice_also.borrow_mut() = Some(now.1);
        self.notice_timer.start(TimerMode::Repeated, Duration::from_millis(250), move || {
            with(|a| {
                if left().is_zero() {
                    a.notice_timer.stop();
                    return a.f.set_notice_open(false);
                }
                let (n, t) = (a.f.get_notice(), SharedString::from(crate::wait::said(left())));
                if n.caption != t {
                    a.f.set_notice(Notice { caption: t, ..n })
                }
            })
        });
    }
    pub fn ask(&self, heading: &str, explain: &str, yes: &str, danger: bool, run: impl FnOnce(&Rc<App>) + 'static) {
        *self.question.borrow_mut() = Some(Box::new(run));
        self.f.set_question(heading.into());
        self.f.set_question_text(explain.into());
        self.f.set_question_yes(yes.into());
        self.f.set_question_danger(danger);
        self.f.set_question_open(true);
    }
    pub fn open_menu(&self, x: f32, y: f32, entries: Vec<PopupEntry>, chosen: impl FnOnce(&Rc<App>, &str) + 'static) {
        if entries.is_empty() {
            return;
        }
        *self.menu.borrow_mut() = Some(Box::new(chosen));
        self.f.set_menu(model(entries));
        self.f.set_menu_x(x);
        self.f.set_menu_y(y);
        self.f.set_menu_is_open(true);
    }
}
/// Goes to the network's thread and back without being touched there.
struct OnlyHere<T>(T);
unsafe impl<T> Send for OnlyHere<T> {}
pub fn entry(id: &str, glyph: &str, label: String) -> PopupEntry {
    PopupEntry {
        id: id.into(),
        glyph: glyph.into(),
        label: label.into(),
        hint: "".into(),
        red: false,
        tick: false,
        tint: NOTHING,
    }
}
pub fn on_disk(e: std::io::Error) -> Error {
    Error::Server { caption: e.to_string(), status: 0, expired: false, code: false }
}
fn icon_usage(u: &str) -> &'static str {
    match u {
        "inbox" => "i_inbox",
        "sent" => "i_send",
        "drafts" => "i_drafts",
        "archive" => "i_archive",
        "all" => "i_all",
        "junk" => "i_spam",
        "trash" => "i_delete",
        "flagged" => "i_star",
        "snoozed" => "i_alarm",
        _ => "i_folder",
    }
}
async fn page(api: &Api, route: &str) -> Outcome<state::Page> {
    let v = api.load(route).await?;
    serde_json::from_value(v).map_err(|e| Error::Server {
        caption: e.to_string(),
        status: 0,
        expired: false,
        code: false,
    })
}
fn row_key(r: &Row) -> String {
    format!("{:?}", r.lead.mail_ref)
}
impl Moving for ListRow {
    fn key(&self) -> String {
        self.key.to_string()
    }
    fn fresh(&mut self) -> &mut bool {
        &mut self.fresh
    }
    fn leaving(&mut self) -> &mut bool {
        &mut self.leaving
    }
}
impl Moving for FolderEntry {
    fn key(&self) -> String {
        format!("{} {} {}", self.variant, self.id, self.mail_folder)
    }
    fn fresh(&mut self) -> &mut bool {
        &mut self.fresh
    }
    fn leaving(&mut self) -> &mut bool {
        &mut self.leaving
    }
}
