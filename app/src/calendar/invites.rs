//! The appointments attached to a message, as web/src/calendar/invites.ts: when they are, answering whoever invites, and which
//! calendar to keep them in. They're drawn in the header of the message, with its links "invito/<which>/<what>".
use crate::{
    api::escape,
    app::{App, entry},
    calendar::{K, capitalized, label, sources, visible_calendars},
    conversations::MailRef,
    document::caption as esc,
    event::alerts,
    events::{EventData, zone},
    header::{Header, css, glyph},
    places,
    sheet::{list, text_of},
    themes,
};
use chrono::{Datelike, Local};
use serde_json::{Value, json};
use std::{cell::RefCell, rc::Rc};

/// Of a message: beyond this many files they are only downloaded.
const MOST_FILES: usize = 5;
/// Appointments of the same file shown one by one.
pub const SHOWN: usize = 3;

/// One file: `v` as the server read it, `n` its place among the attachments. `said`: what came out of the last thing done, and whether it went wrong.
#[derive(Clone, Default)]
pub struct Invited {
    n: usize,
    v: Value,
    checked: bool,
    busy: bool,
    said: Option<(String, bool)>,
}
thread_local!(static S: RefCell<(Option<MailRef>, Vec<Invited>)> = RefCell::default());

pub fn is_ics(a: &Value) -> bool {
    ["text/calendar", "application/ics"].contains(&text_of(a, "mimeType"))
        || text_of(a, "filename").to_lowercase().ends_with(".ics")
}
/// Those of this message, for its header.
pub fn of(m: Option<&MailRef>) -> Vec<Invited> {
    S.with_borrow(|x| if x.0.as_ref() == m { x.1.clone() } else { vec![] })
}
/// What is left to do with a file.
#[derive(Debug, PartialEq, Clone, Copy)]
pub enum Todo {
    Nothing,
    Add,
    Update,
    Remove,
    Reply,
}
pub fn todo(v: &Value) -> Todo {
    let l = list(&v["events"]);
    let changed = |e: &Value| e["saved"].is_object() && e["saved"]["same"] != true;
    // Someone's answer: it's written next to their name, if it's one of our events.
    if l.iter().any(|e| e["reply"].is_object()) {
        return if l.iter().any(|e| e["reply"].is_object() && changed(e)) { Todo::Reply } else { Todo::Nothing };
    }
    let valid = |e: &&Value| e["cancelled"] != true;
    if l.iter().filter(valid).any(|e| !e["saved"].is_object()) {
        return Todo::Add;
    }
    if l.iter().filter(valid).any(changed) {
        return Todo::Update;
    }
    if l.iter().any(|e| e["cancelled"] == true && e["saved"].is_object()) { Todo::Remove } else { Todo::Nothing }
}
fn asks(v: &Value) -> Option<Value> {
    list(&v["events"]).into_iter().find(|e| e["asks"] == true)
}
pub fn writable() -> Vec<Value> {
    visible_calendars().into_iter().filter(|x| x["writable"] == true).collect()
}
/// Where the settings say to put them; None: to be asked, also when the calendar chosen is no longer there.
pub fn target(a: &App) -> Option<String> {
    let t = a.p.borrow().preference("inviteTarget").as_str().unwrap_or("").to_string();
    (t == "app" || writable().iter().any(|c| c["id"] == t.as_str())).then_some(t)
}

// ---- how they look ----

