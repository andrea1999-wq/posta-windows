//! Opening the page of the text, and what it says back.
use super::*;

pub fn is_open() -> bool {
    S.with_borrow(|s| s.is_some())
}
/// Another message is being written: it isn't thrown away for a new one.
pub(super) fn can_replace(a: &Rc<App>) -> bool {
    if a.f.get_screen() != "posta" {
        return false;
    }
    if !is_open() {
        return true;
    }
    if touched(a) || st(|s| s.sending || !s.ready).unwrap_or(false) {
        a.say(&tr!("Prima finisci il messaggio che stai scrivendo."));
        return false;
    }
    leave(a);
    true
}
pub(super) fn preferences(a: &App) -> Value {
    a.p.borrow().io["preferences"].clone()
}
pub(super) fn current_mailbox(a: &App) -> Option<String> {
    let p = a.p.borrow();
    p.place
        .mailbox
        .clone()
        .filter(|c| p.mailboxes.iter().any(|x| x.id == *c))
        .or_else(|| p.mailboxes.first().map(|c| c.id.clone()))
}
pub fn new_message(a: &Rc<App>) {
    if can_replace(a) {
        let c = current_mailbox(a).unwrap_or_default();
        let html = format!("<p><br></p>{}", signature::under(a, &c, false));
        begin(a, Start { mailbox: c, html, ..Default::default() }, None)
    }
}
pub fn to_whom(a: &Rc<App>, mailto: &str) {
    if can_replace(a) {
        let c = current_mailbox(a).unwrap_or_default();
        let i = from_mailto(mailto, &signature::under(a, &c, false));
        begin(a, Start { mailbox: c, ..i }, None)
    }
}
pub fn draft(a: &Rc<App>, mail_ref: &MailRef) {
    from_message(a, mail_ref.clone(), from_draft_of)
}
pub(super) fn from_draft_of(_: &App, d: &Value) -> Start {
    from_draft(d)
}
pub fn reply(a: &Rc<App>, id: &str, r: &Row) {
    // The message open in the conversation, or the last of the row.
    let mail_ref = a.current().filter(|c| r.has(c)).unwrap_or_else(|| r.lead.mail_ref.clone());
    fn start_reply(a: &App, d: &Value, way: &str) -> Start {
        let c = text_of(d, "accountId");
        let own_address =
            a.p.borrow().mailboxes.iter().find(|x| x.id == c).map(|x| x.email.clone()).unwrap_or_default();
        answer(way, d, &own_address, &signature::under(a, c, true))
    }
    let how: fn(&App, &Value) -> Start = match id {
        "tutti" => |a, d| start_reply(a, d, "tutti"),
        "inoltra" => |a, d| start_reply(a, d, "inoltra"),
        _ => |a, d| start_reply(a, d, "rispondi"),
    };
    // The one already here is quoted as it is; the server is asked only for a message never opened.
    let Some(d) = a.at_hand(&mail_ref) else { return from_message(a, mail_ref, how) };
    if can_replace(a) {
        let i = how(a, &d);
        begin(a, i, None)
    }
}
pub(super) fn from_message(a: &Rc<App>, mail_ref: MailRef, how: fn(&App, &Value) -> Start) {
    if !can_replace(a) {
        return;
    }
    let round = placeholder(a);
    let api = a.api.clone();
    // To quote it nothing is downloaded from outside; the pictures already seen are there all the same (server 1.20).
    a.run(
        async move {
            let mut d = api.load(&format!("api/message?{}&remote=0", state::asked_for(&mail_ref))).await?;
            crate::app::embed(&api, &mail_ref, &mut d).await;
            Ok(d)
        },
        move |a, r| {
            if st(|s| s.round) != Some(round) {
                return;
            }
            match r {
                Ok(d) => {
                    let i = how(a, &d);
                    fill(a, i)
                }
                Err(e) => {
                    dismiss(a);
                    a.mistake(&e)
                }
            }
        },
    );
}
/// At the start: what was being written when the program was closed or the computer stopped.
pub fn resume(a: &Rc<App>) {
    let Some(id) = a.store.load().unfinished else { return };
    if is_open() {
        return;
    }
    let (api, id2) = (a.api.clone(), id.clone());
    a.run(async move { api.load(&format!("api/autosaves/{}", escape(&id2))).await }, move |a, r| match r {
        Ok(d) => {
            if is_open() || a.f.get_screen() != "posta" {
                return;
            }
            begin(a, from_autosave(&d), Some(id));
            a.say(&tr!("Ecco il messaggio che stavi scrivendo."))
        }
        // Sent or thrown away from elsewhere.
        Err(Error::Server { status: 400..=499, .. }) => a.store.change(|i| i.unfinished = None),
        Err(_) => {}
    });
}
pub(super) fn begin(a: &Rc<App>, i: Start, resumed: Option<String>) {
    placeholder(a);
    if let Some(id) = resumed {
        st(|s| {
            s.id = id;
            s.resumed = true
        });
    }
    fill(a, i)
}
pub(super) fn placeholder(a: &Rc<App>) -> u64 {
    thread_local!(static ROUND: std::cell::Cell<u64> = const { std::cell::Cell::new(0) });
    let round = ROUND.get() + 1;
    ROUND.set(round);
    V.set(None);
    S.set(Some(State { round, id: at_random(), ..Default::default() }));
    let f = &a.f;
    sheet::close(a);
    f.set_search_open(false);
    f.set_menu_is_open(false);
    for x in [
        MainWindow::set_s_a,
        MainWindow::set_s_cc,
        MainWindow::set_s_ccn,
        MainWindow::set_s_subject,
        MainWindow::set_s_state,
        MainWindow::set_s_weight,
        MainWindow::set_s_from,
    ] {
        x(f, "".into())
    }
    f.set_s_title(tr!("Nuovo messaggio").into());
    f.set_s_more(false);
    f.set_s_frozen(true);
    f.set_s_ready(false);
    f.set_s_pixel(0);
    f.set_s_suggestions(model(vec![]));
    f.set_s_attachments(model(vec![]));
    f.set_s_veil(0);
    looks(a, &Value::Null);
    for x in [MainWindow::set_s_a_chips, MainWindow::set_s_cc_chips, MainWindow::set_s_ccn_chips] {
        x(f, model(vec![]))
    }
    f.set_s_signing(false);
    f.set_s_signs(false);
    f.set_s_office("".into());
    f.set_s_helps(helping::supported(a));
    f.set_s_waits(crate::waiting::supported(a));
    f.set_s_wait(false);
    f.set_composing(true);
    round
}
pub(super) fn fill(a: &Rc<App>, mut i: Start) {
    {
        let p = a.p.borrow();
        if !p.mailboxes.iter().any(|c| c.id == i.mailbox) {
            i.mailbox = p.mailboxes.first().map(|c| c.id.clone()).unwrap_or_default()
        }
    }
    if i.mailbox.is_empty() {
        dismiss(a);
        return a.say(&tr!("Aggiungi una casella di posta per cominciare."));
    }
    let f = &a.f;
    for (k, t) in [("a", &i.a), ("cc", &i.cc), ("ccn", &i.ccn)] {
        put_people(a, k, dest::pieces(t), "")
    }
    f.set_s_subject(i.subject_line.as_str().into());
    f.set_s_more(!i.cc.is_empty() || !i.ccn.is_empty());
    heading(a);
    if !i.lacking.is_empty() {
        a.say(&tr!("Riallega questi file: {0}", i.lacking.join(", ")))
    }
    st(|s| {
        s.html = i.html.clone();
        s.i = i
    });
    of_mailbox(a);
    draw(a);
    signature::refresh(a);
    // From here the page is made (`follow`); once ready it says so.
    f.set_s_ready(true);
}
pub(super) fn heading(a: &App) {
    let o = a.f.get_s_subject();
    a.f.set_s_title(if o.trim().is_empty() { tr!("Nuovo messaggio").into() } else { o })
}
pub(super) fn name_of_sender(c: &state::Mailbox) -> String {
    let n = c.display_name.trim();
    if n.is_empty() { c.email.clone() } else { format!("{n} <{}>", c.email) }
}
pub(super) fn of_mailbox(a: &Rc<App>) {
    let Some(id) = st(|s| s.i.mailbox.clone()) else { return };
    let n = a.p.borrow().mailboxes.iter().find(|c| c.id == id).map(name_of_sender).unwrap_or_default();
    a.f.set_s_from(n.into());
    signature::office(a, &id);
    if st(|s| s.limits.contains_key(&id)).unwrap_or(true) {
        return draw(a);
    }
    let (api, id2) = (a.api.clone(), id.clone());
    a.run(async move { api.load(&format!("api/send-limit?accountId={}", escape(&id2))).await }, move |a, r| {
        if let Ok(v) = r {
            st(|s| s.limits.insert(id, v["files"].as_i64().unwrap_or(-1)));
            draw(a)
        }
    });
}

