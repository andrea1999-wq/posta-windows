//! Writing a message: new, a reply, forwarded, or a draft taken up again. The same steps as web/src/writing/components/Composer.tsx.
//! The fields are in the window (ui/compose.slint); the text is in a web view of its own, with `editor.js` as its only script.
use crate::{MainWindow, Chip, Ready, panel::{Panel, Field, choice}, Suggestion, api::{Error, Outcome, q}, app::{App, Run, with, model, then, entry}, uploads::{self, Link}, conversations::{Person, MailRef, Row}, recipients as dest, document::{self, Way}, events, file, sheet::{self, Card, list, s}, state, themes, dates};
use regex::Regex;
use serde_json::{Value, json};
use slint::{ComponentHandle, Timer, TimerMode};
use std::{cell::RefCell, collections::HashMap, path::PathBuf, rc::Rc, sync::{Arc, LazyLock, atomic::{AtomicBool, Ordering}}, time::{Duration, Instant}};
use wry::{DragDropEvent, NewWindowResponse, WebView, WebViewBuilder};
use crate::page::{HITS, Spot, spot, move_to};

const EVERY: Duration = Duration::from_secs(10);
#[derive(Clone, Debug, PartialEq)]
struct Newer { via: PathBuf, label: String, weight: u64 }
struct Rises { how_many: usize, weight: u64, done_all: u64, still: Arc<AtomicBool> }
/// What the message starts from.
#[derive(Clone, Debug, Default, PartialEq)]
struct Start { mailbox: String, a: String, cc: String, ccn: String, subject_line: String, html: String, answers: Option<String>, chain: Vec<Value>, draft: Option<Value>, forwarded: Option<Value>, reply_to_of: Option<Value>, old: Vec<Value>, lacking: Vec<String> }
/// Which choice ("" for none) and what was written in the fields.
type Answer = Box<dyn FnOnce(&Rc<App>, &str, &Value)>;
#[derive(Default)]
struct State {
    round: u64, i: Start, /** The text as the page last said it. */ html: String, ready: bool, sending: bool, resumed: bool,
    /** As it was at the start, or at the last draft saved. */ before: String, /** As it was at the last automatic save. */ saved: String, latest: Option<Instant>,
    /** Its automatic save on the server. */ id: String, new_all: Vec<Newer>, linked: Vec<Link>, /** In no draft and no message sent. */ orphans: Vec<String>, rises: Option<Rises>, pixel: i32,
    /** Bytes the attachments can weigh in all with each mailbox; an older server doesn't say it. */ limits: HashMap<String, i64>,
    field: String, found: Vec<Person>, search: u64, waiting: Option<(u64, Box<dyn FnOnce(&Rc<App>)>)>, readings: u64,
    /** The recipients already in their boxes: To, Cc, Bcc. What is being written after them is in the window. */ chips: [Vec<String>; 3],
    /** What to do with the answer to the menu or question open over the text. */ panel: Option<(u64, Answer)>,
}
struct Editore { v: WebView, place: Spot, yes: bool, hits: u8 }
thread_local! {
    static S: RefCell<Option<State>> = const { RefCell::new(None) };
    static V: RefCell<Option<Editore>> = const { RefCell::new(None) };
    static T: (Timer, Timer) = Default::default();
}
fn st<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> { S.with_borrow_mut(|s| s.as_mut().map(f)) }
fn js(t: &str) { V.with_borrow(|v| if let Some(v) = v && let Err(e) = v.v.evaluate_script(t) { eprintln!("editore: {e}") }) }
fn text_js(t: &str) -> String { Value::from(t).to_string() }
fn at_random() -> String {
    use ring::rand::SecureRandom;
    let mut b = [0u8; 16]; ring::rand::SystemRandom::new().fill(&mut b).expect("numeri a caso");
    b[6] = b[6] & 15 | 64; b[8] = b[8] & 63 | 128;
    let h: String = b.iter().map(|x| format!("{x:02x}")).collect();
    format!("{}-{}-{}-{}-{}", &h[..8], &h[8..12], &h[12..16], &h[16..20], &h[20..])
}

// ---- what a message starts from ----

