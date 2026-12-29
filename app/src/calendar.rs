//! The calendar: month, week or list, the events and the connected calendars. The sums are in `events.rs`.
use crate::{Lock, C, G, Day, CalendarItem, app::App, site_sign_in, events::{self, EventData, FormBody, data, del_day, today}, sheet::{self, Card, Entry, datum, list, here, s, v}, themes, dates};
use chrono::{Datelike, Days, Local, Months, NaiveDate, TimeZone, Timelike};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
struct CalendarOf { day: Option<NaiveDate>, sources: Option<Vec<Value>>, events: Vec<EventData>, errors: Vec<String>, read: String, is_open: bool, /** The event being changed and how it was. */ event: Option<EventData>, form: Option<FormBody>, before: Option<FormBody>, /** What the search found; None: nothing asked yet. */ found: Option<Vec<EventData>> }
thread_local!(static K: RefCell<CalendarOf> = RefCell::default());
const NAME: &str = "calendario";
fn model<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> { ModelRc::new(VecModel::from(l)) }
/// Another page takes its place.
pub fn via() { K.with_borrow_mut(|k| k.is_open = false) }
fn day() -> NaiveDate { K.with_borrow(|k| k.day).unwrap_or_else(today) }
pub fn agendas() -> Vec<Value> { K.with_borrow(|k| k.sources.iter().flatten().flat_map(|f| list(&f["calendars"])).collect()) }
fn view(a: &App) -> usize { a.store.load().calendar_view.min(2) }
fn days(a: &App) -> Vec<NaiveDate> { let g = day(); match view(a) { 0 => events::month(g), 1 => events::file_row(events::monday(g), 7), _ => events::file_row(g, 42) } }
fn big(t: String) -> String { let mut c = t.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str()) }
fn label(g: NaiveDate) -> String { format!("{} {} {}", dates::day(g.weekday().num_days_from_monday(), true), g.day(), dates::month(g.month(), true)) }
fn tint_of(a: &App, e: &EventData, l: &[Value]) -> Color { l.iter().find(|x| x["id"] == e.v["calendarId"]).map_or_else(|| a.f.global::<C>().get_muted(), |x| themes::from_text(s(x, "color"))) }

pub fn open(a: &Rc<App>) {
    sheet::open(a, NAME);
    K.with_borrow_mut(|k| { k.is_open = true; k.read.clear(); k.day.get_or_insert_with(today); });
    draw(a);
    read_sources(a);
}
fn read_sources(a: &Rc<App>) {
    let api = a.api.clone();
    a.run(async move { api.load("api/calendars").await }, |a, r| {
        match r { Ok(v) => sources(v), Err(e) => K.with_borrow_mut(|k| k.errors = vec![e.explain()]) }
        if here(NAME) { draw(a); load(a, true) }
    });
}
/// Something changed from outside: what was read is asked for again.
pub fn forget() { K.with_borrow_mut(|k| k.read.clear()) }
pub fn sources(v: Value) { K.with_borrow_mut(|k| { k.sources = Some(list(&v)); k.errors.clear(); k.read.clear() }) }
/// `presto`: first what the server has ready, then the current ones.
fn load(a: &Rc<App>, soon: bool) {
    if agendas().is_empty() { K.with_borrow_mut(|k| k.events.clear()); return }
    let g = days(a);
    let ist = |d: NaiveDate| Local.from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap()).earliest().map(|t| dates::iso(t.timestamp_millis())).unwrap_or_default();
    let which = format!("from={}&to={}&tz={}", crate::api::q(&ist(g[0])), crate::api::q(&ist(g[g.len() - 1] + Days::new(1))), crate::api::q(&events::zone()));
    if K.with_borrow(|k| k.read == which) { return }
    K.with_borrow_mut(|k| k.read = which.clone());
    sheet::write_down("leggo", "1");
    let (api, via) = (a.api.clone(), format!("api/events?{which}{}", if soon { "&fast=1" } else { "" }));
    a.run(async move { api.load(&via).await }, move |a, r| {
        if K.with_borrow(|k| k.read != which) { return }
        sheet::remove("leggo");
        let mut again = false;
        K.with_borrow_mut(|k| match r {
            Ok(v) => { again = soon && v["stale"] == true; k.events = list(&v["events"]).into_iter().filter_map(|e| EventData::of(e, &Local)).collect(); k.errors = list(&v["errors"]).iter().map(|e| format!("{}: {}", s(e, "name"), s(e, "error"))).collect() }
            Err(e) => { k.read.clear(); k.errors = vec![e.explain()] }
        });
        if here(NAME) { draw(a); if again { reload(a) } }
    });
}
fn reload(a: &Rc<App>) { K.with_borrow_mut(|k| k.read.clear()); load(a, false) }
fn go(a: &Rc<App>, g: NaiveDate) { K.with_borrow_mut(|k| k.day = Some(g)); draw(a); load(a, true) }
fn move_to(a: &Rc<App>, forward: bool) {
    let g = day();
    go(a, match (view(a), forward) { (0, true) => g + Months::new(1), (0, false) => g - Months::new(1), (1, true) => g + Days::new(7), (1, false) => g - Days::new(7), (_, true) => g + Days::new(42), (_, false) => g - Days::new(42) });
}