fn when(e: &Value) -> String {
    EventData::of(e.clone(), &Local)
        .map(|e| {
            if e.first == e.latest {
                format!("{} {} · {}", capitalized(label(e.first)), e.first.year(), e.moment())
            } else {
                e.moment()
            }
        })
        .unwrap_or_default()
}
fn replied(g: &Value) -> String {
    let who = if text_of(g, "name").is_empty() { text_of(g, "address") } else { text_of(g, "name") };
    match text_of(g, "state") {
        "accepted" => tr!("{0} ci sarà", who),
        "declined" => tr!("{0} non ci sarà", who),
        _ => tr!("{0} forse ci sarà", who),
    }
}
pub fn title_of(e: &Value) -> String {
    if text_of(e, "title").is_empty() { tr!("(senza titolo)") } else { text_of(e, "title").into() }
}
/// What is written under its title: when, where, and what became of it.
pub fn rows_of(e: &Value) -> Vec<String> {
    let mut rows =
        vec![when(e) + &if e["recurring"] == true { format!(" · {}", tr!("si ripete")) } else { String::new() }];
    if !text_of(e, "location").is_empty() && e["location"] != e["join"] {
        rows.push(text_of(e, "location").into())
    }
    if e["reply"].is_object() {
        rows.push(replied(&e["reply"]))
    }
    if e["cancelled"] == true {
        rows.push(tr!("Annullato da chi l'ha mandato."))
    } else if e["saved"].is_object() && e["saved"]["same"] != true && !e["reply"].is_object() {
        rows.push(tr!("In {0} è segnato così: {1}", text_of(&e["saved"], "calendar"), when(&e["saved"])))
    }
    rows
}
/// The calendars that have them; None if there is none.
pub fn already_in(l: &[Value]) -> Option<String> {
    let mut names: Vec<&str> = l
        .iter()
        .filter(|e| e["cancelled"] != true && e["saved"].is_object())
        .map(|e| text_of(&e["saved"], "calendar"))
        .collect();
    names.dedup();
    (!names.is_empty()).then(|| tr!("È già in {0}", names.join(", ")))
}
/// What the button says; `question`: whoever sent it expects an answer.
pub fn what_to_do(left: Todo, question: bool) -> Option<String> {
    Some(match left {
        Todo::Nothing => return None,
        Todo::Reply => tr!("Segna nel calendario"),
        Todo::Update => tr!("Aggiorna nel calendario"),
        Todo::Remove => tr!("Togli dal calendario"),
        Todo::Add if question => tr!("Aggiungi senza rispondere"),
        Todo::Add => tr!("Aggiungi al calendario"),
    })
}
/// What the server did with them.
pub fn outcome(r: &Value) -> String {
    let some = |k: &str| r[k].as_i64().unwrap_or(0) > 0;
    if some("added") {
        tr!("Aggiunto al calendario")
    } else if some("updated") {
        tr!("Aggiornato nel calendario")
    } else if some("removed") {
        tr!("Tolto dal calendario")
    } else {
        tr!("Nel calendario non c'era: niente da fare")
    }
}
pub fn html(h: &Header, which: usize, i: &Invited) -> String {
    let l = list(&i.v["events"]);
    let (left, question, cancelled) = (todo(&i.v), asks(&i.v), l.iter().all(|e| e["cancelled"] == true));
    let button = |class: &str, what: &str, t: String| h.link(class, &format!("invito/{which}/{what}"), &t, &esc(&t));
    let mut o = format!(
        "<div class=\"k\" style=\"background:{}\"><i style=\"color:{}\">{}</i><span>",
        css(h.tints[4].with_alpha(0.1)),
        css(h.tints[if cancelled { 6 } else { 4 }]),
        glyph("i_calendar")
    );
    for (n, e) in l.iter().take(SHOWN).enumerate() {
        o += &format!(
            "{}<b>{}</b>\n{}",
            if n > 0 { "\n\n" } else { "" },
            esc(&title_of(e)),
            esc(&rows_of(e).join("\n"))
        );
        if e["cancelled"] != true && !e["reply"].is_object() {
            let links: String = [
                (e["join"].is_string(), "join", tr!("Partecipa")),
                (places::map(text_of(e, "location")).is_some(), "map", tr!("Apri in Google Maps")),
            ]
            .into_iter()
            .filter(|x| x.0)
            .map(|(_, k, t)| button("l", &format!("{k}{n}"), t))
            .collect();
            if !links.is_empty() {
                o += &format!("\n{links}")
            }
        }
    }
    if l.len() > SHOWN {
        o += &format!("\n{}", esc(&tr!("e altri {0}", l.len() - SHOWN)))
    }
    match &i.said {
        Some((t, wrong)) => {
            o += &format!("\n<b style=\"color:{}\">{}</b>", css(h.tints[if *wrong { 6 } else { 4 }]), esc(t))
        }
        None if left == Todo::Nothing => {
            if let Some(t) = already_in(&l) {
                o += &format!("\n<b>{}</b>", esc(&t))
            }
        }
        None => {}
    }
    o += "</span>";
    if i.busy {
        return o + &format!("<small>{}</small></div>", esc(&tr!("Un momento…")));
    }
    if let Some(e) = &question {
        for (k, t) in [("accepted", tr!("Sì")), ("tentative", tr!("Forse")), ("declined", tr!("No"))] {
            o += &button(if e["answer"] == k { "b on" } else { "b" }, k, t)
        }
    }
    if let Some(t) = what_to_do(left, question.is_some()).filter(|_| i.checked || left == Todo::Add) {
        o += &button("b", "do", t)
    }
    o + "</div>"
}