fn people(d: &Value, k: &str) -> Vec<Person> { serde_json::from_value(d[k].clone()).unwrap_or_default() }
fn in_row(l: &[Person]) -> String { l.iter().map(dest::whole).collect::<Vec<_>>().join(", ") }
fn in_rows(t: &str) -> String { document::caption(t).replace("\r\n", "\n").replace('\n', "<br>") }
fn signature_html(f: &str) -> String { if f.trim().is_empty() { String::new() } else { format!("<div data-firma=\"\">-- <br>{}</div>", in_rows(f.trim())) } }
fn signature_of(p: &Value, mailbox: &str) -> String { p["signatures"][mailbox].as_str().or_else(|| p["signature"].as_str()).unwrap_or("").into() }
/// The line announcing the pixel applies to that send, not to a resumed draft or a quote.
fn original(d: &Value) -> String {
    static NOTICE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r#"<p\b[^>]*\bclass="posta-avviso"[^>]*>[^<]*</p>"#).expect("avviso"));
    match d["html"].as_str() { Some(h) => NOTICE.replace_all(h, "").into_owned(), None => in_rows(s(d, "text")) }
}
fn with_prefix(p: &str, o: &str) -> String {
    static RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(re|aw|sv|antw|r|rif)\s*:").expect("re"));
    static FWD: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^\s*(fwd?|wg|vs|i|inoltro)\s*:").expect("fwd"));
    if if p == "Re" { RE.is_match(o) } else { FWD.is_match(o) } { o.into() } else { format!("{p}: {o}") }
}
fn ref_of(d: &Value) -> Value { json!(serde_json::from_value::<MailRef>(d.clone()).unwrap_or_default()) }
fn to_attach(d: &Value) -> Vec<Value> { list(&d["attachments"]).into_iter().filter(|a| a["inline"] != true).collect() }
fn answer(way: &str, d: &Value, my: &str, sign_off: &str) -> Start {
    let (senders, a0, o) = (people(d, "from"), people(d, "to"), s(d, "subject"));
    let mut chain = list(&d["references"]); if d["messageId"].is_string() { chain.push(d["messageId"].clone()) }
    let moment = dates::instant(s(d, "date")).map(dates::whole_one).unwrap_or_default();
    let mut i = Start { mailbox: s(d, "accountId").into(), chain, ..Default::default() };
    let above = format!("<p><br></p>{}", signature_html(sign_off));
    if way == "inoltra" {
        let mut t = vec![format!("---------- {} ----------", tr!("Messaggio inoltrato")), format!("{}: {}", tr!("Da"), in_row(&senders)), format!("{}: {moment}", tr!("Data")), format!("{}: {o}", tr!("Oggetto")), format!("{}: {}", tr!("A"), in_row(&a0))];
        let cc = in_row(&people(d, "cc")); if !cc.is_empty() { t.push(format!("Cc: {cc}")) }
        i.subject_line = with_prefix("Fwd", o); i.forwarded = Some(ref_of(d)); i.old = to_attach(d);
        i.html = format!("{above}<p>{}</p><div>{}</div>", t.iter().map(|x| document::caption(x)).collect::<Vec<_>>().join("<br>"), original(d));
        return i;
    }
    let own = senders.iter().any(|p| p.address.eq_ignore_ascii_case(my));
    let first_ones = match people(d, "replyTo") { l if l.is_empty() => senders.clone(), l => l };
    let mut seen_ones = vec![my.to_lowercase()];
    let mut alone_ones = |l: Vec<Person>| l.into_iter().filter(|p| { let k = p.address.to_lowercase(); let yes = !seen_ones.contains(&k); if yes { seen_ones.push(k) } yes }).collect::<Vec<_>>();
    // Replying to one's own message: to those it was for.
    let a = if way == "tutti" { alone_ones(if own { a0 } else { [first_ones.clone(), a0].concat() }) } else if own { a0 } else { first_ones.clone() };
    if way == "tutti" { i.cc = dest::written_all(&alone_ones(people(d, "cc"))) }
    i.a = dest::written_all(if a.is_empty() { &first_ones } else { &a });
    i.subject_line = with_prefix("Re", o); i.answers = d["messageId"].as_str().map(Into::into); i.reply_to_of = Some(ref_of(d));
    i.html = format!("{above}<p>{}</p><blockquote type=\"cite\">{}</blockquote>", document::caption(&tr!("{0}, {1} ha scritto:", moment, senders.first().map_or_else(|| tr!("qualcuno"), dest::whole))), original(d));
    i
}
fn from_draft(d: &Value) -> Start {
    let f = |k: &str| dest::written_all(&people(d, k));
    Start { mailbox: s(d, "accountId").into(), a: f("to"), cc: f("cc"), ccn: f("bcc"), subject_line: s(d, "subject").into(), html: original(d), answers: d["inReplyTo"].as_str().map(Into::into), chain: list(&d["references"]), draft: Some(ref_of(d)), forwarded: Some(ref_of(d)), old: to_attach(d), ..Default::default() }
}
/// What the automatic save had kept. The files chosen then have to be attached again.
fn from_autosave(d: &Value) -> Start {
    let x = |k: &str| Some(d[k].clone()).filter(Value::is_object);
    Start { mailbox: s(d, "accountId").into(), a: s(d, "to").into(), cc: s(d, "cc").into(), ccn: s(d, "bcc").into(), subject_line: s(d, "subject").into(), html: s(d, "html").into(), answers: d["inReplyTo"].as_str().map(Into::into), chain: list(&d["references"]), draft: x("replaceDraft"), forwarded: x("forwardFrom"), reply_to_of: x("answering"), old: list(&d["forwardAttachments"]), lacking: list(&d["files"]).iter().filter_map(|f| f.as_str().map(Into::into)).collect() }
}
/// "mailto:a@b.c?subject=…": plain text, whatever is in it.
fn from_mailto(u: &str, sign_off: &str) -> Start {
    let free = |t: &str| { let (b, mut o, mut i) = (t.as_bytes(), vec![], 0); while i < b.len() { match (b[i], t.get(i + 1..i + 3).and_then(|h| u8::from_str_radix(h, 16).ok())) { (b'%', Some(x)) => { o.push(x); i += 3 } (x, _) => { o.push(x); i += 1 } } } String::from_utf8_lossy(&o).into_owned() };
    let u = if u.get(..7).is_some_and(|x| x.eq_ignore_ascii_case("mailto:")) { &u[7..] } else { u };
    let (a, remainder) = u.split_once('?').unwrap_or((u, ""));
    let mut i = Start { a: free(a), ..Default::default() };
    let mut body = String::new();
    for p in remainder.split('&') {
        let (k, v) = p.split_once('=').unwrap_or((p, "")); let v = free(v);
        let row = || v.split(['\r', '\n']).collect::<Vec<_>>().join(" ");
        match k.to_lowercase().as_str() { "to" => { if !i.a.is_empty() { i.a += ", " } i.a += &row() } "cc" => i.cc = row(), "bcc" => i.ccn = row(), "subject" => i.subject_line = row(), "body" => body = v, _ => {} }
    }
    i.a = i.a.replace(['\r', '\n'], " "); if !i.a.trim().is_empty() { i.a = dest::clean(&i.a) + ", " }
    i.html = if body.is_empty() { "<p><br></p>".into() } else { format!("<p>{}</p>", in_rows(&body)) } + &signature_html(sign_off);
    i
}

// ---- opening ----