fn draw(a: &Rc<App>) {
    if !K.with_borrow(|k| k.is_open) { return }
    let (g, which_is, sett) = (day(), view(a), days(a));
    let file_row = |origin: NaiveDate, b: NaiveDate| format!("{} – {}", dates::day_of_month(origin), dates::day_of_month(b));
    let heading = if which_is == 0 { big(format!("{} {}", dates::month(g.month(), true), g.year())) } else { file_row(sett[0], sett[sett.len() - 1]) };
    let l = agendas();
    let (ev, errors, ready_ones) = K.with_borrow(|k| (k.events.clone(), k.errors.clone(), k.sources.is_some()));
    let mut c = Card::new(heading).wide_one().waiting(sheet::c_e("leggo") || !ready_ones && errors.is_empty());
    c.above("tasto2", "", tr!("Oggi"), true, |a, _| go(a, today()));
    c.above("", "i_left", tr!("Indietro"), false, |a, _| move_to(a, false)).above("", "i_right", tr!("Avanti"), false, |a, _| move_to(a, true));
    if !l.is_empty() { let on = sheet::c_e("cerco"); c.above("", if on { "i_close" } else { "i_search" }, if on { tr!("Chiudi la ricerca") } else { tr!("Cerca") }, false, move |a, _| { if on { for k in ["cerco", "cerca"] { sheet::remove(k) } K.with_borrow_mut(|k| k.found = None) } else { sheet::write_down("cerco", "1") } draw(a) }); }
    if l.iter().any(|x| x["writable"] == true) { c.above("tasto", "i_plus", tr!("Nuovo evento"), true, |a, _| newer(a, day(), None)); }
    c.tab();
    for e in errors { c.error(e); }
    if ready_ones && l.is_empty() { c.heading(tr!("Ancora nessun calendario.")).icon_button("tasto", "i_calendar_add", tr!("Collega un calendario"), handle); return c.show(a, NAME) }
    if sheet::c_e("cerco") { searched(a, &mut c, &l); return c.show(a, NAME) }
    c.cards(vec![tr!("Mese"), tr!("Settimana"), tr!("Elenco")], which_is, |a, n| { a.store.change(|i| i.calendar_view = n); draw(a); load(a, true) });
    let now = today();
    let grid = a.f.global::<G>();
    grid.set_week(model((0..7).map(|n| dates::day(n, false).into()).collect()));
    if which_is < 2 {
        grid.set_days(model(sett.iter().map(|d| {
            let theirs: Vec<_> = del_day(&ev, *d).into_iter().filter(|(_, e)| which_is == 0 || e.whole).collect();
            Day { id: d.to_string().into(), number: d.day() as i32, label: if which_is == 0 { label(*d) } else { dates::day(d.weekday().num_days_from_monday(), false).into() }.into(), today: *d == now, chosen_one: *d == g, outside: d.month() != g.month(), rest: (theirs.len() as i32 - 3).max(0),
                engagements: model(theirs.iter().take(3).map(|(i, e)| CalendarItem { movable: e.change(), id: i.to_string().into(), heading: if e.whole { e.heading() } else { format!("{} {}", e.origin.format("%H:%M"), e.heading()) }.into(), tint: tint_of(a, e, &l) }).collect()) }
        }).collect()));
    }
    if which_is == 1 {
        grid.set_blocks(model(sett.iter().enumerate().flat_map(|(i, d)| events::spots(&ev, *d).into_iter().map(|p| { let e = &ev[p.which]; Lock { movable: e.change(), id: p.which.to_string().into(), heading: e.heading().into(), now: e.moment().into(), tint: tint_of(a, e, &l), day: i as i32, origin: p.origin, a: p.a, column: p.column, columns: p.columns } }).collect::<Vec<_>>()).collect()));
        let h = Local::now(); grid.set_right_now((h.hour() * 60 + h.minute()) as i32); grid.set_today(sett.iter().position(|d| *d == now).map_or(-1, |n| n as i32));
    }
    if which_is < 2 { let sett = sett.clone(); c.grid(if which_is == 0 { "mese" } else { "settimana" }, move |a, what, x| match what {
        "giorno" => if let Some(d) = data(x) { if d.month() != day().month() { go(a, d) } else { K.with_borrow_mut(|k| k.day = Some(d)); draw(a) } },
        "nuovo" => if let Some(d) = data(x) { newer(a, d, None) },
        "ora" => if let Some((d, h)) = x.split_once(' ').and_then(|(d, h)| Some((*sett.get(d.parse::<usize>().ok()?)?, h.parse().ok()?))) { newer(a, d, Some(h)) },
        "sposta" => if let [i, d, m] = x.split(' ').filter_map(|n| n.parse().ok()).collect::<Vec<i64>>()[..] { dragged(a, i as usize, |e| e.moved(d, m, &Local)) },
        "allunga" => if let [i, m] = x.split(' ').filter_map(|n| n.parse().ok()).collect::<Vec<i64>>()[..] { dragged(a, i as usize, |e| e.lengthened(m, &Local)) },
        _ => open_event(a, x.parse().unwrap_or(usize::MAX)),
    }); }
    let said = |d: NaiveDate| if d == now { tr!("Oggi, {0}", label(d)) } else { big(label(d)) };
    let entry = |i: usize, e: &EventData| { let location = s(&e.v, "location"); let mut hint = e.moment(); if !location.trim().is_empty() { hint += &format!(" · {location}") } if e.repeats_on() { hint += &format!(" · {}", tr!("Si ripete")) } Entry::of(e.heading()).hint(hint).tint(tint_of(a, e, &l)).tap(move |a| open_event(a, i)) };
    if which_is < 2 {
        c.tab(); c.heading(said(g));
        let theirs = del_day(&ev, g);
        if theirs.is_empty() { c.caption(tr!("Niente in programma.")); }
        for (i, e) in theirs { c.entry(entry(i, e)); }
    } else {
        if ev.is_empty() && !sheet::c_e("leggo") { c.caption(tr!("Niente in programma nelle prossime sei settimane.")); }
        for d in &sett { let theirs = del_day(&ev, *d); if theirs.is_empty() { continue } c.tab(); c.heading(said(*d)); for (i, e) in theirs { c.entry(entry(i, e)); } }
    }
    c.tab(); c.heading(tr!("Calendari"));
    for x in &l { let y = x.clone(); c.yes(s(x, "name"), if x["writable"] == true { String::new() } else { tr!("sola lettura") }, x["visible"] == true, move |a, yes| { let mut y = y.clone(); y["visible"] = yes.into(); save_agenda(a, &y, draw) }); }
    c.icon_button("tasto2", "i_settings", tr!("Gestisci i calendari"), handle);
    c.show(a, NAME);
}
/// Looks among all the events, a year back and two ahead (the server decides).
fn searched(a: &Rc<App>, c: &mut Card, l: &[Value]) {
    c.field_submit("cerca", "", tr!("Cerca fra gli appuntamenti"), "", |a| {
        let t = v("cerca").trim().to_string(); if t.is_empty() { K.with_borrow_mut(|k| k.found = None); return draw(a) }
        let (api, via) = (a.api.clone(), format!("api/events/search?q={}&tz={}", crate::api::q(&t), crate::api::q(&events::zone())));
        sheet::write_down("leggo", "1"); draw(a);
        a.run(async move { api.load(&via).await }, move |a, r| {
            if !here(NAME) || v("cerca").trim() != t { return }
            sheet::remove("leggo");
            match r { Ok(x) => K.with_borrow_mut(|k| k.found = Some(list(&x["events"]).into_iter().filter_map(|e| EventData::of(e, &Local)).collect())), Err(e) => a.mistake(&e) }
            draw(a);
        });
    });
    let Some(o) = K.with_borrow(|k| k.found.clone()) else { return };
    if o.is_empty() { c.caption(tr!("Nessun appuntamento con queste parole, da un anno fa a fra un anno.")); }
    let mut last = None;
    for e in o {
        if last != Some(e.first) { last = Some(e.first); c.tab(); c.heading(format!("{} {}", big(label(e.first)), e.first.year())); }
        let location = s(&e.v, "location"); let mut hint = e.moment(); if !location.trim().is_empty() { hint += &format!(" · {location}") }
        c.entry(Entry::of(e.heading()).hint(hint).tint(tint_of(a, &e, l)).tap(move |a| open_this(a, e.clone())));
    }
}
/// An event moved or stretched with the mouse. What touches others is asked first.
fn dragged(a: &Rc<App>, i: usize, how: impl FnOnce(&EventData) -> Option<EventData>) {
    let Some(e) = K.with_borrow(|k| k.events.get(i).cloned()).filter(EventData::change) else { return };
    let Some(new) = how(&e).filter(|n| (n.origin, n.a) != (e.origin, e.a)) else { return };
    let mut t = vec![];
    if e.repeats_on() && !e.time() { t.push(tr!("Fa parte di una serie: si spostano tutte le volte.")) }
    if !e.guests().is_empty() { t.push(tr!("Gli invitati ricevono un avviso.")) }
    let heading = tr!("Spostare “{0}”?", e.heading());
    let go = move |a: &Rc<App>| {
        // It stays where it was put while the server is told.
        K.with_borrow_mut(|k| if let Some(x) = k.events.get_mut(i).filter(|x| x.v == e.v) { *x = new.clone() }); draw(a);
        let (api, body, said) = (a.api.clone(), json!({"target": e.target_spot(), "event": new.as_moved()}), tr!("Spostato: {0}", new.in_full()));
        a.run(async move { api.submit("PUT", "api/events", body).await }, move |a, r| { match r { Ok(_) => a.of(&said), Err(e) => a.mistake(&e) } if here(NAME) { reload(a) } });
    };
    if t.is_empty() { go(a) } else { a.ask(&heading, &t.join(" "), &tr!("Sposta"), false, go) }
}
fn save_agenda(a: &Rc<App>, x: &Value, redraw: fn(&Rc<App>)) { sheet::submit(a, "PUT", format!("api/calendars/{}", crate::api::q(s(x, "id"))), json!({"name": x["name"], "color": x["color"], "visible": x["visible"]}), redraw, |a, v| { sources(v); if here(NAME) { reload(a) } }) }

