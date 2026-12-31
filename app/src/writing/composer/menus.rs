//! Menus, questions and buttons over the text.
use super::*;

/// `at`: where in the window the button is, for a menu.
pub(super) fn panel(a: &Rc<App>, at: f32, p: Panel, f: impl FnOnce(&Rc<App>, &str, &Value) + 'static) {
    let Some(n) = st(|s| {
        s.readings += 1;
        s.panel = Some((s.readings, Box::new(f)));
        s.readings
    }) else {
        return;
    };
    without_suggestions(a);
    a.f.set_s_veil(if p.menu { 1 } else { 2 });
    js(&format!(
        "posta.openPanel({n},{},{},{})",
        a.f.window().scale_factor(),
        at - a.f.get_editor_x(),
        text_js(&p.html(a.tints()))
    ));
    V.with_borrow(|v| {
        if let Some(v) = v {
            let _ = v.v.focus();
        }
    });
}
pub(super) fn answered(a: &Rc<App>, n: Option<u64>, id: &str, v: &Value) {
    let Some(f) =
        st(|s| if s.panel.as_ref().is_some_and(|p| Some(p.0) == n) { s.panel.take() } else { None }).flatten()
    else {
        return;
    };
    a.f.set_s_veil(0);
    (f.1)(a, id, v)
}
pub(super) fn later(a: &Rc<App>, at: f32) {
    let mut choices: Vec<_> = dates::postponements(chrono::Local::now())
        .into_iter()
        .map(|(n, t)| choice(&t.to_string(), "i_clock", n).hint(dates::when_due(t)))
        .collect();
    choices.push(choice("scegli", "i_calendar_now", tr!("Scegli giorno e ora…")));
    panel(a, at, Panel { menu: true, heading: tr!("Programma l'invio"), choices, ..Default::default() }, |a, id, _| {
        match id.parse::<i64>() {
            Ok(t) => send(a, Some(t)),
            Err(_) if id == "scegli" => {
                moment(a, (events::today() + chrono::Days::new(1)).to_string(), "09:00".into(), String::new())
            }
            Err(_) => in_text(),
        }
    });
}
/// The day and the time as the page writes them, or typed by hand where it has no calendar.
pub(super) fn instant_of(day: &str, time: &str) -> Option<i64> {
    use chrono::{Datelike, TimeZone};
    let (g, h) = events::read_day(day, events::today().year()).zip(events::read_time(time))?;
    chrono::Local.from_local_datetime(&g.and_time(h)).earliest().map(|t| t.timestamp_millis())
}
pub(super) fn moment(a: &Rc<App>, day: String, time: String, mistake: String) {
    let fields = vec![
        Field { id: "giorno", label: tr!("Giorno"), value: day, kind: "date" },
        Field { id: "ora", label: tr!("Ora"), value: time, kind: "time" },
    ];
    let choices =
        vec![choice("programma", "i_send", tr!("Programma")).look("first"), choice("", "i_close", tr!("Annulla"))];
    panel(
        a,
        0.0,
        Panel { heading: tr!("Programma l'invio"), mistake, fields, choices, ..Default::default() },
        |a, id, v| {
            if id != "programma" {
                return in_text();
            }
            let (day, time) = (text_of(v, "giorno"), text_of(v, "ora"));
            match instant_of(day, time).filter(|t| *t > chrono::Local::now().timestamp_millis()) {
                Some(t) => send(a, Some(t)),
                None => moment(a, day.into(), time.into(), tr!("Scegli un momento che deve ancora venire.")),
            }
        },
    );
}
pub(super) fn insert_link(a: &Rc<App>, value: String, mistake: String) {
    let fields = vec![Field { id: "link", label: tr!("Indirizzo del link (https://…)"), value, kind: "text" }];
    let choices =
        vec![choice("aggiungi", "i_link", tr!("Aggiungi")).look("first"), choice("", "i_close", tr!("Annulla"))];
    panel(a, 0.0, Panel { heading: tr!("Link"), mistake, fields, choices, ..Default::default() }, |a, id, v| {
        let u = text_of(v, "link").trim();
        if id != "aggiungi" {
            return in_text();
        }
        if !["https://", "http://", "mailto:"]
            .iter()
            .any(|p| u.len() > p.len() && u.get(..p.len()).is_some_and(|x| x.eq_ignore_ascii_case(p)))
        {
            return insert_link(a, u.into(), tr!("I link devono iniziare con https://, http:// o mailto:"));
        }
        in_text();
        js(&format!("posta.style('link',{})", text_js(u)));
    });
}
pub fn tap(a: &Rc<App>, what: &str, x: f32, y: f32) {
    if !is_open() {
        return;
    }
    if signature::tap(a, what) {
        return;
    }
    let (what, remainder) = what.split_once(' ').unwrap_or((what, ""));
    match what {
        "chiudi" => close(a),
        // A click outside the menu or the question.
        "niente" => js("posta.choose('')"),
        "finito" => finish(a, remainder),
        "butta" => {
            if !st(|s| s.sending).unwrap_or(true) {
                if !touched(a) {
                    return leave(a);
                }
                let choices = vec![
                    choice("butta", "i_delete", tr!("Butta via")).look("red"),
                    choice("", "i_write", tr!("Continua a scrivere")),
                ];
                panel(
                    a,
                    0.0,
                    Panel { heading: tr!("Buttare questo messaggio?"), choices, ..Default::default() },
                    |a, id, _| if id == "butta" { leave(a) } else { in_text() },
                )
            }
        }
        _ if !st(|s| s.ready && !s.sending).unwrap_or(false) => {}
        "bozza" => save_draft(a, false),
        "invia" => send(a, None),
        "tardi" => later(a, x),
        "allega" => a.run(
            async {
                Ok(rfd::AsyncFileDialog::new()
                    .pick_files()
                    .await
                    .unwrap_or_default()
                    .iter()
                    .map(|f| f.path().to_path_buf())
                    .collect::<Vec<_>>())
            },
            |a, r| {
                if let Ok(l) = r {
                    add(a, l)
                }
            },
        ),
        "firma" => signature::menu(a, x),
        "pronte" => ready::menu(a, x),
        "attesa" => ready::wait(a, x),
        "aiuto" => helping::start(a),
        "pixel" => question_pixel(a, x, Some(st(|s| s.pixel).flatten().unwrap_or(0)), |a, n| {
            st(|s| s.pixel = Some(n));
            a.f.set_s_pixel(n)
        }),
        "testo" => in_text(),
        "link" => insert_link(a, String::new(), String::new()),
        "stile" => {
            if remainder == "link" {
                insert_link(a, String::new(), String::new())
            } else if !bar(a, remainder, x) {
                V.with_borrow(|v| {
                    if let Some(v) = v {
                        let _ = v.v.focus();
                    }
                });
                js(&format!("posta.style({})", text_js(remainder)))
            }
        }
        "da" => {
            let now = st(|s| s.i.mailbox.clone()).unwrap_or_default();
            let l: Vec<_> =
                a.p.borrow()
                    .mailboxes
                    .iter()
                    .map(|c| crate::PopupEntry { tick: c.id == now, ..entry(&c.id, "i_mailboxes", c.email.clone()) })
                    .collect();
            if l.len() > 1 {
                a.open_menu(x, y, l, |a, id| {
                    st(|s| s.i.mailbox = id.into());
                    signature::renew(a);
                    signature::refresh(a);
                    of_mailbox(a)
                })
            }
        }
        "avanti" => {
            // The first proposal, if someone is being written; otherwise the next field.
            let first =
                st(|s| (s.field == remainder).then(|| s.found.first().map(|p| p.address.clone())).flatten()).flatten();
            let t = typed(a, remainder);
            if let Some(p) = first
                && !t.trim().is_empty()
                && !dest::is_valid(t.trim())
            {
                return contact(a, &p);
            }
            // Written down, there may be another one to write.
            if !t.trim().is_empty() {
                finish(a, remainder);
                return without_suggestions(a);
            }
            without_suggestions(a);
            focus(
                a,
                match remainder {
                    "a" if a.f.get_s_more() => "cc",
                    "cc" => "ccn",
                    _ => "oggetto",
                },
            );
        }
        // The last box goes back to being text.
        "indietro" => {
            let mut l = chips(remainder);
            if let Some(x) = l.pop() {
                put_people(a, remainder, l, &x);
                focus(a, remainder)
            }
        }
        "togli" | "correggi" => {
            let Some((k, n)) = remainder.split_once(' ').and_then(|(k, n)| Some((k, n.parse::<usize>().ok()?))) else {
                return;
            };
            if what == "correggi" {
                finish(a, k)
            }
            let mut l = chips(k);
            if n >= l.len() {
                return;
            }
            let x = l.remove(n);
            if what == "togli" {
                let t = typed(a, k);
                put_people(a, k, l, &t)
            } else {
                put_people(a, k, l, &x);
                focus(a, k)
            }
        }
        _ => {}
    }
}
