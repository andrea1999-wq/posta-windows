//! One event: its page to read, its form, and what is sent to the server. The sums are in `events.rs`.
use crate::{
    app::App,
    calendar::{K, capitalized, label, open, reload_open, visible_calendars},
    events::{self, EventData, FormBody, today},
    places, recipients, reminders,
    sheet::{self, Card, Entry, list, text_of, typed},
};
use chrono::{Datelike, Local, NaiveDate};
use serde_json::{Value, json};
use std::rc::Rc;

/// What a newer server knows of the notices; null with an older one, which has no reminders and no invitations either.
pub fn alerts(a: &App) -> Value {
    a.p.borrow().preference("calendarAlerts").clone()
}
/// Back to the calendar, or to the message the event was made from.
fn leave(a: &Rc<App>) {
    if K.with_borrow(|k| k.from_mail) { crate::more::close(a) } else { open(a) }
}

/// Where a new one goes: the calendar used last, or the first that is seen.
pub fn usual_calendar(a: &App) -> Option<String> {
    let l: Vec<Value> = visible_calendars().into_iter().filter(|x| x["writable"] == true).collect();
    let latest = a.store.load().latest_calendar;
    l.iter()
        .find(|x| x["id"] == latest.as_str())
        .or_else(|| l.iter().find(|x| x["visible"] == true))
        .or(l.first())
        .map(|x| text_of(x, "id").into())
}
pub fn new_event(a: &Rc<App>, g: NaiveDate, at: Option<u32>) {
    let Some(c) = usual_calendar(a) else { return a.say(&tr!("I calendari collegati si possono solo leggere.")) };
    let mut m = FormBody::new_event(&c, g, Local::now().naive_local(), at);
    m.reminders = reminders::usual(&alerts(a), false).unwrap_or_default();
    open_form(a, None, m);
}
/// Out of what a message says: day, time and place, to look at before saving.
pub fn from_message(a: &Rc<App>, route: String) {
    a.say(&tr!("Cerco giorno e ora nel messaggio…"));
    let api = a.api.clone();
    a.run(
        async move {
            Ok((
                api.load("api/calendars").await?,
                api.load(&format!("api/message/event?{route}&tz={}", crate::api::escape(&events::zone()))).await?,
            ))
        },
        |a, r| {
            let (calendars, found) = match r {
                Ok(x) => x,
                Err(e) => return a.mistake(&e),
            };
            a.f.set_notice_open(false);
            crate::calendar::sources(calendars);
            let Some(c) = usual_calendar(a) else {
                return a.say(&tr!("Per creare un evento collega prima un calendario, dal menu Calendario."));
            };
            let alert_settings = alerts(a);
            let mut m = FormBody::proposed(&found, &c, &Local);
            m.reminders = reminders::usual(&alert_settings, m.whole).unwrap_or_default();
            open_form(a, None, m);
            K.with_borrow_mut(|k| k.from_mail = true);
        },
    );
}
pub fn show(a: &Rc<App>, e: EventData) {
    if e.change() {
        let m = FormBody::of(&e);
        return open_form(a, Some(e), m);
    }
    let mut c = Card::new(e.heading()).back(open);
    c.tab();
    c.heading(format!("{} {}\n{}", capitalized(label(e.first)), e.first.year(), e.moment()));
    links(&mut c, &e.v, true);
    for (k, n) in [("location", tr!("Luogo")), ("description", tr!("Note"))] {
        if !text_of(&e.v, k).trim().is_empty() {
            c.tab();
            c.heading(n).read_only(text_of(&e.v, k));
        }
    }
    guests(&mut c, &e, false);
    c.caption(tr!(
        "{0}: questo calendario si può solo leggere.",
        visible_calendars()
            .iter()
            .find(|x| x["id"] == e.v["calendarId"])
            .map(|x| text_of(x, "name").to_string())
            .unwrap_or_default()
    ));
    sheet::open(a, "evento");
    c.show(a, "evento");
}
/// Into the online meeting, or to the place on the map.
pub fn links(c: &mut Card, e: &Value, with_place: bool) {
    if let Some(u) = e["join"].as_str().map(String::from) {
        c.icon_button("tasto", "i_video", tr!("Partecipa"), move |_| crate::file::outside(&u));
    }
    if let Some(u) = places::map(text_of(e, "location")).filter(|_| with_place) {
        c.icon_button("tasto2", "i_place", tr!("Apri in Google Maps"), move |_| crate::file::outside(&u));
    }
}
/// Drawing and name of what a guest answered.
pub fn answered(state: &str) -> (&'static str, String) {
    match state {
        "accepted" => ("i_done", tr!("Ci sarà")),
        "declined" => ("i_close", tr!("Non ci sarà")),
        "tentative" => ("i_help", tr!("Forse")),
        _ => ("i_clock", tr!("Non ha ancora risposto")),
    }
}
fn guests(c: &mut Card, e: &EventData, ours: bool) {
    let l = list(&e.v["guests"]);
    // An older server only gives the addresses.
    let plain: Vec<String> = list(&e.v["attendees"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect();
    if l.is_empty() && plain.is_empty() {
        return;
    }
    c.tab();
    c.heading(if l.is_empty() { tr!("Invitati") } else { tr!("Risposte") });
    if l.is_empty() {
        c.caption(plain.join(", "));
    }
    for g in &l {
        let (glyph, said) = answered(text_of(g, "state"));
        let n = text_of(g, "name");
        c.entry(Entry::of(if n.is_empty() { text_of(g, "address") } else { n }).hint(said).glyph(glyph));
    }
    if let Some(o) = e.v["organizer"].as_str().filter(|_| !ours) {
        c.caption(tr!("Organizza {0}", o));
    }
}
/// Whether the guests are ours to invite, and the address of Google if it's Google that writes to them.
fn hosts(a: &App, e: Option<&EventData>, calendar: &str) -> (bool, Option<String>) {
    let google = K.with_borrow(|k| {
        k.sources
            .iter()
            .flatten()
            .find(|f| list(&f["calendars"]).iter().any(|x| x["id"] == calendar))
            .filter(|f| f["kind"] == "google")
            .map(|f| text_of(f, "user").to_string())
    });
    let ours = e
        .and_then(|e| e.v["organizer"].as_str())
        .is_none_or(|o| a.p.borrow().own(o) || google.as_deref().is_some_and(|g| g.eq_ignore_ascii_case(o)));
    (ours, google)
}
fn open_form(a: &Rc<App>, e: Option<EventData>, m: FormBody) {
    sheet::open(a, "evento");
    K.with_borrow_mut(|k| {
        k.from_mail = false;
        k.before = e.is_some().then(|| m.clone());
        k.event = e;
        k.form = Some(m)
    });
    sheet::set_typed("iniziale", "1");
    form(a);
}
/// What is typed goes into the form; a date that can't be read is the error.
fn collect() -> Result<FormBody, String> {
    let mut m = K.with_borrow(|k| k.form.clone()).ok_or_else(String::new)?;
    if !sheet::has("titolo") {
        return Ok(m);
    }
    m.heading = typed("titolo");
    m.location = typed("luogo");
    m.notes = typed("note");
    if sheet::has("invitati") {
        m.guests = recipients::clean(&typed("invitati"))
    }
    let year = today().year();
    let g = |k: &str| {
        events::read_day(&typed(k), year)
            .ok_or_else(|| tr!("“{0}” non è una data: scrivila come 27/12/2026.", typed(k)))
    };
    let h = |k: &str, now| {
        if m.whole || !sheet::has(k) {
            Ok(now)
        } else {
            events::read_time(&typed(k)).ok_or_else(|| tr!("“{0}” non è un’ora: scrivila come 9:30.", typed(k)))
        }
    };
    let (d, t) = (g("dal")?, h("alle da", m.time_from)?);
    let (to, at) = (g("al")?, h("alle a", m.time_to)?);
    let end_touched = to != m.to || at != m.time_to;
    if (d, t) != (m.from_day, m.time_from) {
        m = m.with_start(d, t)
    }
    if end_touched {
        m.to = to;
        m.time_to = at
    }
    if sheet::has("fino") {
        m.until_day = if typed("fino").trim().is_empty() { None } else { Some(g("fino")?) }
    }
    Ok(m)
}
/// Changes the form with what was typed so far, then draws it again.
fn change(a: &Rc<App>, f: impl FnOnce(&mut FormBody)) {
    match collect() {
        Ok(mut m) => {
            f(&mut m);
            K.with_borrow_mut(|k| k.form = Some(m));
            for k in ["dal", "alle da", "al", "alle a", "fino"] {
                sheet::clear(k)
            }
            form(a)
        }
        Err(e) => a.say(&e),
    }
}
pub fn form(a: &Rc<App>) {
    let Some((m, e, before)) = K.with_borrow(|k| Some((k.form.clone()?, k.event.clone(), k.before.clone()))) else {
        return;
    };
    let mut c = Card::new(if e.is_none() { tr!("Nuovo evento") } else { tr!("Modifica evento") }).back(|a| {
        if was_changed() {
            a.ask(&tr!("Butta via"), &tr!("Le modifiche non sono salvate."), &tr!("Butta via"), true, leave)
        } else {
            leave(a)
        }
    });
    let alert_settings = alerts(a);
    let (ours, google) = hosts(a, e.as_ref(), &m.calendar);
    let series = e.as_ref().is_some_and(|e| e.repeats_on() && !e.time());
    let time = e.as_ref().is_some_and(|e| e.time());
    c.tab();
    if series {
        c.caption(tr!("Fa parte di una serie: le modifiche valgono per tutte le volte."));
    }
    if time {
        c.caption(tr!("È una volta cambiata a mano: le modifiche valgono solo per questa."));
    }
    if let Some(e) = &e {
        links(&mut c, &e.v, false);
    }
    if e.as_ref().is_some_and(|e| !list(&e.v["attendees"]).is_empty() || !list(&e.v["guests"]).is_empty()) {
        if alert_settings.is_null() {
            c.caption(tr!("Ci sono invitati: Posta non li avvisa dei cambiamenti. Il servizio del calendario potrebbe farlo da solo."));
        } else if ours {
            c.caption(tr!("Se cambi giorno, ora o luogo, gli invitati ricevono un avviso."));
        }
    }
    c.field("titolo", tr!("Titolo"), "", &m.heading);
    c.tab();
    c.switch(tr!("Tutto il giorno"), "", m.whole, |a, yes| {
        let usual = reminders::usual(&alerts(a), yes);
        change(a, |m| {
            m.whole = yes;
            if let Some(l) = usual {
                m.reminders = l
            }
        })
    });
    let h = |t: chrono::NaiveTime| t.format("%H:%M").to_string();
    c.field("dal", tr!("Inizio"), "27/12/2026", &events::write_date(m.from_day));
    if !m.whole {
        c.field("alle da", tr!("Dalle"), "9:30", &h(m.time_from));
    }
    c.field("al", tr!("Fine"), "27/12/2026", &events::write_date(m.to));
    if !m.whole {
        c.field("alle a", tr!("Alle"), "10:30", &h(m.time_to));
    }
    if !time {
        c.tab();
        let mut l = vec![(String::new(), tr!("Mai"))];
        if before.as_ref().is_some_and(|p| p.repeat == "custom") {
            l.push(("custom".into(), tr!("Come ora (regola particolare)")))
        }
        l.extend([
            ("daily".into(), tr!("Ogni giorno")),
            ("weekly".into(), tr!("Ogni settimana")),
            ("monthly".into(), tr!("Ogni mese")),
            ("yearly".into(), tr!("Ogni anno")),
        ]);
        c.chosen(tr!("Si ripete"), l, &m.repeat, |a, k| {
            let k = k.to_string();
            change(a, |m| {
                if k.is_empty() {
                    m.until_day = None
                }
                m.repeat = k
            })
        });
        if !m.repeat.is_empty() && m.repeat != "custom" {
            c.field(
                "fino",
                tr!("Fino al (facoltativo)"),
                tr!("Per sempre"),
                &m.until_day.map(events::write_date).unwrap_or_default(),
            );
        }
        if series && m.repeat.is_empty() {
            c.error(tr!("Resta solo questo appuntamento: le altre volte, anche quelle passate, spariscono."));
        }
    }
    if !alert_settings.is_null() {
        c.tab();
        reminders::push(&mut c, tr!("Promemoria"), m.whole, &m.reminders, |a, l| change(a, |m| m.reminders = l));
    }
    c.tab();
    let l = visible_calendars();
    let own =
        l.iter().find(|x| x["id"] == m.calendar.as_str()).map(|x| text_of(x, "name").to_string()).unwrap_or_default();
    if e.is_none() {
        c.chosen(
            tr!("Calendario"),
            l.iter()
                .filter(|x| x["writable"] == true)
                .map(|x| (text_of(x, "id").into(), text_of(x, "name").into()))
                .collect(),
            &m.calendar,
            |a, k| {
                let k = k.to_string();
                change(a, |m| m.calendar = k)
            },
        );
    } else {
        c.caption(tr!("Calendario") + ": " + &own);
    }
    c.tab();
    places::field(&mut c, &m.location, !alert_settings.is_null(), form);
    c.tab();
    if !alert_settings.is_null() && ours && !time && (google.is_some() || !a.p.borrow().mailboxes.is_empty()) {
        invite(a, &mut c, &m, e.as_ref(), google.is_some());
    }
    c.area("note", tr!("Note"), &m.notes);
    if let Some(e) = &e {
        guests(&mut c, e, ours);
    }
    if let Some(e) = e {
        let (repeats, heading) = (e.repeats_on(), e.heading());
        c.footer_menu("rosso", "i_delete", tr!("Elimina"), move |a, (x, y)| {
            if repeats {
                a.open_menu(
                    x,
                    y + 110.0,
                    vec![
                        crate::app::entry("una", "i_delete", tr!("Solo questa volta")),
                        crate::app::entry("serie", "i_repeat", tr!("Tutta la serie")),
                    ],
                    |a, k| delete(a, k == "una"),
                )
            } else {
                a.ask(&tr!("Eliminare questo evento?"), &heading, &tr!("Elimina"), true, |a| delete(a, false))
            }
        });
    }
    c.footer_button("tasto", "i_done", tr!("Salva"), save);
    c.show(a, "evento");
}
fn invite(a: &App, c: &mut Card, m: &FormBody, e: Option<&EventData>, google: bool) {
    c.field("invitati", tr!("Invita"), "ada@example.com, ida@example.org", &m.guests);
    if google {
        c.caption(tr!("Gli inviti li manda Google, dal tuo indirizzo."));
        return;
    }
    let l: Vec<(String, String)> = a.p.borrow().mailboxes.iter().map(|x| (x.id.clone(), x.email.clone())).collect();
    // Once they left, they keep leaving from the same one.
    if l.len() < 2 || e.is_some_and(|e| !list(&e.v["guests"]).is_empty()) {
        return;
    }
    let now = if m.sender.is_empty() { l[0].0.clone() } else { m.sender.clone() };
    c.chosen(tr!("Gli inviti partono da"), l, &now, |a, k| {
        let k = k.to_string();
        change(a, |m| m.sender = k)
    });
}
fn was_changed() -> bool {
    let now = collect();
    K.with_borrow(|k| match (&now, &k.before, &k.form) {
        (Ok(m), Some(p), _) => m != p,
        (Ok(m), None, Some(_)) => !m.heading.trim().is_empty() || !m.notes.trim().is_empty(),
        _ => true,
    })
}
fn save(a: &Rc<App>) {
    let m = match collect() {
        Ok(m) => m,
        Err(e) => return a.say(&e),
    };
    let (e, before) = K.with_borrow(|k| (k.event.clone(), k.before.clone()));
    if let Some(no) = m.error(before.as_ref()) {
        return a.say(&no);
    }
    if let Some(x) = recipients::wrong(&m.guests) {
        return a.say(&tr!("“{0}” non è un indirizzo.", x));
    }
    let j = m.json(before.as_ref(), &Local, &events::zone());
    let (from_day, calendar_id, newer) = (m.from_day, m.calendar.clone(), e.is_none());
    let (method, body) = match &e {
        None => ("POST", json!({"calendarId": m.calendar, "event": j})),
        Some(e) => ("PUT", json!({"target": e.target_spot(), "event": j})),
    };
    sheet::submit(a, method, "api/events".into(), body, form, move |a, _| {
        if newer {
            a.store.change(|i| i.latest_calendar = calendar_id)
        }
        K.with_borrow_mut(|k| k.day = Some(from_day));
        finished(a, &if newer { tr!("Evento creato") } else { tr!("Evento aggiornato") });
    });
}
fn delete(a: &Rc<App>, choice: bool) {
    let Some(e) = K.with_borrow(|k| k.event.clone()) else { return };
    sheet::submit(
        a,
        "POST",
        "api/events/delete".into(),
        json!({"target": e.target_spot(), "single": choice, "tz": events::zone()}),
        form,
        |a, _| finished(a, &tr!("Evento eliminato")),
    );
}
/// What the server had ready is now old: straight to the current ones.
fn finished(a: &Rc<App>, t: &str) {
    a.say(t);
    if K.with_borrow(|k| k.from_mail) {
        return crate::more::close(a);
    }
    reload_open(a)
}

// ---- moved with the mouse ----

/// Moved by days and minutes, or with `stretch` longer by those minutes. A series, or one with guests, asks first.
pub fn move_by(a: &Rc<App>, e: EventData, days: i64, minutes: i64, stretch: bool) {
    if !e.change() || days == 0 && minutes == 0 {
        return;
    }
    let m = e.moved(days, minutes, stretch);
    let (series, invited) = (e.repeats_on() && !e.time(), !list(&e.v["guests"]).is_empty());
    let explain = [
        series.then(|| tr!("Fa parte di una serie: si spostano tutte le volte.")),
        invited.then(|| tr!("Gli invitati ricevono un avviso.")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    let heading = tr!("Spostare “{0}”?", e.heading());
    let go = move |a: &Rc<App>| {
        let j = m.json(Some(&m), &Local, &events::zone());
        a.say(&tr!("Un momento…"));
        a.submit("PUT", "api/events".into(), json!({"target": e.target_spot(), "event": j}), |a, _| {
            a.say(&tr!("Evento aggiornato"));
            reload_open(a)
        });
    };
    if explain.is_empty() { go(a) } else { a.ask(&heading, &explain, &tr!("Sposta"), false, go) }
}