// ---- an event ----

fn newer(a: &Rc<App>, g: NaiveDate, at: Option<u32>) {
    let l: Vec<Value> = agendas().into_iter().filter(|x| x["writable"] == true).collect();
    if l.is_empty() { return a.of(&tr!("I calendari collegati si possono solo leggere.")) }
    open_form(a, None, FormBody { reminders: a.store.load().reminders, ..FormBody::newer(&usual(a, &l), g, Local::now().naive_local(), at) });
}
/// The calendar used last time, or the first one on the screen.
fn usual(a: &App, l: &[Value]) -> String {
    let latest = a.store.load().latest_calendar;
    l.iter().find(|x| x["id"] == latest.as_str()).or_else(|| l.iter().find(|x| x["visible"] == true)).or(l.first()).map(|x| s(x, "id").to_string()).unwrap_or_default()
}
/// The calendar opened on a day: from a notification.
pub fn open_at(a: &Rc<App>, g: Option<NaiveDate>) { if g.is_some() { K.with_borrow_mut(|k| k.day = g) } open(a) }
/// The appointment a message talks about, with the form already filled in.
pub fn from_message(a: &Rc<App>, mail_ref: &crate::conversations::MailRef) {
    let (api, via) = (a.api.clone(), format!("api/message/event?{}&tz={}", crate::state::asked_for(mail_ref), crate::api::q(&events::zone())));
    a.run(async move { Ok((api.load("api/calendars").await?, api.load(&via).await?)) }, |a, r| match r {
        Err(e) => a.mistake(&e),
        Ok((c, p)) => {
            sources(c);
            let l: Vec<Value> = agendas().into_iter().filter(|x| x["writable"] == true).collect();
            if l.is_empty() { return a.of(&if agendas().is_empty() { tr!("Prima collega un calendario.") } else { tr!("I calendari collegati si possono solo leggere.") }) }
            let m = FormBody::proposed(&p, &usual(a, &l), Local::now().naive_local(), a.store.load().reminders, &Local);
            K.with_borrow_mut(|k| k.day = Some(m.from_the));
            open_form(a, None, m);
        }
    });
}
fn open_event(a: &Rc<App>, i: usize) {
    if let Some(e) = K.with_borrow(|k| k.events.get(i).cloned()) { open_this(a, e) }
}
/// Join the meeting, and where the place is.
fn links(c: &mut Card, e: &EventData) {
    if let Some(u) = e.v["join"].as_str().map(String::from) { c.icon_button("tasto", "i_video", tr!("Partecipa"), move |_| crate::file::outside(&u)); }
    if let Some(u) = events::map_of(s(&e.v, "location")) { c.icon_button("tasto2", "i_place", tr!("Apri mappa"), move |_| crate::file::outside(&u)); }
}
fn open_this(a: &Rc<App>, e: EventData) {
    if e.change() { let m = FormBody::of(&e); return open_form(a, Some(e), m) }
    let mut c = Card::new(e.heading()).back(open);
    c.tab(); c.heading(format!("{} {}\n{}", big(label(e.first)), e.first.year(), e.moment()));
    links(&mut c, &e);
    for (k, n) in [("location", tr!("Luogo")), ("description", tr!("Note"))] { if !s(&e.v, k).trim().is_empty() { c.tab(); c.heading(n).read_only(s(&e.v, k).trim()); } }
    guests(a, &mut c, &e);
    c.caption(tr!("{0}: questo calendario si può solo leggere.", agendas().iter().find(|x| x["id"] == e.v["calendarId"]).map(|x| s(x, "name").to_string()).unwrap_or_default()));
    sheet::open(a, "evento"); c.show(a, "evento");
}
/// The source a calendar comes from.
fn source_of(calendar: &str) -> Value { K.with_borrow(|k| k.sources.iter().flatten().find(|f| list(&f["calendars"]).iter().any(|x| x["id"] == calendar)).cloned()).unwrap_or_default() }
/// Whoever was invited by others can't invite in their place.
fn organizes(a: &App, e: &EventData) -> bool {
    let Some(o) = e.v["organizer"].as_str().filter(|o| !o.is_empty()) else { return true };
    let f = source_of(s(&e.v, "calendarId"));
    a.p.borrow().mailboxes.iter().any(|c| c.email.eq_ignore_ascii_case(o)) || f["kind"] == "google" && s(&f, "user").eq_ignore_ascii_case(o)
}
fn guests(a: &App, c: &mut Card, e: &EventData) {
    let l = e.guests();
    if l.is_empty() { return }
    let k = a.f.global::<C>();
    c.tab(); c.heading(tr!("Risposte"));
    for g in &l {
        let (glyph, tint, said) = match s(g, "state") { "accepted" => ("i_done", k.get_successo(), tr!("Ci sarà")), "declined" => ("i_close", k.get_danger(), tr!("Non ci sarà")), "tentative" => ("i_info", k.get_notification(), tr!("Forse")), _ => ("i_clock", k.get_muted(), tr!("Non ha ancora risposto")) };
        let (name, addr) = (s(g, "name"), s(g, "address"));
        c.entry(Entry::of(if name.is_empty() { addr } else { name }).hint(if name.is_empty() { "" } else { addr }).glyph(glyph).tint(tint).value(said));
    }
    if let Some(o) = e.v["organizer"].as_str().filter(|_| !organizes(a, e)) { c.caption(tr!("Organizza {0}", o)); }
}
fn reminders(c: &mut Card, m: &FormBody) {
    c.tab(); c.heading(tr!("Promemoria"));
    for n in m.reminders.clone() { c.entry(Entry::of(events::reminder_name(n, m.whole)).glyph("i_bell").with("i_close", tr!("Togli"), move |a| change(a, |m| m.reminders.retain(|x| *x != n)))); }
    if m.reminders.len() >= events::MOST_REMINDERS { return }
    let l = events::offered(m.whole).iter().filter(|n| !m.reminders.contains(n)).map(|n| (n.to_string(), events::reminder_name(*n, m.whole))).collect::<Vec<_>>();
    c.chosen(if m.reminders.is_empty() { tr!("Nessuno: aggiungine uno…") } else { tr!("Aggiungine un altro…") }, l, "", |a, k| if let Ok(n) = k.parse() { change(a, |m| { m.reminders.push(n); m.reminders.sort_unstable() }) });
}
/// Who to invite, and from which mailbox.
fn invites(a: &App, c: &mut Card, m: &FormBody, e: Option<&EventData>) {
    let google = source_of(&m.calendar)["kind"] == "google";
    let l: Vec<(String, String)> = a.p.borrow().mailboxes.iter().map(|c| (c.id.clone(), tr!("Da {0}", c.email))).collect();
    if e.is_some_and(|e| e.time() || !organizes(a, e)) || !google && l.is_empty() { return }
    c.tab(); c.field("invita", tr!("Invita"), "anna@example.com, bruno@example.com", &m.guests);
    if google { c.caption(tr!("Gli inviti li manda Google, dal tuo indirizzo.")); }
    else if e.is_none_or(|e| e.guests().is_empty()) && l.len() > 1 { let now = if m.sender.is_empty() { l[0].0.clone() } else { m.sender.clone() }; c.chosen(tr!("Gli inviti partono da"), l, &now, |a, k| { let k = k.to_string(); change(a, |m| m.sender = k) }); }
}
fn open_form(a: &Rc<App>, e: Option<EventData>, m: FormBody) {
    sheet::open(a, "evento");
    K.with_borrow_mut(|k| { k.before = e.is_some().then(|| m.clone()); k.event = e; k.form = Some(m) });
    sheet::write_down("iniziale", "1");
    form(a);
}
/// What is typed goes into the form; a date that can't be read is the error.
fn collect() -> Result<FormBody, String> {
    let mut m = K.with_borrow(|k| k.form.clone()).ok_or_else(String::new)?;
    if !sheet::c_e("titolo") { return Ok(m) }
    m.heading = v("titolo"); m.location = v("luogo"); m.notes = v("note");
    if sheet::c_e("invita") { m.guests = v("invita") }
    let anno = today().year();
    let g = |k: &str| events::read_day(&v(k), anno).ok_or_else(|| tr!("“{0}” non è una data: scrivila come 27/12/2026.", v(k)));
    let h = |k: &str, now| if m.whole || !sheet::c_e(k) { Ok(now) } else { events::read_time(&v(k)).ok_or_else(|| tr!("“{0}” non è un’ora: scrivila come 9:30.", v(k))) };
    let (d, t) = (g("dal")?, h("alle da", m.time_from)?);
    let (to, at) = (g("al")?, h("alle a", m.time_to)?);
    let end_touched = to != m.to || at != m.time_to;
    if (d, t) != (m.from_the, m.time_from) { m = m.with_start(d, t) }
    if end_touched { m.to = to; m.time_to = at }
    if sheet::c_e("fino") { m.until_day = if v("fino").trim().is_empty() { None } else { Some(g("fino")?) } }
    Ok(m)
}
/// Changes the form with what was typed so far, then draws it again.
fn change(a: &Rc<App>, f: impl FnOnce(&mut FormBody)) {
    match collect() { Ok(mut m) => { f(&mut m); K.with_borrow_mut(|k| k.form = Some(m)); for k in ["dal", "alle da", "al", "alle a", "fino"] { sheet::remove(k) } form(a) } Err(e) => a.of(&e) }
}
fn form(a: &Rc<App>) {
    let Some((m, e, before)) = K.with_borrow(|k| Some((k.form.clone()?, k.event.clone(), k.before.clone()))) else { return };
    let mut c = Card::new(if e.is_none() { tr!("Nuovo evento") } else { tr!("Modifica evento") }).back(|a| if was_changed() { a.ask(&tr!("Butta via"), &tr!("Le modifiche non sono salvate."), &tr!("Butta via"), true, open) } else { open(a) });
    let serie = e.as_ref().is_some_and(|e| e.repeats_on() && !e.time());
    let time = e.as_ref().is_some_and(|e| e.time());
    c.tab();
    if serie { c.caption(tr!("Fa parte di una serie: le modifiche valgono per tutte le volte.")); }
    if time { c.caption(tr!("È una volta cambiata a mano: le modifiche valgono solo per questa.")); }
    if let Some(e) = &e {
        links(&mut c, e);
        if !e.guests().is_empty() && organizes(a, e) { c.caption(tr!("Se cambi giorno, ora o luogo, gli invitati ricevono un avviso.")); }
    }
    c.field("titolo", tr!("Titolo"), "", &m.heading);
    c.tab();
    c.yes(tr!("Tutto il giorno"), "", m.whole, |a, yes| { let usual = a.store.load().reminders; change(a, |m| { m.whole = yes; if !m.reminders.is_empty() { m.reminders = if yes { vec![900] } else { usual } } }) });
    let h = |t: chrono::NaiveTime| t.format("%H:%M").to_string();
    c.field("dal", tr!("Inizio"), "27/12/2026", &events::written(m.from_the));
    if !m.whole { c.field("alle da", tr!("Dalle"), "9:30", &h(m.time_from)); }
    c.field("al", tr!("Fine"), "27/12/2026", &events::written(m.to));
    if !m.whole { c.field("alle a", tr!("Alle"), "10:30", &h(m.time_to)); }
    if !time {
        c.tab();
        let mut l = vec![(String::new(), tr!("Mai"))];
        if before.as_ref().is_some_and(|p| p.repeat == "custom") { l.push(("custom".into(), tr!("Come ora (regola particolare)"))) }
        l.extend([("daily".into(), tr!("Ogni giorno")), ("weekly".into(), tr!("Ogni settimana")), ("monthly".into(), tr!("Ogni mese")), ("yearly".into(), tr!("Ogni anno"))]);
        c.chosen(tr!("Si ripete"), l, &m.repeat, |a, k| { let k = k.to_string(); change(a, |m| { if k.is_empty() { m.until_day = None } m.repeat = k }) });
        if !m.repeat.is_empty() && m.repeat != "custom" { c.field("fino", tr!("Fino al (facoltativo)"), tr!("Per sempre"), &m.until_day.map(events::written).unwrap_or_default()); }
        if serie && m.repeat.is_empty() { c.error(tr!("Resta solo questo appuntamento: le altre volte, anche quelle passate, spariscono.")); }
    }
    reminders(&mut c, &m);
    c.tab();
    let l = agendas();
    let own = l.iter().find(|x| x["id"] == m.calendar.as_str()).map(|x| s(x, "name").to_string()).unwrap_or_default();
    if e.is_none() { c.chosen(tr!("Calendario"), l.iter().filter(|x| x["writable"] == true).map(|x| (s(x, "id").into(), s(x, "name").into())).collect(), &m.calendar, |a, k| { let k = k.to_string(); change(a, |m| m.calendar = k) }); } else { c.caption(tr!("Calendario") + ": " + &own); }
    c.field("luogo", tr!("Luogo"), "", &m.location).area("note", tr!("Note"), &m.notes);
    invites(a, &mut c, &m, e.as_ref());
    if let Some(e) = &e { guests(a, &mut c, e); }
    if let Some(e) = e {
        let (repeats, heading) = (e.repeats_on(), e.heading());
        c.under_menu("rosso", "i_delete", tr!("Elimina"), move |a, (x, y)| if repeats { a.open_menu(x, y + 110.0, vec![crate::app::entry("una", "i_delete", tr!("Solo questa volta")), crate::app::entry("serie", "i_repeat", tr!("Tutta la serie"))], |a, k| delete(a, k == "una")) } else { a.ask(&tr!("Eliminare questo evento?"), &heading, &tr!("Elimina"), true, |a| delete(a, false)) });
    }
    c.below("tasto", "i_done", tr!("Salva"), save);
    c.show(a, "evento");
}
fn was_changed() -> bool { let now = collect(); K.with_borrow(|k| match (&now, &k.before, &k.form) { (Ok(m), Some(p), _) => m != p, (Ok(m), None, Some(_)) => !m.heading.trim().is_empty() || !m.notes.trim().is_empty(), _ => true }) }
fn save(a: &Rc<App>) {
    let m = match collect() { Ok(m) => m, Err(e) => return a.of(&e) };
    let (e, before) = K.with_borrow(|k| (k.event.clone(), k.before.clone()));
    if let Some(no) = m.error(before.as_ref()) { return a.of(&no) }
    let j = m.json(before.as_ref(), &Local, &events::zone());
    let (from_the, calendar_id, newer) = (m.from_the, m.calendar.clone(), e.is_none());
    let usual = (!m.whole).then(|| m.reminders.clone());
    let (method, body) = match &e { None => ("POST", json!({"calendarId": m.calendar, "event": j})), Some(e) => ("PUT", json!({"target": e.target_spot(), "event": j})) };
    sheet::submit(a, method, "api/events".into(), body, form, move |a, _| {
        if newer { a.store.change(|i| { i.latest_calendar = calendar_id; if let Some(r) = usual { i.reminders = r } }) }
        K.with_borrow_mut(|k| k.day = Some(from_the));
        finished(a, &if newer { tr!("Evento creato") } else { tr!("Evento aggiornato") });
    });
}
fn delete(a: &Rc<App>, choice: bool) {
    let Some(e) = K.with_borrow(|k| k.event.clone()) else { return };
    sheet::submit(a, "POST", "api/events/delete".into(), json!({"target": e.target_spot(), "single": choice, "tz": events::zone()}), form, |a, _| finished(a, &tr!("Evento eliminato")));
}
/// What the server had ready is now old: straight to the current ones.
fn finished(a: &Rc<App>, t: &str) { a.of(t); sheet::open(a, NAME); K.with_borrow_mut(|k| k.is_open = true); draw(a); reload(a) }