/// Called at every turn of the window.
pub fn follow(a: &Rc<App>) {
    let f = &a.f;
    let Some((round, html)) = S.with_borrow(|s| s.as_ref().map(|s| (s.round, (!s.ready).then(|| s.html.clone()))))
    else {
        return;
    };
    let k = f.window().scale_factor();
    let (yes, place) = (
        f.get_editor_visible(),
        (f.get_editor_x() * k, f.get_editor_y() * k, f.get_editor_w() * k, f.get_editor_h() * k),
    );
    if V.with_borrow(|v| v.is_none()) {
        let Some(html) = html.filter(|_| yes && place.2 > 10.0) else { return };
        // Until the page answers there is nothing else to do: it's made only once.
        match create(a, round, place, &html) {
            Ok(v) => V.set(Some(EditorView { v, place, yes, hits: HITS })),
            Err(e) => {
                eprintln!("editore: {e}");
                dismiss(a);
                a.say(&tr!("Qui manca il componente per mostrare le pagine (WebView2 o WebKitGTK)."))
            }
        }
        return;
    }
    V.with_borrow_mut(|v| {
        if let Some(v) = v {
            if yes && (v.hits > 0 || place != v.place) {
                if place != v.place {
                    uncovered()
                }
                move_to(&v.v, place);
                v.place = place;
                v.hits = v.hits.saturating_sub(1)
            }
            if yes != v.yes {
                let _ = v.v.set_visible(yes);
                v.yes = yes;
                v.hits = HITS;
                uncovered();
                if !yes {
                    let _ = v.v.focus_parent();
                }
            }
        }
    });
    if signature::signing() {
        return signature::follow(a);
    }
    helping::follow(a);
    if st(|s| s.ready && !s.sending && s.latest.is_none_or(|t| t.elapsed() > EVERY)).unwrap_or(false) {
        st(|s| s.latest = Some(Instant::now()));
        autosave(a)
    }
}
pub(super) fn create(a: &Rc<App>, round: u64, place: Spot, html: &str) -> wry::Result<WebView> {
    let i = a.store.load();
    let t = a.theme();
    let page = document::document(
        html,
        concat!("body>p{margin:0 0 .35em}\n", include_str!("../pictures.css")),
        if t.dark { Way::Dark } else { Way::Light },
        false,
        &t.sheet(),
        i.text_zoom(),
    );
    crate::page::Given::default()
        .begin(WebViewBuilder::new(), page)
        .with_bounds(spot(place))
        .with_incognito(true)
        .with_devtools(false)
        .with_focused(false)
        .with_hotkeys_zoom(false)
        .with_back_forward_navigation_gestures(false)
        .with_initialization_script(script())
        .with_ipc_handler(move |r| {
            let t = r.into_body();
            then(move |a| arrived(a, round, &t))
        })
        .with_navigation_handler(|u| crate::page::is_ours(&u))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_drag_drop_handler(|e| {
            if let DragDropEvent::Drop { paths, .. } = e {
                then(move |a| add(a, paths))
            }
            true
        })
        .build_as_child(&a.f.window().window_handle())
}
/// Everything the page of the text runs. All but the last are made from the files of the site.
fn script() -> String {
    [
        &format!("window.postaWords={};", signature::words()),
        include_str!("../formatting.js"),
        include_str!("../pictures.js"),
        include_str!("../signatures.js"),
        include_str!("../assistant.js"),
        include_str!("../signature_panels.js"),
        include_str!("../editor.js"),
    ]
    .join("\n")
}
pub(super) fn focus(a: &App, k: &str) {
    pressed();
    a.f.invoke_s_focus(k.into())
}
/// The window was pressed: the keyboard goes back from the page to it. Neither Windows nor X11 do it by themselves.
pub fn pressed() {
    V.with_borrow(|v| {
        if let Some(v) = v {
            let _ = v.v.focus_parent();
        }
    })
}
pub(super) fn arrived(a: &Rc<App>, round: u64, t: &str) {
    if st(|s| s.round) != Some(round) {
        return;
    }
    let v: Value = serde_json::from_str(t).unwrap_or_default();
    match text_of(&v, "t") {
        "pronto" => {
            st(|s| {
                s.html = v["v"].as_str().unwrap_or("").into();
                s.ready = true;
                s.latest = Some(Instant::now())
            });
            a.f.set_s_frozen(false);
            let now = fingerprint(a);
            st(|s| {
                s.saved = now.clone();
                s.before = now
            });
            if signature::signing() {
                signature::begun(a)
            } else if field(a, "a").is_empty() {
                focus(a, "a")
            } else {
                in_text()
            }
        }
        "html" => {
            st(|s| s.html = v["v"].as_str().unwrap_or("").into());
        }
        "letto" => {
            let f = st(|s| {
                if s.waiting.as_ref().is_none_or(|x| Some(x.0) != v["v"]["n"].as_u64()) {
                    return None;
                }
                s.html = v["v"]["html"].as_str().unwrap_or("").into();
                s.waiting.take()
            })
            .flatten();
            if let Some((_, f)) = f {
                f(a)
            }
        }
        "mio" => helping::written(a, text_of(&v, "v")),
        "riscritto" => helping::put(a, v["v"] == true),
        "rimettere" => helping::confirm(a),
        "scelto" => {
            let v = &v["v"];
            answered(a, v["n"].as_u64(), text_of(v, "id"), &v["v"])
        }
        "aspetto" => looks(a, &v["v"]),
        "firmata" => signature::signed(a, text_of(&v, "v").into()),
        "disegno" => signature::designed(v["v"].clone()),
        "scegliFoto" => signature::pick_picture(a),
        "illeggibile" => a.say(&tr!("Immagine non leggibile: {0}", "")),
        "tasto" => tap(a, text_of(&v, "v"), 0.0, 0.0),
        _ => {}
    }
}
pub(super) fn in_text() {
    V.with_borrow(|v| {
        if let Some(v) = v {
            let _ = v.v.focus();
        }
    });
    js("posta.focus()")
}
/// Before sending or saving: the text as it is now, down to the last letter.
pub(super) fn with_text(f: impl FnOnce(&Rc<App>) + 'static) {
    let Some(n) = st(|s| {
        s.readings += 1;
        s.waiting = Some((s.readings, Box::new(f)));
        s.readings
    }) else {
        return;
    };
    js(&format!("posta.read({n})"));
    T.with(|t| {
        t.0.start(TimerMode::SingleShot, Duration::from_secs(4), move || {
            with(|a| {
                if st(|s| s.waiting.as_ref().is_some_and(|x| x.0 == n) && s.waiting.take().is_some()).unwrap_or(false) {
                    stop(a, false);
                    a.say(&tr!("Il testo non risponde: riprova."))
                }
            })
        })
    });
}