pub fn is_open() -> bool { S.with_borrow(|s| s.is_some()) }
/// Another message is being written: it isn't thrown away for a new one.
fn free(a: &Rc<App>) -> bool {
    if a.f.get_screen() != "posta" { return false }
    if !is_open() { return true }
    if touched(a) || st(|s| s.sending || !s.ready).unwrap_or(false) { a.of(&tr!("Prima finisci il messaggio che stai scrivendo.")); return false }
    leave(a); true
}
fn preferences(a: &App) -> Value { a.p.borrow().io["preferences"].clone() }
fn current_mailbox(a: &App) -> Option<String> { let p = a.p.borrow(); p.place.mailbox.clone().filter(|c| p.mailboxes.iter().any(|x| x.id == *c)).or_else(|| p.mailboxes.first().map(|c| c.id.clone())) }
pub fn newer(a: &Rc<App>) { if free(a) { let c = current_mailbox(a).unwrap_or_default(); let html = format!("<p><br></p>{}", signature_html(&signature_of(&preferences(a), &c))); begin(a, Start { mailbox: c, html, ..Default::default() }, None) } }
pub fn to_whom(a: &Rc<App>, mailto: &str) { if free(a) { let c = current_mailbox(a).unwrap_or_default(); let i = from_mailto(mailto, &signature_of(&preferences(a), &c)); begin(a, Start { mailbox: c, ..i }, None) } }
pub fn draft(a: &Rc<App>, mail_ref: &MailRef) { from_message(a, mail_ref.clone(), from_draft_of) }
fn from_draft_of(_: &App, d: &Value) -> Start { from_draft(d) }
pub fn reply(a: &Rc<App>, id: &str, r: &Row) {
    // The message open in the conversation, or the last of the row.
    let mail_ref = a.current().filter(|c| r.has(c)).unwrap_or_else(|| r.lead.mail_ref.clone());
    fn ago(a: &App, d: &Value, way: &str) -> Start { let c = s(d, "accountId"); let my = a.p.borrow().mailboxes.iter().find(|x| x.id == c).map(|x| x.email.clone()).unwrap_or_default(); answer(way, d, &my, &signature_of(&preferences(a), c)) }
    from_message(a, mail_ref, match id { "tutti" => |a, d| ago(a, d, "tutti"), "inoltra" => |a, d| ago(a, d, "inoltra"), _ => |a, d| ago(a, d, "rispondi") })
}
fn from_message(a: &Rc<App>, mail_ref: MailRef, how: fn(&App, &Value) -> Start) {
    if !free(a) { return }
    let round = placeholder(a);
    let api = a.api.clone();
    // To quote it nothing is downloaded from outside; the pictures already seen are there all the same (server 1.20).
    a.run(async move { let mut d = api.load(&format!("api/message?{}&remote=0", state::asked_for(&mail_ref))).await?; crate::app::embed(&api, &mail_ref, &mut d).await; Ok(d) }, move |a, r| {
        if st(|s| s.round) != Some(round) { return }
        match r { Ok(d) => { let i = how(a, &d); fill(a, i) } Err(e) => { via(a); a.mistake(&e) } }
    });
}
/// At the start: what was being written when the program was closed or the computer stopped.
pub fn resume(a: &Rc<App>) {
    let Some(id) = a.store.load().a_meta else { return };
    if is_open() { return }
    let (api, id2) = (a.api.clone(), id.clone());
    a.run(async move { api.load(&format!("api/autosaves/{}", q(&id2))).await }, move |a, r| match r {
        Ok(d) => { if is_open() || a.f.get_screen() != "posta" { return } begin(a, from_autosave(&d), Some(id)); a.of(&tr!("Ecco il messaggio che stavi scrivendo.")) }
        // Sent or thrown away from elsewhere.
        Err(Error::Server { status: 400..=499, .. }) => a.store.change(|i| i.a_meta = None),
        Err(_) => {}
    });
}
fn begin(a: &Rc<App>, i: Start, resumed: Option<String>) {
    placeholder(a);
    if let Some(id) = resumed { st(|s| { s.id = id; s.resumed = true }); }
    fill(a, i)
}
fn placeholder(a: &Rc<App>) -> u64 {
    thread_local!(static ROUND: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    let round = ROUND.get() + 1; ROUND.set(round);
    V.set(None);
    S.set(Some(State { round, id: at_random(), ..Default::default() }));
    let f = &a.f;
    sheet::close(a); f.set_search_open(false); f.set_menu_is_open(false);
    for x in [MainWindow::set_s_a, MainWindow::set_s_cc, MainWindow::set_s_ccn, MainWindow::set_s_subject, MainWindow::set_s_state, MainWindow::set_s_weight, MainWindow::set_s_from] { x(f, "".into()) }
    f.set_s_title(tr!("Nuovo messaggio").into()); f.set_s_more(false); f.set_s_frozen(true); f.set_s_ready(false); f.set_s_pixel(0); f.set_s_suggestions(model(vec![])); f.set_s_attachments(model(vec![])); f.set_s_veil(0);
    for x in [MainWindow::set_s_a_chips, MainWindow::set_s_cc_chips, MainWindow::set_s_ccn_chips] { x(f, model(vec![])) }
    f.set_s_eye(preferences(a)["askTracking"] == false);
    f.set_composing(true);
    round
}
fn fill(a: &Rc<App>, mut i: Start) {
    { let p = a.p.borrow(); if !p.mailboxes.iter().any(|c| c.id == i.mailbox) { i.mailbox = p.mailboxes.first().map(|c| c.id.clone()).unwrap_or_default() } }
    if i.mailbox.is_empty() { via(a); return a.of(&tr!("Aggiungi una casella di posta per cominciare.")) }
    let f = &a.f;
    for (k, t) in [("a", &i.a), ("cc", &i.cc), ("ccn", &i.ccn)] { put_people(a, k, dest::pieces(t), "") }
    f.set_s_subject(i.subject_line.as_str().into()); f.set_s_more(!i.cc.is_empty() || !i.ccn.is_empty());
    heading(a);
    if !i.lacking.is_empty() { a.of(&tr!("Riallega questi file: {0}", i.lacking.join(", "))) }
    st(|s| { s.html = i.html.clone(); s.i = i });
    of_mailbox(a); draw(a);
    // From here the page is made (`segui`); once ready it says so.
    f.set_s_ready(true);
}
fn heading(a: &App) { let o = a.f.get_s_subject(); a.f.set_s_title(if o.trim().is_empty() { tr!("Nuovo messaggio").into() } else { o }) }
fn name_of_sender(c: &state::Mailbox) -> String { let n = c.display_name.trim(); if n.is_empty() { c.email.clone() } else { format!("{n} <{}>", c.email) } }
fn of_mailbox(a: &Rc<App>) {
    let Some(id) = st(|s| s.i.mailbox.clone()) else { return };
    let n = a.p.borrow().mailboxes.iter().find(|c| c.id == id).map(name_of_sender).unwrap_or_default();
    a.f.set_s_from(n.into());
    if st(|s| s.limits.contains_key(&id)).unwrap_or(true) { return draw(a) }
    let (api, id2) = (a.api.clone(), id.clone());
    a.run(async move { api.load(&format!("api/send-limit?accountId={}", q(&id2))).await }, move |a, r| if let Ok(v) = r { st(|s| s.limits.insert(id, v["files"].as_i64().unwrap_or(-1))); draw(a) });
}

// ---- the page with the text ----

/// Called at every turn of the window.
pub fn follow(a: &Rc<App>) {
    let f = &a.f;
    let Some((round, html)) = S.with_borrow(|s| s.as_ref().map(|s| (s.round, (!s.ready).then(|| s.html.clone())))) else { return };
    let k = f.window().scale_factor();
    let (yes, place) = (f.get_editor_visible(), (f.get_editor_x() * k, f.get_editor_y() * k, f.get_editor_w() * k, f.get_editor_h() * k));
    if V.with_borrow(|v| v.is_none()) {
        let Some(html) = html.filter(|_| yes && place.2 > 10.0) else { return };
        // Until the page answers there is nothing else to do: it's made only once.
        match create(a, round, place, &html) { Ok(v) => V.set(Some(Editore { v, place, yes, hits: HITS })), Err(e) => { eprintln!("editore: {e}"); via(a); a.of(&tr!("Qui manca il componente per mostrare le pagine (WebView2 o WebKitGTK).")) } }
        return;
    }
    V.with_borrow_mut(|v| if let Some(v) = v {
        if yes && (v.hits > 0 || place != v.place) { move_to(&v.v, place); v.place = place; v.hits = v.hits.saturating_sub(1) }
        if yes != v.yes { let _ = v.v.set_visible(yes); v.yes = yes; v.hits = HITS; if !yes { let _ = v.v.focus_parent(); } }
    });
    if st(|s| s.ready && !s.sending && s.latest.is_none_or(|t| t.elapsed() > EVERY)).unwrap_or(false) { st(|s| s.latest = Some(Instant::now())); autosave(a) }
}
fn create(a: &Rc<App>, round: u64, place: Spot, html: &str) -> wry::Result<WebView> {
    let i = a.store.load();
    let t = a.theme();
    let page = document::document(html, "body>p{margin:0 0 .35em}", if t.dark { Way::Dark } else { Way::Light }, false, &t.sheet(), i.text_zoom());
    WebViewBuilder::new().with_bounds(spot(place)).with_incognito(true).with_devtools(false).with_focused(false).with_hotkeys_zoom(false).with_back_forward_navigation_gestures(false).with_html(page)
        .with_initialization_script(include_str!("editor.js"))
        .with_ipc_handler(move |r| { let t = r.into_body(); then(move |a| arrived(a, round, &t)) })
        .with_navigation_handler(|u| u.starts_with("about:") || u.starts_with("data:"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_drag_drop_handler(|e| { if let DragDropEvent::Drop { paths, .. } = e { then(move |a| add(a, paths)) } true })
        .build_as_child(&a.f.window().window_handle())
}
fn focus(a: &App, k: &str) { pressed(); a.f.invoke_s_focus(k.into()) }
/// The window was pressed: the keyboard goes back from the page to it. Neither Windows nor X11 do it by themselves.
pub fn pressed() { V.with_borrow(|v| if let Some(v) = v { let _ = v.v.focus_parent(); }) }
fn arrived(a: &Rc<App>, round: u64, t: &str) {
    if st(|s| s.round) != Some(round) { return }
    let v: Value = serde_json::from_str(t).unwrap_or_default();
    match s(&v, "t") {
        "pronto" => {
            st(|s| { s.html = v["v"].as_str().unwrap_or("").into(); s.ready = true; s.latest = Some(Instant::now()) });
            a.f.set_s_frozen(false);
            let now = fingerprint(a); st(|s| { s.saved = now.clone(); s.before = now });
            if field(a, "a").is_empty() { focus(a, "a") } else { in_text() }
        }
        "html" => { st(|s| s.html = v["v"].as_str().unwrap_or("").into()); }
        "letto" => { let f = st(|s| { if s.waiting.as_ref().is_none_or(|x| Some(x.0) != v["v"]["n"].as_u64()) { return None } s.html = v["v"]["html"].as_str().unwrap_or("").into(); s.waiting.take() }).flatten(); if let Some((_, f)) = f { f(a) } }
        "scelto" => { let v = &v["v"]; answered(a, v["n"].as_u64(), s(v, "id"), &v["v"]) }
        "tasto" => tap(a, s(&v, "v"), 0.0, 0.0),
        _ => {}
    }
}
fn in_text() { V.with_borrow(|v| if let Some(v) = v { let _ = v.v.focus(); }); js("posta.fuoco()") }
/// Before sending or saving: the text as it is now, down to the last letter.
fn with_text(f: impl FnOnce(&Rc<App>) + 'static) {
    let Some(n) = st(|s| { s.readings += 1; s.waiting = Some((s.readings, Box::new(f))); s.readings }) else { return };
    js(&format!("posta.leggi({n})"));
    T.with(|t| t.0.start(TimerMode::SingleShot, Duration::from_secs(4), move || with(|a| if st(|s| s.waiting.as_ref().is_some_and(|x| x.0 == n) && s.waiting.take().is_some()).unwrap_or(false) { stop(a, false); a.of(&tr!("Il testo non risponde: riprova.")) })));
}

// ---- the fields ----

fn nth(k: &str) -> usize { match k { "a" => 0, "cc" => 1, _ => 2 } }
/// What is still being written in a field, after its boxes.
fn typed(a: &App, k: &str) -> String { match k { "a" => a.f.get_s_a(), "cc" => a.f.get_s_cc(), _ => a.f.get_s_ccn() }.into() }
/// The recipients of a field, as the server reads them.
fn field(a: &App, k: &str) -> String { let mut l = st(|s| s.chips[nth(k)].clone()).unwrap_or_default(); l.push(typed(a, k)); dest::clean(&l.join(", ")) }
fn put_people(a: &App, k: &str, l: Vec<String>, rest: &str) {
    let chips = model(l.iter().map(|x| { let p = dest::load(x); Chip { label: p.view().into(), address: p.address.as_str().into(), wrong: !dest::is_valid(&p.address) } }).collect());
    let t = rest.into();
    match k { "a" => { a.f.set_s_a_chips(chips); a.f.set_s_a(t) } "cc" => { a.f.set_s_cc_chips(chips); a.f.set_s_cc(t) } _ => { a.f.set_s_ccn_chips(chips); a.f.set_s_ccn(t) } }
    st(|s| s.chips[nth(k)] = l);
}
fn chips(k: &str) -> Vec<String> { st(|s| s.chips[nth(k)].clone()).unwrap_or_default() }
/// What was being written becomes a box too.
fn finish(a: &App, k: &str) { let t = typed(a, k); if !t.trim().is_empty() { let mut l = chips(k); l.extend(dest::pieces(&t)); put_people(a, k, l, "") } }
fn fields(a: &App) -> [String; 4] { [field(a, "a"), field(a, "cc"), field(a, "ccn"), a.f.get_s_subject().into()] }
fn fingerprint(a: &App) -> String { let c = fields(a).join("\0"); st(|s| format!("{c}\0{}\0{}\0{}\0{}", s.i.mailbox, s.html, s.i.old.len(), s.new_all.iter().map(|n| n.label.as_str()).collect::<Vec<_>>().join("/"))).unwrap_or_default() }
fn touched(a: &App) -> bool { let now = fingerprint(a); st(|s| s.ready && (s.resumed || now != s.before)).unwrap_or(false) }
fn without_suggestions(a: &App) { st(|s| { s.search += 1; s.found.clear() }); a.f.set_s_suggestions(model(vec![])) }
pub fn written(a: &Rc<App>, k: &str, t: &str) {
    if k == "oggetto" { return heading(a) }
    let (done, rest) = dest::take(t);
    if !done.is_empty() { let mut l = chips(k); l.extend(done); put_people(a, k, l, &rest); focus(a, k) }
    let word = rest.trim().to_string();
    if word.is_empty() { return without_suggestions(a) }
    let Some(round) = st(|s| { s.field = k.into(); s.search += 1; s.search }) else { return };
    T.with(|x| x.1.start(TimerMode::SingleShot, Duration::from_millis(140), move || { let word = word.clone(); with(|a| {
        let api = a.api.clone();
        a.run(async move { api.load(&format!("api/recipients?q={}", q(&word))).await }, move |a, r| {
            if st(|s| s.search) != Some(round) { return }
            // Those already in the field aren't proposed again.
            let already: Vec<String> = ["a", "cc", "ccn"].iter().flat_map(|k| chips(k)).collect::<Vec<_>>().iter().map(|x| dest::load(x).address.to_lowercase()).collect();
            let l: Vec<Person> = r.ok().and_then(|v| serde_json::from_value(v).ok()).unwrap_or_default();
            let l: Vec<Person> = l.into_iter().filter(|p| !already.contains(&p.address.to_lowercase())).take(5).collect();
            a.f.set_s_suggestions(model(l.iter().map(|p| Suggestion { variant: "contatto".into(), caption: p.view().into(), hint: if p.name.trim().is_empty() { "".into() } else { p.address.as_str().into() }, initials: themes::initials(p.view()).into(), tint: themes::tint_of(&p.address), ..Default::default() }).collect()));
            st(|s| s.found = l);
        });
    }) }));
}
pub fn contact(a: &Rc<App>, addr: &str) {
    let Some((k, p)) = st(|s| (s.field.clone(), s.found.iter().find(|p| p.address == addr).cloned())) else { return };
    let p = p.unwrap_or_else(|| dest::load(addr));
    let mut l = chips(&k); l.push(dest::whole(&p)); put_people(a, &k, l, "");
    without_suggestions(a); focus(a, &k);
}
pub fn remove(a: &Rc<App>, n: usize) {
    let link = st(|s| {
        let (v, x, l) = (s.i.old.len(), s.new_all.len(), s.linked.len());
        if n < v { s.i.old.remove(n); None } else if n < v + x { s.new_all.remove(n - v); None } else if n < v + x + l { let l = s.linked.remove(n - v - x); s.orphans.retain(|o| *o != l.id); Some(l) } else { if let Some(c) = &s.rises { c.still.store(true, Ordering::Relaxed) } None }
    }).flatten();
    if let Some(l) = link { js(&format!("posta.togliLink({})", text_js(&l.url))); let api = a.api.clone(); a.rt.spawn(async move { uploads::remove(&api, &l.id).await }); }
    draw(a);
}
fn weight(s: &State) -> i64 { s.i.old.iter().map(|x| x["size"].as_i64().unwrap_or(0).max(0)).sum::<i64>() + s.new_all.iter().map(|x| x.weight as i64).sum::<i64>() }
fn limit(s: &State) -> Option<i64> { s.limits.get(&s.i.mailbox).copied().filter(|m| *m >= 0) }
fn draw(a: &App) {
    let Some((l, t, too_much)) = st(|s| {
        let p = |label: String, weight: String, variant: &str| Ready { label: label.into(), weight: weight.into(), glyph: file::glyph(variant).into() };
        let mut l: Vec<Ready> = s.i.old.iter().map(|x| p(sheet::s(x, "filename").into(), file::weight(x["size"].as_i64().unwrap_or(0)), sheet::s(x, "mimeType"))).collect();
        l.extend(s.new_all.iter().map(|x| p(x.label.clone(), file::weight(x.weight as i64), file::variant(&x.label))));
        let with_weight = !l.is_empty();
        l.extend(s.linked.iter().map(|x| Ready { glyph: "i_link".into(), ..p(format!("{} · {}", x.label, x.drive), file::weight(x.weight as i64), "") }));
        if let Some(c) = &s.rises { l.push(Ready { glyph: "i_outbox".into(), ..p(if c.how_many == 1 { tr!("Carico il file…") } else { tr!("Carico {0} file…", c.how_many) }, format!("{}%", c.done_all * 100 / c.weight.max(1)), "") }) }
        let (now, max) = (weight(s), limit(s));
        (l, max.filter(|_| with_weight).map(|m| tr!("{0} su {1} al massimo", file::weight(now), file::weight(m))).unwrap_or_default(), max.is_some_and(|m| now > m))
    }) else { return };
    a.f.set_s_attachments(model(l)); a.f.set_s_weight(t.into()); a.f.set_s_too_heavy(too_much);
}

// ---- menus and questions over the text ----

/// `at`: where in the window the button is, for a menu.
fn panel(a: &Rc<App>, at: f32, p: Panel, f: impl FnOnce(&Rc<App>, &str, &Value) + 'static) {
    let Some(n) = st(|s| { s.readings += 1; s.panel = Some((s.readings, Box::new(f))); s.readings }) else { return };
    without_suggestions(a);
    a.f.set_s_veil(if p.menu { 1 } else { 2 });
    js(&format!("posta.pannello({n},{},{},{})", a.f.window().scale_factor(), at - a.f.get_editor_x(), text_js(&p.html(a.tints()))));
    V.with_borrow(|v| if let Some(v) = v { let _ = v.v.focus(); });
}
fn answered(a: &Rc<App>, n: Option<u64>, id: &str, v: &Value) {
    let Some(f) = st(|s| if s.panel.as_ref().is_some_and(|p| Some(p.0) == n) { s.panel.take() } else { None }).flatten() else { return };
    a.f.set_s_veil(0);
    (f.1)(a, id, v)
}

// ---- files ----

pub fn add(a: &Rc<App>, vie: Vec<PathBuf>) {
    if !st(|s| s.ready && !s.sending).unwrap_or(false) { return }
    let chosen_ones: Vec<Newer> = vie.into_iter().filter_map(|via| { let m = std::fs::metadata(&via).ok().filter(|m| m.is_file())?; Some(Newer { label: via.file_name()?.to_string_lossy().into_owned(), weight: m.len(), via }) }).collect();
    let Some((outside, max)) = st(|s| {
        let max = limit(s);
        let well = uploads::come_in(&chosen_ones.iter().map(|x| x.weight).collect::<Vec<_>>(), weight(s) as u64, max.map(|m| m as u64));
        let mut outside = vec![];
        for (x, yes) in chosen_ones.into_iter().zip(well) { if yes { s.new_all.push(x) } else { outside.push(x) } }
        (outside, max.unwrap_or(0))
    }) else { return };
    draw(a);
    if outside.is_empty() { return }
    let m = file::weight(max);
    let motivo = match outside.iter().find(|x| x.weight as i64 > max) { Some(x) => tr!("“{0}” pesa {1}: con questa casella gli allegati possono pesare al massimo {2} in tutto.", x.label, file::weight(x.weight as i64), m), None => tr!("Non c’è più posto per {0}: con questa casella gli allegati possono pesare al massimo {1} in tutto.", outside.iter().map(|x| format!("“{}”", x.label)).collect::<Vec<_>>().join(", "), m) };
    let api = a.api.clone();
    a.run(async move { api.load("api/drives").await }, move |a, r| {
        let drives = list(&r.unwrap_or_default()["drives"]);
        if !is_open() { return }
        if drives.is_empty() { return a.of(&format!("{motivo} {}", tr!("Per mandarli con un link collega Google Drive o OneDrive in Impostazioni, Posta."))) }
        sheet::open(a, "grandi");
        let mut c = Card::new(tr!("File troppo grandi per una mail"));
        c.tab(); c.caption(motivo).caption(tr!("Posso metterli nel tuo spazio e scrivere il link nel messaggio: chi lo ha può vederli e scaricarli."));
        for d in drives { let f = outside.clone(); c.icon_button("tasto", "i_outbox", format!("{} · {}", uploads::drive(s(&d, "kind")), s(&d, "email")), move |a| { sheet::close(a); upload(a, d.clone(), f.clone()) }); }
        c.below("tasto2", "", tr!("Annulla"), sheet::close);
        c.show(a, "grandi");
    });
}
fn upload(a: &Rc<App>, drive: Value, l: Vec<Newer>) {
    if st(|s| s.rises.is_some()).unwrap_or(true) { return a.of(&tr!("Aspetta che finisca il caricamento di prima.")) }
    let still = Arc::new(AtomicBool::new(false));
    let Some(round) = st(|s| { s.rises = Some(Rises { how_many: l.len(), weight: l.iter().map(|x| x.weight).sum(), done_all: 0, still: still.clone() }); s.round }) else { return };
    draw(a);
    let (api, api2) = (a.api.clone(), a.api.clone());
    a.run(uploads::upload(api, drive, l.into_iter().map(|x| x.via).collect(), still, move |k| then(move |a| if st(|s| s.round) == Some(round) { st(|s| if let Some(c) = &mut s.rises { c.done_all = k }); draw(a) })), move |a, r| {
        // Closed meanwhile: nobody will get these links.
        if st(|s| s.round) != Some(round) { if let Ok(l) = r { a.rt.spawn(async move { for x in l { uploads::remove(&api2, &x.id).await } }); } return }
        st(|s| s.rises = None);
        match r {
            Ok(l) => { for x in &l { js(&format!("posta.metti({})", text_js(&format!("<div data-file=\"\"><a href=\"{}\">{}</a> ({}, {})</div>", document::caption(&x.url), document::caption(&x.label), file::weight(x.weight as i64), document::caption(&x.drive))))) } st(|s| { s.orphans.extend(l.iter().map(|x| x.id.clone())); s.linked.extend(l) }); }
            Err(e) => a.mistake(&e),
        }
        draw(a);
    });
}

// ---- sending and saving ----

fn shared(a: &App) -> Value {
    let [t, cc, ccn, subject_line] = fields(a);
    st(|s| json!({"accountId": s.i.mailbox, "to": t, "cc": cc, "bcc": ccn, "subject": subject_line, "html": s.html, "inReplyTo": s.i.answers, "references": s.i.chain, "replaceDraft": s.i.draft, "answering": s.i.reply_to_of})).unwrap_or_default()
}
/// Which of the attachments already on the server go with it.
fn forward_it(r: &Option<Value>, old: &[Value]) -> Value {
    let Some(r) = r.as_ref().filter(|_| !old.is_empty()) else { return Value::Null };
    let mut o = r.clone();
    o["indices"] = old.iter().filter(|x| !x["part"].is_string()).map(|x| x["index"].clone()).collect();
    o["parts"] = old.iter().filter(|x| x["part"].is_string()).map(|x| x["part"].clone()).collect();
    o
}
fn to_send(a: &App) -> (Value, Vec<Newer>) {
    let mut c = shared(a);
    let n = st(|s| { c["forwardFrom"] = forward_it(&s.i.forwarded, &s.i.old); c["autosave"] = s.id.as_str().into(); s.new_all.clone() }).unwrap_or_default();
    (c, n)
}
async fn form(api: Arc<crate::api::Api>, via: &'static str, c: Value, l: Vec<Newer>) -> Outcome<Value> {
    use reqwest::multipart::{Form, Part};
    let mut f = Form::new().text("payload", c.to_string());
    for x in l {
        let label = x.label.clone();
        let b = tokio::task::spawn_blocking(move || std::fs::read(&x.via)).await.map_err(|_| Error::Unreachable)?.map_err(|e| Error::Server { caption: tr!("Non riesco a leggere “{0}”: {1}", label, e), status: 0, expired: false, code: false })?;
        f = f.part("files", Part::bytes(b).file_name(label.replace(|c: char| c.is_control(), "_")).mime_str(file::variant(&label)).map_err(|_| Error::Unreachable)?);
    }
    api.form(via, f).await
}
fn stop(a: &App, yes: bool) { st(|s| s.sending = yes); a.f.set_s_frozen(yes); if !yes { a.f.set_s_state("".into()) } }
/// `quando` None: it leaves after the wait chosen in the settings.
fn send(a: &Rc<App>, moment: Option<i64>) {
    if !st(|s| s.ready && !s.sending).unwrap_or(false) { return }
    let c = fields(a);
    if c[..3].iter().all(|x| x.is_empty()) { focus(a, "a"); return a.of(&tr!("Aggiungi almeno un destinatario")) }
    if let Some(x) = c[..3].iter().find_map(|x| dest::wrong(x)) { return a.of(&tr!("Questo indirizzo non va: {0}", x)) }
    if st(|s| s.rises.is_some()).unwrap_or(false) { return a.of(&tr!("Aspetta che finisca il caricamento, o fermalo.")) }
    // With another mailbox chosen, what was fine before may be too much.
    if let Some((now, max)) = st(|s| limit(s).map(|m| (weight(s), m))).flatten().filter(|x| x.0 > x.1) { return a.of(&tr!("Gli allegati pesano {0}: con questa casella possono pesare al massimo {1} in tutto.", file::weight(now), file::weight(max))) }
    // Over the button that sends, the first below the text.
    let question = move |a: &Rc<App>| if asks_pixel(a) { question_pixel(a, a.f.get_editor_x() + 22.0, None, move |a, n| parts(a, moment, n)) } else { parts(a, moment, st(|s| s.pixel).unwrap_or(0)) };
    if !c[3].trim().is_empty() { return question(a) }
    let p = Panel { heading: tr!("Senza oggetto?"), caption: tr!("Il messaggio non ha un oggetto."), choices: vec![choice("invia", "i_send", tr!("Invia lo stesso")).look("first"), choice("", "i_write", tr!("Continua a scrivere"))], ..Default::default() };
    panel(a, 0.0, p, move |a, id, _| if id == "invia" { question(a) } else { focus(a, "oggetto") });
}
fn asks_pixel(a: &App) -> bool { preferences(a)["askTracking"] != false }
/// `now`: the choice in use, when it isn't asked at every send.
fn question_pixel(a: &Rc<App>, at: f32, now: Option<i32>, f: impl FnOnce(&Rc<App>, i32) + 'static) {
    let no = if now.is_some() { ("i_eye_off", tr!("No, senza pixel")) } else { ("i_send", tr!("No, invia e basta")) };
    let l = [(no.0, no.1, tr!("Nessun tracciamento.")), ("i_eye_off", tr!("Sì, nascosto"), tr!("Chi riceve non viene avvisato, ma può scoprirlo.")), ("i_eye", tr!("Sì, con un avviso"), tr!("Una riga in fondo al messaggio lo dice a chi riceve."))];
    let choices = l.into_iter().enumerate().map(|(n, (i, t, hint))| crate::panel::Choice { tick: now == Some(n as i32), ..choice(&n.to_string(), i, t).hint(hint) }).collect();
    let p = Panel { menu: true, heading: tr!("Vuoi sapere se viene aperto?"), choices, note: tr!("Chi blocca le immagini non risulta. Nell'Unione Europea di regola serve il consenso di chi riceve."), ..Default::default() };
    panel(a, at, p, move |a, id, _| match id.parse() { Ok(n) => f(a, n), Err(_) => in_text() });
}
fn parts(a: &Rc<App>, moment: Option<i64>, pixel: i32) {
    if !st(|s| s.ready && !s.sending).unwrap_or(false) { return }
    stop(a, true); a.f.set_s_state(tr!("Invio…").into());
    with_text(move |a| {
        let waiting = preferences(a)["undoSendSeconds"].as_i64().unwrap_or(10);
        let (mut c, l) = to_send(a);
        c["undoSeconds"] = waiting.into(); c["sendAt"] = json!(moment.map(dates::iso)); c["track"] = (pixel > 0).into(); c["trackNotice"] = (pixel == 2).into();
        let api = a.api.clone();
        let round = st(|s| s.round);
        a.run(form(api, "api/send", c, l), move |a, r| {
            if st(|s| s.round) != round { return }
            let r = match r { Ok(r) => r, Err(e) => { stop(a, false); return a.mistake(&e) } };
            drop(a); via(a);
            let queue = &r["queued"];
            if queue.is_object() {
                let id = s(queue, "id").to_string();
                let cancel: Run = Box::new(move |a: &Rc<App>| a.submit("POST", format!("api/outbox/{}/cancel", q(&id)), Value::Null, |a, v| { a.refresh(); match serde_json::from_value::<MailRef>(v["draft"].clone()) { Ok(r) if r.uid > 0 => draft(a, &r), _ => a.of(&tr!("Invio annullato")) } }));
                let scheduled = queue["scheduled"] == true;
                let t = dates::instant(s(queue, "sendAt")).unwrap_or(0);
                // Never more than the chosen wait, even if this computer's clock is behind.
                let stays = if scheduled { 9 } else { ((t - chrono::Local::now().timestamp_millis()) / 1000).clamp(1, waiting.max(1)) as u64 };
                a.notify_for(&if scheduled { tr!("Parte {0}", dates::come_back(t)) } else { tr!("Invio…") }, Some((tr!("Annulla§disfa"), cancel)), stays);
            } else { a.of(&r["warning"].as_str().map_or_else(|| tr!("Inviato"), |w| tr!("Inviato. {0}", w))) }
            a.refresh();
        });
    });
}
/// Puts it among the drafts; from then on the attachments are in the draft.
fn save_draft(a: &Rc<App>, and_close: bool) {
    if !st(|s| s.ready && !s.sending).unwrap_or(false) { return }
    stop(a, true); a.f.set_s_state(tr!("Salvo…").into());
    with_text(move |a| {
        let (c, l) = to_send(a);
        let (done_one, round, api) = (fingerprint(a), st(|s| s.round), a.api.clone());
        let with_file = st(|s| !s.new_all.is_empty() || !s.i.old.is_empty()).unwrap_or(false) && !and_close;
        a.run(async move {
            let r = form(api.clone(), "api/drafts", c, l).await?["draft"].clone();
            let d = match serde_json::from_value::<MailRef>(r.clone()) { Ok(x) if with_file && x.uid > 0 => Some(api.load(&format!("api/message?{}&remote=0", state::asked_for(&x))).await?), _ => None };
            Ok((r, d))
        }, move |a, r| {
            if st(|s| s.round) != round { return }
            stop(a, false);
            let (r, d) = match r { Ok(r) => r, Err(e) => return a.mistake(&e) };
            drop(a); a.refresh();
            if and_close { via(a); return a.of(&tr!("Bozza salvata")) }
            let stop_there = fingerprint(a) == done_one;
            st(|s| {
                // The automatic save of before was thrown away: the next is a new one.
                s.id = at_random(); s.orphans.clear(); s.resumed = false;
                if r.is_object() { s.i.draft = Some(r.clone()) }
                if let Some(d) = d { s.i.forwarded = Some(r); s.i.old = to_attach(&d); s.new_all.clear() }
            });
            draw(a);
            if stop_there { let now = fingerprint(a); st(|s| { s.saved = now.clone(); s.before = now }); }
            a.of(&tr!("Bozza salvata"));
        });
    });
}
fn autosave(a: &Rc<App>) {
    let now = fingerprint(a);
    let Some(id) = st(|s| (now != s.saved && now != s.before).then(|| s.id.clone())).flatten() else { return };
    let mut c = shared(a);
    st(|s| { c["forwardFrom"] = json!(s.i.forwarded); c["forwardAttachments"] = s.i.old.clone().into(); c["files"] = s.new_all.iter().map(|x| x.label.clone()).collect() });
    let (api, id2) = (a.api.clone(), id.clone());
    a.run(async move { api.submit("PUT", &format!("api/autosaves/{}", q(&id2)), c).await }, move |a, r| {
        let again = st(|s| s.id == id).unwrap_or(false);
        // Arrived after it was sent or closed: it must not come back.
        if !again { if r.is_ok() { let api = a.api.clone(); a.rt.spawn(async move { let _ = api.submit("DELETE", &format!("api/autosaves/{}", q(&id)), Value::Null).await; }); } return }
        if r.is_ok() { st(|s| s.saved = now); if a.store.load().a_meta.as_deref() != Some(&id) { a.store.change(|i| i.a_meta = Some(id)) } }
    });
}
fn drop(a: &App) {
    a.store.change(|i| i.a_meta = None);
    if let Some(id) = st(|s| s.id.clone()) { let api = a.api.clone(); a.rt.spawn(async move { let _ = api.submit("DELETE", &format!("api/autosaves/{}", q(&id)), Value::Null).await; }); }
}
/// Closes, whatever is in it.
fn via(a: &App) {
    if let Some(c) = S.with_borrow_mut(|s| s.take()).and_then(|s| s.rises) { c.still.store(true, Ordering::Relaxed) }
    pressed(); V.set(None);
    a.f.set_s_ready(false); a.f.set_composing(false); a.f.invoke_focus_list();
}
/// Signed out: what was being written stays on the server, in its automatic save, for whoever signs in again.
pub fn let_go(a: &App) { if is_open() { via(a) } }
/// Without keeping it: nobody will get the links, and the files must not stay there for nothing.
fn leave(a: &App) {
    if let Some(l) = st(|s| std::mem::take(&mut s.orphans)).filter(|l| !l.is_empty()) { let api = a.api.clone(); a.rt.spawn(async move { for x in l { uploads::remove(&api, &x).await } }); }
    drop(a); via(a)
}
pub fn close(a: &Rc<App>) {
    if st(|s| s.sending).unwrap_or(true) { return }
    if !st(|s| s.ready).unwrap_or(false) { return via(a) }
    with_text(|a| {
        if !touched(a) { return leave(a) }
        let choices = vec![choice("bozza", "i_drafts", tr!("Salva bozza")).look("first"), choice("", "i_write", tr!("Continua a scrivere")), choice("butta", "i_delete", tr!("Butta via")).look("red")];
        panel(a, 0.0, Panel { heading: tr!("Salvare la bozza?"), caption: tr!("Il messaggio non è stato inviato."), choices, ..Default::default() }, |a, id, _| match id { "bozza" => save_draft(a, true), "butta" => leave(a), _ => in_text() });
    });
}
fn later(a: &Rc<App>, at: f32) {
    let mut choices: Vec<_> = dates::redirects(chrono::Local::now()).into_iter().map(|(n, t)| choice(&t.to_string(), "i_clock", n).hint(dates::come_back(t))).collect();
    choices.push(choice("scegli", "i_calendar_now", tr!("Scegli giorno e ora…")));
    panel(a, at, Panel { menu: true, heading: tr!("Programma l'invio"), choices, ..Default::default() }, |a, id, _| match id.parse::<i64>() { Ok(t) => send(a, Some(t)), Err(_) if id == "scegli" => moment(a, (events::today() + chrono::Days::new(1)).to_string(), "09:00".into(), String::new()), Err(_) => in_text() });
}
/// The day and the time as the page writes them, or typed by hand where it has no calendar.
fn instant_of(day: &str, time: &str) -> Option<i64> {
    use chrono::{Datelike, TimeZone};
    let (g, h) = events::read_day(day, events::today().year()).zip(events::read_time(time))?;
    chrono::Local.from_local_datetime(&g.and_time(h)).earliest().map(|t| t.timestamp_millis())
}
fn moment(a: &Rc<App>, day: String, time: String, mistake: String) {
    let fields = vec![Field { id: "giorno", label: tr!("Giorno"), value: day, kind: "date" }, Field { id: "ora", label: tr!("Ora"), value: time, kind: "time" }];
    let choices = vec![choice("programma", "i_send", tr!("Programma")).look("first"), choice("", "i_close", tr!("Annulla"))];
    panel(a, 0.0, Panel { heading: tr!("Programma l'invio"), mistake, fields, choices, ..Default::default() }, |a, id, v| {
        if id != "programma" { return in_text() }
        let (day, time) = (s(v, "giorno"), s(v, "ora"));
        match instant_of(day, time).filter(|t| *t > chrono::Local::now().timestamp_millis()) { Some(t) => send(a, Some(t)), None => moment(a, day.into(), time.into(), tr!("Scegli un momento che deve ancora venire.")) }
    });
}
fn link_up(a: &Rc<App>, value: String, mistake: String) {
    let fields = vec![Field { id: "link", label: tr!("Indirizzo del link (https://…)"), value, kind: "text" }];
    let choices = vec![choice("aggiungi", "i_link", tr!("Aggiungi")).look("first"), choice("", "i_close", tr!("Annulla"))];
    panel(a, 0.0, Panel { heading: tr!("Link"), mistake, fields, choices, ..Default::default() }, |a, id, v| {
        let u = s(v, "link").trim();
        if id != "aggiungi" { return in_text() }
        if !["https://", "http://", "mailto:"].iter().any(|p| u.len() > p.len() && u.get(..p.len()).is_some_and(|x| x.eq_ignore_ascii_case(p))) { return link_up(a, u.into(), tr!("I link devono iniziare con https://, http:// o mailto:")) }
        in_text(); js(&format!("posta.stile('link',{})", text_js(u)));
    });
}
pub fn tap(a: &Rc<App>, what: &str, x: f32, y: f32) {
    if !is_open() { return }
    let (what, remainder) = what.split_once(' ').unwrap_or((what, ""));
    match what {
        "chiudi" => close(a),
        // A click outside the menu or the question.
        "niente" => js("posta.scegli('')"),
        "finito" => finish(a, remainder),
        "butta" => if !st(|s| s.sending).unwrap_or(true) {
            if !touched(a) { return leave(a) }
            let choices = vec![choice("butta", "i_delete", tr!("Butta via")).look("red"), choice("", "i_write", tr!("Continua a scrivere"))];
            panel(a, 0.0, Panel { heading: tr!("Buttare questo messaggio?"), choices, ..Default::default() }, |a, id, _| if id == "butta" { leave(a) } else { in_text() })
        },
        _ if !st(|s| s.ready && !s.sending).unwrap_or(false) => {}
        "bozza" => save_draft(a, false),
        "invia" => send(a, None),
        "tardi" => later(a, x),
        "allega" => a.run(async { Ok(rfd::AsyncFileDialog::new().pick_files().await.unwrap_or_default().iter().map(|f| f.path().to_path_buf()).collect::<Vec<_>>()) }, |a, r| if let Ok(l) = r { add(a, l) }),
        "pixel" => question_pixel(a, x, st(|s| s.pixel), |a, n| { st(|s| s.pixel = n); a.f.set_s_pixel(n) }),
        "testo" => in_text(),
        "link" => link_up(a, String::new(), String::new()),
        "stile" => if remainder == "link" { link_up(a, String::new(), String::new()) } else { V.with_borrow(|v| if let Some(v) = v { let _ = v.v.focus(); }); js(&format!("posta.stile({})", text_js(remainder))) },
        "da" => {
            let now = st(|s| s.i.mailbox.clone()).unwrap_or_default();
            let l: Vec<_> = a.p.borrow().mailboxes.iter().map(|c| crate::PopupEntry { tick: c.id == now, ..entry(&c.id, "i_mailboxes", c.email.clone()) }).collect();
            if l.len() > 1 { a.open_menu(x, y, l, |a, id| { st(|s| s.i.mailbox = id.into()); if st(|s| s.i.draft.is_none()).unwrap_or(false) { js(&format!("posta.firma({})", text_js(&signature_html(&signature_of(&preferences(a), id))))) } of_mailbox(a) }) }
        }
        "avanti" => {
            // The first proposal, if someone is being written; otherwise the next field.
            let first = st(|s| (s.field == remainder).then(|| s.found.first().map(|p| p.address.clone())).flatten()).flatten();
            let t = typed(a, remainder);
            if let Some(p) = first && !t.trim().is_empty() && !dest::is_valid(t.trim()) { return contact(a, &p) }
            // Written down, there may be another one to write.
            if !t.trim().is_empty() { finish(a, remainder); return without_suggestions(a) }
            without_suggestions(a);
            focus(a, match remainder { "a" if a.f.get_s_more() => "cc", "cc" => "ccn", _ => "oggetto" });
        }
        // The last box goes back to being text.
        "indietro" => { let mut l = chips(remainder); if let Some(x) = l.pop() { put_people(a, remainder, l, &x); focus(a, remainder) } }
        "togli" | "correggi" => {
            let Some((k, n)) = remainder.split_once(' ').and_then(|(k, n)| Some((k, n.parse::<usize>().ok()?))) else { return };
            if what == "correggi" { finish(a, k) }
            let mut l = chips(k); if n >= l.len() { return }
            let x = l.remove(n);
            if what == "togli" { let t = typed(a, k); put_people(a, k, l, &t) } else { put_people(a, k, l, &x); focus(a, k) }
        }
        _ => {}
    }
}
/// For the tour of the screens: the answer to what is open over the text.
#[cfg(debug_assertions)]
pub fn pick(id: &str) { js(&format!("posta.scegli({})", text_js(id))) }
/// For the tour of the screens: how many letters the page has said so far.
#[cfg(debug_assertions)]
pub fn try_out() -> usize { S.with_borrow(|s| s.as_ref().map_or(0, |s| if s.ready { s.html.len() } else { 0 })) }

#[cfg(test)]
mod tests {
    use super::*;
    fn d() -> Value {
        json!({"accountId": "1", "folder": "INBOX", "uid": 7, "uidValidity": "9", "subject": "Città", "date": "2026-12-20T10:00:00Z", "messageId": "<x@y>", "references": ["<w@y>"],
            "from": [{"name": "Rossi, Ida", "address": "ida@example.com"}], "to": [{"name": "", "address": "Io@example.com"}, {"name": "", "address": "ugo@example.com"}], "cc": [{"name": "", "address": "ida@example.com"}, {"name": "", "address": "eva@example.com"}],
            "html": "<p>ciao</p><p class=\"posta-avviso\" style=\"x\">pixel</p>", "attachments": [{"index": 0, "filename": "a.pdf", "size": 5}, {"index": 1, "inline": true}, {"index": 2, "part": "1.2", "filename": "b"}]})
    }
    #[test]
    fn answers_list() {
        let r = answer("rispondi", &d(), "io@example.com", "Ada <3");
        assert_eq!((r.a.as_str(), r.cc.as_str(), r.subject_line.as_str()), ("\"Rossi, Ida\" <ida@example.com>, ", "", "Re: Città"));
        assert_eq!((r.answers.as_deref(), r.chain.len(), r.reply_to_of.as_ref().unwrap()["uid"].as_i64()), (Some("<x@y>"), 2, Some(7)));
        assert!(r.html.contains("<div data-firma=\"\">-- <br>Ada &lt;3</div>") && r.html.contains("<blockquote type=\"cite\"><p>ciao</p></blockquote>") && !r.html.contains("posta-avviso") && r.old.is_empty());
        let t = answer("tutti", &d(), "io@example.com", "");
        assert_eq!((t.a.as_str(), t.cc.as_str()), ("\"Rossi, Ida\" <ida@example.com>, ugo@example.com, ", "eva@example.com, "));
        // One's own message: to those it was for.
        assert_eq!(answer("rispondi", &d(), "IDA@example.com", "").a, "Io@example.com, ugo@example.com, ");
    }
    #[test]
    fn forwards() {
        let i = answer("inoltra", &d(), "io@example.com", "");
        assert_eq!((i.a.as_str(), i.subject_line.as_str(), i.old.len(), i.reply_to_of.is_none()), ("", "Fwd: Città", 2, true));
        assert!(i.html.contains("&quot;Rossi, Ida&quot; &lt;ida@example.com&gt;"));
        let f = forward_it(&i.forwarded, &i.old);
        assert_eq!((&f["indices"], &f["parts"], f["uid"].as_i64()), (&json!([0]), &json!(["1.2"]), Some(7)));
        assert!(forward_it(&i.forwarded, &[]).is_null() && forward_it(&None, &i.old).is_null());
        assert_eq!((with_prefix("Re", "RE: x"), with_prefix("Re", "Rif : x"), with_prefix("Re", "Fwd: x"), with_prefix("Fwd", "I: x")), ("RE: x".into(), "Rif : x".into(), "Re: Fwd: x".into(), "I: x".into()));
    }
    #[test]
    fn drafts_and_autosaves() {
        let b = from_draft(&d()); assert_eq!((b.draft == b.forwarded, b.old.len(), b.html.as_str()), (true, 2, "<p>ciao</p>"));
        let s = from_autosave(&json!({"accountId": "1", "to": "a@b.c", "html": "<p>x</p>", "forwardFrom": null, "replaceDraft": {"uid": 3}, "files": ["foto.png"]}));
        assert_eq!((s.a.as_str(), s.forwarded.is_none(), s.draft.is_some(), s.lacking), ("a@b.c", true, true, vec!["foto.png".to_string()]));
    }
    #[test]
    fn mailto_addresses() {
        let m = from_mailto("MAILTO:a@b.c,d%40e.f?subject=Citt%C3%A0+x%0D%0ABcc:%20z@z&body=uno%0Adue%3Cb%3E&cc=g@h.i&attach=/etc/passwd", "");
        assert_eq!((m.a.as_str(), m.cc.as_str(), m.html.as_str()), ("a@b.c, d@e.f, ", "g@h.i", "<p>uno<br>due&lt;b&gt;</p>"));
        assert!(m.subject_line.starts_with("Città+x") && !m.subject_line.contains(['\r', '\n']) && m.ccn.is_empty());
        assert_eq!(from_mailto("100%", "").a, "100%, ");
    }
    #[test]
    fn a_chosen_moment() {
        let t = instant_of("2027-03-05", "09:30").unwrap();
        assert_eq!(chrono::DateTime::from_timestamp_millis(t).unwrap().with_timezone(&chrono::Local).format("%d/%m/%Y %H:%M").to_string(), "05/03/2027 09:30");
        assert_eq!(instant_of("5/3/2027", "9.30"), Some(t));
        assert!(instant_of("", "09:30").is_none() && instant_of("2027-03-05", "").is_none());
    }
    #[test]
    fn signatures() {
        let p = json!({"signature": "tutte", "signatures": {"2": "sua", "3": ""}});
        assert_eq!((signature_of(&p, "1"), signature_of(&p, "2"), signature_of(&p, "3")), ("tutte".into(), "sua".into(), String::new()));
        assert_eq!(signature_html(" \n"), "");
        let (x, y) = (at_random(), at_random()); assert!(x != y && x.len() == 36 && x.as_bytes()[14] == b'4');
    }
}