// ---- the connected calendars ----

struct Service { label: String, variant: &'static str, url: Option<&'static str>, domains: &'static [&'static str], hint: String, site: Option<&'static str> }
fn services() -> Vec<Service> {
    let x = |label: String, variant, url, domains, hint: String| Service { label, variant, url, domains, hint, site: None };
    vec![
        Service { site: Some("google"), ..x("Google".into(), "ics", None, &["gmail.com", "googlemail.com"], tr!("Sola lettura. In Google Calendar, dal computer: Impostazioni del calendario, «Integra calendario», copia l’«Indirizzo segreto in formato iCal».")) },
        x("iCloud".into(), "caldav", Some("https://caldav.icloud.com/"), &["icloud.com", "me.com", "mac.com"], tr!("Serve una password specifica per le app, da creare su account.apple.com.")),
        x(tr!("Outlook e Microsoft 365"), "ics", None, &["outlook.com", "outlook.it", "hotmail.com", "hotmail.it", "live.com", "live.it", "msn.com"], tr!("Sola lettura. In Outlook sul web: Impostazioni, Calendario, «Calendari condivisi», «Pubblica un calendario», copia il collegamento ICS. L’azienda può averlo disattivato.")),
        x("Yahoo".into(), "caldav", Some("https://caldav.calendar.yahoo.com/"), &["yahoo.com", "yahoo.it", "yahoo.de", "ymail.com"], tr!("Serve una password per le app.")),
        x("Infomaniak".into(), "caldav", Some("https://sync.infomaniak.com/"), &["ik.me", "ikmail.com", "etik.com"], tr!("Il nome utente e la password per le app sono nella pagina «Sincronizza» del calendario Infomaniak.")),
        x("Nextcloud".into(), "caldav", None, &[], tr!("Scrivi l’indirizzo del tuo Nextcloud; serve una password per le app, da Impostazioni, Sicurezza.")),
        x("Fastmail".into(), "caldav", Some("https://caldav.fastmail.com/dav/calendars"), &["fastmail.com", "fastmail.fm"], tr!("Serve una password per le app.")),
        x("GMX".into(), "caldav", Some("https://caldav.gmx.net/begenda/dav/users/"), &["gmx.de", "gmx.net", "gmx.at", "gmx.ch"], String::new()), x("WEB.DE".into(), "caldav", Some("https://caldav.web.de/begenda/dav/users/"), &["web.de"], String::new()),
        x("Posteo".into(), "caldav", Some("https://posteo.de:8443/"), &["posteo.de", "posteo.net"], String::new()), x("Aruba".into(), "caldav", Some("https://syncdav.aruba.it/"), &[], String::new()), x("AOL".into(), "caldav", Some("https://caldav.aol.com/"), &["aol.com"], String::new()),
        x(tr!("Altro CalDAV"), "caldav", None, &[], String::new()), x(tr!("Indirizzo iCal (.ics)"), "ics", None, &[], tr!("Sola lettura: festività, turni, calendari pubblicati.")),
    ]
}
fn handle(a: &Rc<App>) { sheet::open(a, "calendari"); if K.with_borrow(|k| k.sources.iter().flatten().next().is_none()) { choose_service(a) } else { linked_sources(a) } }
fn place(f: &Value) -> String {
    let mut l = if f["kind"] == "google" { vec![s(f, "user").to_string()] } else { vec![s(f, "host").to_string(), s(f, "user").to_string()] };
    if f["kind"] == "ics" { l.push(tr!("sola lettura")) }
    l.retain(|x| !x.is_empty()); l.join(" · ")
}
fn linked_sources(a: &Rc<App>) {
    let mut c = Card::new(tr!("Calendari")).back(open);
    c.mistakes();
    for f in K.with_borrow(|k| k.sources.clone()).unwrap_or_default() {
        let id = s(&f, "id").to_string();
        c.tab(); c.entry(Entry::of(s(&f, "name")).hint(place(&f)).with("i_refresh", tr!("Cerca calendari nuovi"), move |a| sheet::submit(a, "POST", format!("api/calendar-sources/{}/refresh", crate::api::q(&id)), Value::Null, linked_sources, |_, v| sources(v))));
        for x in list(&f["calendars"]) {
            let k = format!("nome {}", s(&x, "id"));
            let y = x.clone();
            c.field_submit(&k, "", tr!("Nome"), s(&x, "name"), { let k = k.clone(); move |a| { let mut y = y.clone(); y["name"] = v(&k).trim().into(); if !s(&y, "name").is_empty() { save_agenda(a, &y, linked_sources) } } });
            let tints: Vec<Color> = themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect();
            let now = themes::TINTS.iter().position(|t| themes::rgb(t.1) == themes::from_text(s(&x, "color")));
            c.tints(tints, now, move |a, n| { let mut y = x.clone(); y["color"] = format!("#{:06x}", themes::TINTS[n].1).into(); save_agenda(a, &y, linked_sources) });
        }
        let (id, label) = (s(&f, "id").to_string(), s(&f, "name").to_string());
        c.icon_button("rosso", "", tr!("Scollega"), move |a| { let id = id.clone(); a.ask(&tr!("Scollega"), &tr!("Scollegare {0}? Gli eventi restano dove sono, qui non si vedranno più.", label), &tr!("Scollega"), true, move |a| sheet::submit(a, "DELETE", format!("api/calendar-sources/{}", crate::api::q(&id)), Value::Null, linked_sources, |_, v| sources(v))) });
    }
    c.tab(); c.caption(tr!("Gli eventi restano sul loro servizio: Posta li legge al momento."));
    c.below("tasto", "i_plus", tr!("Collega un calendario"), choose_service);
    c.show(a, "calendari");
}
fn choose_service(a: &Rc<App>) {
    let placeholder = K.with_borrow(|k| k.sources.iter().flatten().next().is_none());
    let mut c = Card::new(tr!("Collega un calendario")).back(move |a| if placeholder { open(a) } else { linked_sources(a) });
    c.tab();
    for (i, x) in services().into_iter().enumerate() { c.entry(Entry::of(x.label).glyph(if x.site.is_some() { "i_google" } else { "i_calendar" }).tap(move |a| { sheet::open(a, "servizio"); sheet::put("quale", i.into()); service(a) })); }
    c.show(a, "calendari/servizi");
}
fn service(a: &Rc<App>) {
    let x = services().swap_remove(datum("quale").and_then(|q| q.as_u64()).unwrap_or(0) as usize);
    let mut c = Card::new(&x.label).back(|a| { sheet::open(a, "calendari"); choose_service(a) });
    c.tab();
    let sign_ins: Vec<String> = list(&a.p.borrow().io["oauth"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect();
    if let Some(who) = x.site && sign_ins.iter().any(|y| y == who) && !sheet::c_e("a mano") {
        site_sign_in::push(&mut c, who, site_sign_in::What::Calendars, json!({"email": "", "displayName": "", "color": ""}), service, |a, notice| { if let Some(t) = notice { a.of(&t) } sheet::open(a, "calendari"); let api = a.api.clone(); a.run(async move { api.load("api/calendars").await }, |a, r| { if let Ok(v) = r { sources(v) } if here("calendari") { linked_sources(a) } }); linked_sources(a) });
        c.icon_button("tasto2", "", tr!("Usa l’indirizzo segreto iCal, in sola lettura"), |a| { sheet::write_down("a mano", "1"); service(a) });
        return c.show(a, "servizio");
    }
    c.caption(&x.hint);
    if x.site.is_some() && sign_ins.is_empty() { c.caption(tr!("Così vedi soltanto gli appuntamenti. Per modificarli serve l’accesso con Google: lo accende chi gestisce questo server, da Impostazioni, Accessi.")); }
    if x.url.is_none() { c.field("url", if x.variant == "ics" { tr!("Indirizzo del calendario") } else { tr!("Indirizzo del server") }, if x.variant == "ics" { "https://…/basic.ics" } else { "https://cloud.example.com" }, ""); if x.variant == "ics" { c.caption(tr!("Chi ha questo indirizzo legge il calendario: Posta lo tiene cifrato e non lo mostra più.")); } }
    if x.variant == "caldav" {
        let my = a.p.borrow().mailboxes.iter().find(|c| c.email.rsplit('@').next().is_some_and(|d| x.domains.contains(&d.to_lowercase().as_str()))).map(|c| c.email.clone()).unwrap_or_default();
        c.field("utente", tr!("Nome utente"), "", &my).secret("parola", "Password", "");
    }
    c.field("nome", tr!("Nome (facoltativo)"), &x.label, "").mistakes();
    c.below("tasto", "", if sheet::busy() { tr!("Mi collego…") } else { tr!("Collega") }, move |a| {
        let ics = x.variant == "ics";
        let label = v("nome").trim().to_string();
        let j = json!({"kind": x.variant, "name": if label.is_empty() { x.label.clone() } else { label }, "url": x.url.map_or_else(|| v("url").trim().to_string(), Into::into), "user": if ics { String::new() } else { v("utente").trim().into() }, "password": if ics { String::new() } else { v("parola") }});
        sheet::submit(a, "POST", "api/calendar-sources".into(), j, service, |a, v| { sources(v); sheet::open(a, "calendari"); linked_sources(a) });
    });
    c.show(a, "servizio");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn i_services() {
        for x in services() { assert!(x.variant == "ics" || x.variant == "caldav"); if let Some(u) = x.url { assert!(u.starts_with("https://") && x.variant == "caldav", "{}", x.label) } }
        assert_eq!(big("è marzo".into()), "È marzo");
        assert_eq!((place(&json!({"kind": "ics", "host": "example.com", "user": ""})), place(&json!({"kind": "google", "host": "x", "user": "a@b.c"}))), ("example.com · sola lettura".into(), "a@b.c".into()));
    }
}
