//! The appointments attached to a message: answered, and put in the calendar, from its header. As on the site (Invite.tsx).
use crate::{api::Error, app::App, calendar, events, header::{self, Entry}};
use chrono::Local;
use serde_json::{Value, json};
use std::rc::Rc;

/// Beyond this many files they are only downloaded; beyond this many appointments they are counted.
const MOST_FILES: usize = 5;
const SHOWN: usize = 3;
/// Put somewhere else: the file is opened with whatever program keeps the calendar.
const ELSEWHERE: &str = "app";

fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
fn list(v: &Value) -> &[Value] { v.as_array().map(Vec::as_slice).unwrap_or_default() }
/// As on the server (calendar.rs).
pub fn is_ics(a: &Value) -> bool { matches!(s(a, "mimeType"), "text/calendar" | "application/ics") || s(a, "filename").to_lowercase().ends_with(".ics") }

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Asks { #[default] Nothing, /** In which calendar. */ Where, /** Answered yes or maybe, and still to say in which calendar. */ Answered(String) }
/// One file with appointments. `n`: its place among the attachments.
#[derive(Clone, Debug, Default)]
pub struct Invite { pub n: usize, via: String, v: Value, /** The calendars said if they already have it. */ checked: bool, busy: bool, asks: Asks, always: bool, said: Option<(String, bool)> }

/// What is left to do with the appointments of a file.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Todo { Add, Update, Remove, Reply }
pub fn to_do(v: &Value) -> Option<Todo> {
    let l = list(&v["events"]);
    let (gone, saved, same) = (|e: &Value| e["cancelled"] == true, |e: &Value| e["saved"].is_object(), |e: &Value| e["saved"]["same"] == true);
    // Someone's answer: it's written next to their name, if it's one of our events.
    if l.iter().any(|e| e["reply"].is_object()) { return l.iter().any(|e| e["reply"].is_object() && saved(e) && !same(e)).then_some(Todo::Reply) }
    if l.iter().any(|e| !gone(e) && !saved(e)) { return Some(Todo::Add) }
    if l.iter().any(|e| !gone(e) && !same(e)) { return Some(Todo::Update) }
    l.iter().any(|e| gone(e) && saved(e)).then_some(Todo::Remove)
}
/// Where the settings say to put them. None: ask, also when the calendar chosen is no longer there.
pub fn target(chosen: &str, l: &[Value]) -> Option<String> { (chosen == ELSEWHERE || !chosen.is_empty() && l.iter().any(|c| c["id"] == chosen)).then(|| chosen.to_string()) }
fn writable() -> Vec<Value> { calendar::agendas().into_iter().filter(|c| c["writable"] == true).collect() }
fn chosen(a: &App, l: &[Value]) -> Option<String> { target(a.p.borrow().preference("inviteTarget").as_str().unwrap_or(""), l) }
/// "giovedì 2 luglio 2026 · 11:00 – 11:30"
fn when(e: &Value) -> String { events::EventData::of(e.clone(), &Local).map(|e| e.in_full()).unwrap_or_default() }
/// "Bruno ci sarà"
fn answered(g: &Value) -> String {
    let who = if s(g, "name").is_empty() { s(g, "address") } else { s(g, "name") };
    match s(g, "state") { "accepted" => tr!("{0} ci sarà", who), "declined" => tr!("{0} non ci sarà", who), _ => tr!("{0} forse ci sarà", who) }
}
fn outcome(r: &Value) -> String {
    let n = |k: &str| r[k].as_i64().unwrap_or(0) > 0;
    if n("added") { tr!("Aggiunto al calendario") } else if n("updated") { tr!("Aggiornato nel calendario") } else if n("removed") { tr!("Tolto dal calendario") } else { tr!("Nel calendario non c'era: niente da fare") }
}

/// What the header draws. `chosen`: from the settings.
pub fn card(k: usize, i: &Invite, l: &[Value], chosen: Option<&str>) -> header::Invite {
    let ev = list(&i.v["events"]);
    let todo = to_do(&i.v);
    let entry = |id: String, glyph: &str, label: String| Entry { id: format!("invito/{k}/{id}"), glyph: glyph.into(), label, red: false };
    let all_gone = ev.iter().all(|e| e["cancelled"] == true);
    let mut c = header::Invite { glyph: if all_gone { "i_calendar_off" } else if todo.is_none() { "i_calendar_ok" } else { "i_calendar" }.into(), busy: i.busy, ..Default::default() };
    for (n, e) in ev.iter().take(SHOWN).enumerate() {
        let (location, join, gone, reply) = (s(e, "location"), s(e, "join"), e["cancelled"] == true, &e["reply"]);
        let mut x = header::InviteEvent { title: if s(e, "title").is_empty() { tr!("(senza titolo)") } else { s(e, "title").into() }, gone, lines: vec![when(e) + &if e["recurring"] == true { format!(" · {}", tr!("si ripete")) } else { String::new() }], ..Default::default() };
        if !location.is_empty() && location != join { x.lines.push(location.into()) }
        if !gone && !reply.is_object() {
            if !join.is_empty() { x.links.push(entry(format!("partecipa-{n}"), "i_video", tr!("Partecipa"))) }
            if events::map_of(location).is_some() { x.links.push(entry(format!("mappa-{n}"), "i_place", tr!("Apri mappa"))) }
        }
        if reply.is_object() { x.notes.push(answered(reply)) }
        if gone { x.notes.push(tr!("Annullato da chi l'ha mandato.")) }
        else if e["saved"].is_object() && e["saved"]["same"] != true && !reply.is_object() { x.notes.push(tr!("In {0} è segnato così: {1}", s(&e["saved"], "calendar"), when(&e["saved"]))) }
        c.events.push(x);
    }
    if ev.len() > SHOWN { c.rest = tr!("e altri {0}", ev.len() - SHOWN) }
    let mut names: Vec<&str> = vec![];
    for e in ev { let n = s(&e["saved"], "calendar"); if e["cancelled"] != true && !n.is_empty() && !names.contains(&n) { names.push(n) } }
    c.said = i.said.clone().or_else(|| (todo.is_none() && !names.is_empty()).then(|| (tr!("È già in {0}", names.join(", ")), false)));
    let question = ev.iter().find(|e| e["asks"] == true);
    if let Some(e) = question { for (id, g, t) in [("accepted", "i_done", tr!("Sì")), ("tentative", "i_help", tr!("Forse")), ("declined", "i_close", tr!("No"))] { c.answers.push((entry(id.into(), g, t), e["answer"] == id)) } }
    if let Some(t) = todo {
        let app = t == Todo::Add && (chosen == Some(ELSEWHERE) || l.is_empty());
        let (g, label) = match t {
            _ if app => ("i_outside", tr!("Apri con un'altra app")), Todo::Reply => ("i_calendar_add", tr!("Segna nel calendario")), Todo::Update => ("i_calendar_add", tr!("Aggiorna nel calendario")), Todo::Remove => ("i_calendar_off", tr!("Togli dal calendario")),
            Todo::Add => ("i_calendar_add", if question.is_some() { tr!("Aggiungi senza rispondere") } else { tr!("Aggiungi al calendario") }),
        };
        c.actions.push((entry("fai".into(), g, label), question.is_none()));
        if t == Todo::Add && chosen.is_some() && !l.is_empty() { c.actions.push((entry("dove".into(), "i_down", tr!("Scegli dove")), false)) }
    }
    if i.asks != Asks::Nothing {
        c.places = l.iter().enumerate().map(|(n, x)| (entry(format!("in-{n}"), "", s(x, "name").into()), Some(crate::themes::from_text(s(x, "color"))))).collect();
        c.places.push((if i.asks == Asks::Where { entry("in-app".into(), "i_outside", tr!("Un'altra app")) } else { entry("in-nessuno".into(), "", tr!("In nessuno, rispondi soltanto")) }, None));
        c.always = Some((entry("sempre".into(), if i.always { "i_done" } else { "" }, tr!("Fai sempre così")), i.always));
    }
    c
}
pub fn cards(a: &App) -> Vec<header::Invite> { let l = writable(); let t = chosen(a, &l); a.invites.borrow().iter().enumerate().map(|(k, i)| card(k, i, &l, t.as_deref())).collect() }

/// The same one attached twice shows once.
fn put(l: &mut Vec<Invite>, n: usize, via: String, v: Value, checked: bool) {
    let same = |v: &Value| list(&v["events"]).iter().map(|e| format!("{} {}", s(e, "uid"), s(e, "start"))).collect::<Vec<_>>();
    if list(&v["events"]).is_empty() { return }
    if let Some(i) = l.iter_mut().find(|i| i.n == n) { i.v = v; i.checked |= checked; return }
    if l.iter().any(|i| same(&i.v) == same(&v)) { return }
    l.push(Invite { n, via, v, checked, ..Default::default() }); l.sort_by_key(|i| i.n);
}
/// Reads the appointments of the open message; then asks the calendars whether they already have them.
pub fn load(a: &Rc<App>) {
    let files: Vec<usize> = a.read.borrow().as_ref().map(|d| list(&d["attachments"]).iter().enumerate().filter(|(_, x)| is_ics(x)).map(|(n, _)| n).take(MOST_FILES).collect()).unwrap_or_default();
    if files.is_empty() { return }
    let (api, mail_ref) = (a.api.clone(), a.current());
    a.run(async move { api.load("api/calendars").await }, move |a, r| {
        if a.current() != mail_ref { return }
        if let Ok(v) = r { calendar::sources(v) }
        for n in files { if let Some((_, _, via)) = a.about(n) { fetch(a, n, via, false) } }
    });
}
fn fetch(a: &Rc<App>, n: usize, via: String, saved: bool) {
    let (api, mail_ref) = (a.api.clone(), a.current());
    let u = format!("api/invite?{via}&tz={}{}", crate::api::q(&events::zone()), if saved { "&saved=1" } else { "" });
    a.run(async move { api.load(&u).await }, move |a, r| {
        if a.current() != mail_ref { return }
        // One that can't be read is only a file, as before.
        let Ok(v) = r else { return };
        put(&mut a.invites.borrow_mut(), n, via.clone(), v, saved);
        a.renew_header(true);
        if !saved && !writable().is_empty() { fetch(a, n, via, true) }
    });
}
fn change(a: &App, k: usize, f: impl FnOnce(&mut Invite)) { if let Some(i) = a.invites.borrow_mut().get_mut(k) { f(i) } a.renew_header(true) }

/// Something touched in the header.
pub fn tap(a: &Rc<App>, k: usize, what: &str) {
    let Some(i) = a.invites.borrow().get(k).cloned() else { return };
    if i.busy { return }
    let l = writable();
    let usual = chosen(a, &l);
    let event = |n: &str| n.parse::<usize>().ok().and_then(|n| i.v["events"].get(n)).cloned();
    match what {
        "accepted" | "tentative" | "declined" => {
            if !i.checked && !l.is_empty() { return }
            // Yes and maybe go in the calendar too: where it already is, the usual one, the only one, or ask.
            let there = list(&i.v["events"]).iter().find(|e| e["asks"] == true).and_then(|e| e["saved"]["calendarId"].as_str()).map(String::from);
            let to = there.or(usual).or_else(|| if l.len() > 1 { None } else { Some(l.first().map_or(ELSEWHERE, |c| s(c, "id")).to_string()) });
            if what == "declined" { return answer(a, k, what.into(), None, false) }
            match to { Some(d) => answer(a, k, what.into(), Some(d), false), None => change(a, k, |i| i.asks = Asks::Answered(what.into())) }
        }
        "fai" => match to_do(&i.v) {
            Some(Todo::Add) => match usual.or_else(|| l.is_empty().then(|| ELSEWHERE.to_string())) { Some(d) => save(a, k, d, false), None => change(a, k, |i| i.asks = if i.asks == Asks::Nothing { Asks::Where } else { Asks::Nothing }) },
            // Those already in a calendar stay there: nothing to choose.
            _ => save(a, k, String::new(), false),
        },
        "dove" => change(a, k, |i| i.asks = if i.asks == Asks::Nothing { Asks::Where } else { Asks::Nothing }),
        "sempre" => change(a, k, |i| i.always = !i.always),
        _ => {
            if let Some(n) = what.strip_prefix("partecipa-") { if let Some(e) = event(n) { crate::file::outside(s(&e, "join")) } return }
            if let Some(n) = what.strip_prefix("mappa-") { if let Some(u) = event(n).and_then(|e| events::map_of(s(&e, "location"))) { crate::file::outside(&u) } return }
            let Some(n) = what.strip_prefix("in-") else { return };
            let place = match n { "app" => Some(ELSEWHERE.to_string()), "nessuno" => None, n => match n.parse::<usize>().ok().and_then(|n| l.get(n)) { Some(c) => Some(s(c, "id").to_string()), None => return } };
            match (i.asks, place) { (Asks::Answered(r), p) => answer(a, k, r, p, i.always), (_, Some(p)) => save(a, k, p, i.always), _ => {} }
        }
    }
}
fn body(a: &App, i: &Invite) -> Option<Value> {
    let (root, inside) = crate::attached::place(a.read.borrow().as_ref()?, i.n)?;
    let mut v = json!(a.current()?);
    for k in ["part", "index"] { if !root[k].is_null() { v[k] = root[k].clone() } }
    v["inside"] = inside.into();
    v["tz"] = events::zone().into();
    Some(v)
}
fn finish(a: &Rc<App>, k: usize, r: Result<String, Error>, place: Option<String>) {
    let (via, n) = { let l = a.invites.borrow(); let Some(i) = l.get(k) else { return }; (i.via.clone(), i.n) };
    let well = r.is_ok();
    change(a, k, |i| { i.busy = false; i.said = Some(match r { Ok(t) => (t, false), Err(e) => (e.explain(), true) }) });
    if well { calendar::forget(); fetch(a, n, via, true); if let Some(p) = place { a.preference("inviteTarget", p.into()) } }
}
fn save(a: &Rc<App>, k: usize, to: String, always: bool) {
    if to == ELSEWHERE {
        let Some(n) = a.invites.borrow().get(k).map(|i| i.n) else { return };
        change(a, k, |i| i.asks = Asks::Nothing);
        if always { a.preference("inviteTarget", ELSEWHERE.into()) }
        return a.attachment(n, "apri");
    }
    let Some(message) = a.invites.borrow().get(k).and_then(|i| body(a, i)) else { return };
    change(a, k, |i| { i.asks = Asks::Nothing; i.busy = true; i.said = None });
    let (api, mail_ref, body) = (a.api.clone(), a.current(), json!({"calendarId": to, "message": message}));
    a.run(async move { api.submit("POST", "api/invite", body).await }, move |a, r| if a.current() == mail_ref { finish(a, k, r.map(|v| outcome(&v)), always.then_some(to)) });
}
fn answer(a: &Rc<App>, k: usize, how: String, to: Option<String>, always: bool) {
    let Some(message) = a.invites.borrow().get(k).and_then(|i| body(a, i)) else { return };
    change(a, k, |i| { i.asks = Asks::Nothing; i.busy = true; i.said = None });
    let calendar = to.clone().filter(|t| t != ELSEWHERE);
    let (api, mail_ref, body) = (a.api.clone(), a.current(), json!({"answer": how, "calendarId": calendar, "message": message}));
    a.run(async move { api.submit("POST", "api/invite/answer", body).await }, move |a, r| if a.current() == mail_ref { finish(a, k, r.map(|_| tr!("Risposta inviata")), to.filter(|_| always)) });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn event(x: Value) -> Value { let mut v = json!({"uid": "u", "title": "Riunione", "start": "2026-07-02T09:00:00Z", "end": "2026-07-02T09:30:00Z", "allDay": false, "location": "Via Roma 1", "description": "", "recurring": false, "join": null, "cancelled": false, "asks": false, "reply": null, "answer": "", "saved": null}); for (k, y) in x.as_object().unwrap() { v[k] = y.clone() } json!({"checked": true, "events": [v]}) }
    fn saved(same: bool) -> Value { json!({"calendarId": "c", "calendar": "Casa", "start": "2026-07-02T09:00:00Z", "end": "2026-07-02T09:30:00Z", "allDay": false, "same": same}) }
    #[test]
    fn what_is_left() {
        let bea = json!({"address": "bea@example.com", "name": "Bea", "state": "accepted"});
        for (v, w) in [(json!({}), Some(Todo::Add)), (json!({"saved": saved(true)}), None), (json!({"saved": saved(false)}), Some(Todo::Update)), (json!({"cancelled": true}), None), (json!({"cancelled": true, "saved": saved(true)}), Some(Todo::Remove)),
            (json!({"reply": bea}), None), (json!({"reply": bea, "saved": saved(false)}), Some(Todo::Reply))] { assert_eq!(to_do(&event(v.clone())), w, "{v}") }
        assert!(answered(&bea) == "Bea ci sarà" && outcome(&json!({"added": 1})) == "Aggiunto al calendario");
    }
    #[test]
    fn the_usual_place() {
        let l = [json!({"id": "c"})];
        assert_eq!((target("", &l), target("c", &l).as_deref(), target("via", &l), target("app", &[]).as_deref()), (None, Some("c"), None, Some("app")));
    }
    #[test]
    fn drawn() {
        let l = [json!({"id": "c", "name": "Casa", "color": "#0a64f0", "writable": true}), json!({"id": "d", "name": "<b>Lavoro", "color": "#c2570c", "writable": true})];
        let mut i = Invite { v: event(json!({"asks": true, "answer": "tentative", "join": "https://meet.example.com/x"})), ..Default::default() };
        let c = card(0, &i, &l, None);
        assert_eq!((c.answers.iter().map(|x| x.1).collect::<Vec<_>>(), c.events[0].links.len(), c.actions.len(), c.places.len()), (vec![false, true, false], 2, 1, 0));
        assert!(!c.actions[0].1 && c.actions[0].0.label == "Aggiungi senza rispondere");
        i.asks = Asks::Answered("accepted".into());
        let c = card(0, &i, &l, Some("c")); assert_eq!((c.places.len(), c.actions.len(), c.places[2].0.id.as_str()), (3, 2, "invito/0/in-nessuno"));
        assert_eq!(card(1, &i, &[], None).actions[0].0.label, "Apri con un'altra app");
        let h = header::Header { word: "w0".into(), invites: vec![c], ..Default::default() }.html();
        assert!(h.contains("posta:w0/invito/0/accepted") && h.contains("&lt;b&gt;Lavoro") && !h.contains("<b>Lavoro"));
        let c = card(0, &Invite { v: event(json!({"saved": saved(true)})), ..Default::default() }, &l, None); assert_eq!((c.said.unwrap().0.as_str(), c.glyph.as_str()), ("È già in Casa", "i_calendar_ok"));
    }
    #[test]
    fn the_same_twice() {
        let mut l = vec![]; put(&mut l, 1, "b".into(), event(json!({})), false); put(&mut l, 0, "a".into(), event(json!({})), false); put(&mut l, 2, "c".into(), json!({"events": []}), false);
        assert_eq!(l.len(), 1); put(&mut l, 1, "b".into(), event(json!({"saved": saved(true)})), true); assert!(l[0].checked && l[0].v["events"][0]["saved"].is_object());
        assert!(is_ics(&json!({"filename": "Invito.ICS", "mimeType": "application/octet-stream"})) && !is_ics(&json!({"filename": "a.pdf", "mimeType": "application/pdf"})));
    }
}