// ---- what they do ----

/// Asks the server about the files of the message just opened: first what they say, then whether a calendar already has them.
pub fn look(a: &Rc<App>) {
    let Some(m) = a.current() else { return };
    let files: Vec<usize> = a
        .read
        .borrow()
        .as_ref()
        .map(|d| {
            list(&d["attachments"])
                .iter()
                .enumerate()
                .filter(|(_, x)| is_ics(x) && x["inside"].is_null())
                .map(|x| x.0)
                .take(MOST_FILES)
                .collect()
        })
        .unwrap_or_default();
    S.with_borrow_mut(|x| {
        if x.0.as_ref() != Some(&m) {
            *x = (Some(m.clone()), vec![])
        }
    });
    if files.is_empty() || alerts(a).is_null() {
        return;
    }
    for n in files {
        ask(a, m.clone(), n, false)
    }
}
fn ask(a: &Rc<App>, m: MailRef, n: usize, saved: bool) {
    let Some((_, _, route)) = a.about(n) else { return };
    let (api, known) = (a.api.clone(), K.with_borrow(|k| k.sources.is_some()));
    a.run(
        async move {
            let l = if saved && !known { Some(api.load("api/calendars").await?) } else { None };
            Ok((
                l,
                api.load(&format!("api/invite?{route}&tz={}{}", escape(&zone()), if saved { "&saved=1" } else { "" }))
                    .await?,
            ))
        },
        move |a, r| {
            // One that can't be read is only an attachment.
            let Ok((l, v)) = r else { return };
            if let Some(l) = l {
                sources(l)
            }
            if a.current().as_ref() != Some(&m) {
                return;
            }
            S.with_borrow_mut(|x| {
                // The same appointment attached twice shows once.
                let same = |i: &Invited| {
                    list(&i.v["events"])
                        .iter()
                        .map(|e| (e["uid"].clone(), e["start"].clone()))
                        .eq(list(&v["events"]).iter().map(|e| (e["uid"].clone(), e["start"].clone())))
                };
                match x.1.iter().position(|i| i.n == n) {
                    Some(p) => {
                        x.1[p].v = v;
                        x.1[p].checked = saved
                    }
                    None if x.1.iter().any(same) => {}
                    None => x.1.push(Invited { n, v, checked: saved, ..Default::default() }),
                }
            });
            a.renew_open(true, true);
            if !saved {
                ask(a, m, n, true)
            }
        },
    );
}
fn change(a: &App, which: usize, f: impl FnOnce(&mut Invited)) {
    S.with_borrow_mut(|x| {
        if let Some(i) = x.1.get_mut(which) {
            f(i)
        }
    });
    a.renew_open(true, true)
}
pub fn command(a: &Rc<App>, which: usize, what: &str) {
    let Some(i) = S.with_borrow(|x| x.1.get(which).cloned()).filter(|i| !i.busy) else { return };
    let event = |n: &str| n.parse::<usize>().ok().and_then(|n| i.v["events"].get(n).cloned()).unwrap_or_default();
    if let Some(n) = what.strip_prefix("join") {
        return crate::file::outside(text_of(&event(n), "join"));
    }
    if let Some(n) = what.strip_prefix("map") {
        if let Some(u) = places::map(text_of(&event(n), "location")) {
            crate::file::outside(&u)
        }
        return;
    }
    let (l, usual) = (writable(), target(a));
    if what == "do" {
        // Those already in a calendar stay there: nothing to choose.
        if todo(&i.v) != Todo::Add {
            return keep(a, which, String::new());
        }
        return match usual {
            Some(t) => keep(a, which, t),
            None if l.is_empty() => keep(a, which, "app".into()),
            None => choose(a, l, tr!("Un'altra app"), move |a, id| {
                keep(a, which, if id.is_empty() { "app".into() } else { id })
            }),
        };
    }
    if !["accepted", "tentative", "declined"].contains(&what) {
        return;
    }
    // Yes and maybe go in the calendar too: where it already is, the usual one, the only one, or ask.
    let there =
        asks(&i.v).and_then(|e| e["saved"]["calendarId"].as_str().map(String::from)).or(usual.filter(|t| t != "app"));
    let what = what.to_string();
    if what == "declined" || l.is_empty() {
        return answer(a, which, &what, None);
    }
    match there {
        Some(t) => answer(a, which, &what, Some(t)),
        None if l.len() == 1 => answer(a, which, &what, Some(text_of(&l[0], "id").into())),
        None => choose(a, l, tr!("In nessuno, rispondi soltanto"), move |a, id| {
            answer(a, which, &what, Some(id).filter(|x| !x.is_empty()))
        }),
    }
}
/// Which calendar; `none`: the last choice, that gives an empty id.
fn choose(a: &Rc<App>, l: Vec<Value>, none: String, f: impl FnOnce(&Rc<App>, String) + 'static) {
    let mut v: Vec<_> = l
        .iter()
        .map(|c| crate::PopupEntry {
            tint: themes::from_text(text_of(c, "color")),
            ..entry(text_of(c, "id"), "i_calendar", text_of(c, "name").into())
        })
        .collect();
    v.push(entry("", "", none));
    a.open_menu(a.f.get_mail_x() + a.f.get_mail_w() - 276.0, a.f.get_mail_y() + 58.0, v, move |a, id| f(a, id.into()));
}
/// The attachment as the server wants it named.
fn message(a: &App, which: usize) -> Option<Value> {
    let (m, n) = (a.current()?, S.with_borrow(|x| x.1.get(which).map(|i| i.n))?);
    let d = a.read.borrow();
    let x = d.as_ref()?["attachments"].get(n)?;
    let mut v = json!(m);
    v["tz"] = zone().into();
    if x["part"].is_string() {
        v["part"] = x["part"].clone()
    } else {
        v["index"] = x["index"].as_i64().unwrap_or(n as i64).into()
    }
    Some(v)
}
fn keep(a: &Rc<App>, which: usize, calendar: String) {
    if calendar == "app" {
        if let Some(n) = S.with_borrow(|x| x.1.get(which).map(|i| i.n)) {
            a.attachment(n, "salva");
            change(a, which, |i| i.said = Some((tr!("Scaricato: aprilo per aggiungerlo all'altra app."), false)))
        }
        return;
    }
    let Some(m) = message(a, which) else { return };
    send(a, which, "api/invite", json!({"message": m, "calendarId": calendar}), outcome);
}
fn answer(a: &Rc<App>, which: usize, how: &str, calendar: Option<String>) {
    let Some(m) = message(a, which) else { return };
    send(a, which, "api/invite/answer", json!({"message": m, "answer": how, "calendarId": calendar}), |_| {
        tr!("Risposta inviata")
    });
}
fn send(a: &Rc<App>, which: usize, route: &'static str, body: Value, said: fn(&Value) -> String) {
    let (api, Some(m)) = (a.api.clone(), a.current()) else { return };
    change(a, which, |i| {
        i.busy = true;
        i.said = None
    });
    a.run(async move { api.submit("POST", route, body).await }, move |a, r| {
        // The message may have been closed meanwhile.
        if a.current().as_ref() != Some(&m) {
            return match r {
                Ok(v) => a.say(&said(&v)),
                Err(e) => a.mistake(&e),
            };
        }
        let went = r.is_ok();
        change(a, which, |i| {
            i.busy = false;
            i.said = Some(match &r {
                Ok(v) => (said(v), false),
                Err(e) => (e.explain(), true),
            })
        });
        if went && let Some(n) = S.with_borrow(|x| x.1.get(which).map(|i| i.n)) {
            ask(a, m, n, true)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn file(l: Value) -> Value {
        json!({"checked": true, "events": l})
    }
    fn one(x: Value) -> Value {
        let mut v = json!({
            "uid": "1",
            "title": "<b>Pranzo",
            "start": "2026-12-28T12:00:00Z",
            "end": "2026-12-28T13:00:00Z",
            "allDay": false,
            "location": "Via Roma 1",
            "join": "https://meet.example.com/x",
            "cancelled": false,
            "asks": true,
            "answer": "",
            "reply": null,
            "saved": null,
        });
        for (k, y) in x.as_object().unwrap() {
            v[k] = y.clone()
        }
        v
    }
    #[test]
    fn what_is_left() {
        let saved = |same: bool| {
            json!({
                "calendarId": "c",
                "calendar": "Casa",
                "start": "2026-12-28T12:00:00Z",
                "end": "2026-12-28T13:00:00Z",
                "allDay": false,
                "same": same,
            })
        };
        for (x, t) in [
            (json!({}), Todo::Add),
            (json!({"saved": saved(true)}), Todo::Nothing),
            (json!({"saved": saved(false)}), Todo::Update),
            (json!({"cancelled": true}), Todo::Nothing),
            (json!({"cancelled": true, "saved": saved(true)}), Todo::Remove),
            (json!({"reply": {"name": "Ida", "state": "accepted"}, "saved": saved(false)}), Todo::Reply),
            (json!({"reply": {"name": "Ida", "state": "accepted"}}), Todo::Nothing),
        ] {
            assert_eq!(todo(&file(json!([one(x.clone())]))), t, "{x}")
        }
    }
    #[test]
    fn drawn_without_danger() {
        let h = Header { word: "w0".into(), ..Default::default() };
        let i = Invited { v: file(json!([one(json!({"answer": "accepted"}))])), checked: true, ..Default::default() };
        let t = html(&h, 0, &i);
        for x in [
            "&lt;b&gt;Pranzo",
            "posta:w0/invito/0/accepted",
            "posta:w0/invito/0/do",
            "posta:w0/invito/0/join0",
            "posta:w0/invito/0/map0",
            "class=\"b on\"",
        ] {
            assert!(t.contains(x), "{x}: {t}")
        }
        assert!(!t.contains("<b>Pranzo") && !t.contains("meet.example.com"));
        assert!(!html(&h, 0, &Invited { busy: true, ..i }).contains("/accepted"));
        assert!(
            is_ics(&json!({"mimeType": "application/octet-stream", "filename": "Invito.ICS"}))
                && !is_ics(&json!({"mimeType": "text/plain", "filename": "a.txt"}))
        );
    }
}
