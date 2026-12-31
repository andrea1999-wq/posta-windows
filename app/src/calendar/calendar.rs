//! The calendar: month, week or list, the events and the connected calendars. The sums are in `events.rs`, one event in `event.rs`.
use crate::{
    C, CalendarItem, Day, G, Lock,
    app::App,
    connected::handle,
    dates,
    event::{self, new_event},
    events::{self, EventData, FormBody, of_day, parse_date, today},
    sheet::{self, Card, Entry, is_open, list, text_of, typed},
    themes,
};
use chrono::{Datelike, Days, Local, Months, NaiveDate, TimeZone, Timelike};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle, ModelRc, VecModel};
use std::{cell::RefCell, rc::Rc};

#[derive(Default)]
pub struct CalendarOf {
    pub day: Option<NaiveDate>,
    pub sources: Option<Vec<Value>>,
    events: Vec<EventData>,
    errors: Vec<String>,
    read: String,
    is_open: bool,
    /** The event being changed and how it was. */
    pub event: Option<EventData>,
    pub form: Option<FormBody>,
    pub before: Option<FormBody>,
    /** The form was opened from a message: it goes back there. */
    pub from_mail: bool,
    /** What was found, and the words. */
    found: Vec<EventData>,
    words: String,
}
thread_local!(pub static K: RefCell<CalendarOf> = RefCell::default());
pub const NAME: &str = "calendario";
fn model<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(l))
}
/// Another page takes its place.
pub fn go_away() {
    K.with_borrow_mut(|k| k.is_open = false)
}
fn day() -> NaiveDate {
    K.with_borrow(|k| k.day).unwrap_or_else(today)
}
pub fn visible_calendars() -> Vec<Value> {
    K.with_borrow(|k| k.sources.iter().flatten().flat_map(|f| list(&f["calendars"])).collect())
}
fn view(a: &App) -> usize {
    a.store.load().calendar_view.min(2)
}
fn days(a: &App) -> Vec<NaiveDate> {
    let g = day();
    match view(a) {
        0 => events::month(g),
        1 => events::file_row(events::monday(g), 7),
        _ => events::file_row(g, 42),
    }
}
pub fn capitalized(t: String) -> String {
    let mut c = t.chars();
    c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str())
}
pub fn label(g: NaiveDate) -> String {
    format!("{} {} {}", dates::day(g.weekday().num_days_from_monday(), true), g.day(), dates::month(g.month(), true))
}
fn tint_of(a: &App, e: &EventData, l: &[Value]) -> Color {
    l.iter()
        .find(|x| x["id"] == e.v["calendarId"])
        .map_or_else(|| a.f.global::<C>().get_muted(), |x| themes::from_text(text_of(x, "color")))
}

pub fn open(a: &Rc<App>) {
    sheet::open(a, NAME);
    K.with_borrow_mut(|k| {
        k.is_open = true;
        k.read.clear();
        k.day.get_or_insert_with(today);
    });
    draw(a);
    read_sources(a);
}
fn read_sources(a: &Rc<App>) {
    let api = a.api.clone();
    a.run(async move { api.load("api/calendars").await }, |a, r| {
        match r {
            Ok(v) => sources(v),
            Err(e) => K.with_borrow_mut(|k| k.errors = vec![e.explain()]),
        }
        if is_open(NAME) {
            draw(a);
            load(a, true)
        }
    });
}
pub fn sources(v: Value) {
    K.with_borrow_mut(|k| {
        k.sources = Some(list(&v));
        k.errors.clear();
        k.read.clear()
    })
}
/// `presto`: first what the server has ready, then the current ones.
fn load(a: &Rc<App>, soon: bool) {
    if visible_calendars().is_empty() {
        K.with_borrow_mut(|k| k.events.clear());
        return;
    }
    let g = days(a);
    let ist = |d: NaiveDate| {
        Local
            .from_local_datetime(&d.and_hms_opt(0, 0, 0).unwrap())
            .earliest()
            .map(|t| dates::iso(t.timestamp_millis()))
            .unwrap_or_default()
    };
    let which = format!(
        "from={}&to={}&tz={}",
        crate::api::escape(&ist(g[0])),
        crate::api::escape(&ist(g[g.len() - 1] + Days::new(1))),
        crate::api::escape(&events::zone())
    );
    if K.with_borrow(|k| k.read == which) {
        return;
    }
    K.with_borrow_mut(|k| k.read = which.clone());
    sheet::set_typed("leggo", "1");
    let (api, route) = (a.api.clone(), format!("api/events?{which}{}", if soon { "&fast=1" } else { "" }));
    a.run(async move { api.load(&route).await }, move |a, r| {
        if K.with_borrow(|k| k.read != which) {
            return;
        }
        sheet::clear("leggo");
        let mut again = false;
        K.with_borrow_mut(|k| match r {
            Ok(v) => {
                again = soon && v["stale"] == true;
                k.events = list(&v["events"]).into_iter().filter_map(|e| EventData::of(e, &Local)).collect();
                k.errors = list(&v["errors"])
                    .iter()
                    .map(|e| format!("{}: {}", text_of(e, "name"), text_of(e, "error")))
                    .collect()
            }
            Err(e) => {
                k.read.clear();
                k.errors = vec![e.explain()]
            }
        });
        if is_open(NAME) {
            draw(a);
            if again {
                reload(a)
            }
        }
    });
}
fn reload(a: &Rc<App>) {
    K.with_borrow_mut(|k| k.read.clear());
    load(a, false)
}
fn go(a: &Rc<App>, g: NaiveDate) {
    K.with_borrow_mut(|k| k.day = Some(g));
    draw(a);
    load(a, true)
}
/// After an event was saved, moved or removed.
pub fn reload_open(a: &Rc<App>) {
    sheet::open(a, NAME);
    K.with_borrow_mut(|k| k.is_open = true);
    draw(a);
    reload(a)
}
/// From a notice: the calendar at that day, "2026-12-28".
pub fn open_at(a: &Rc<App>, day: &str) {
    if let Some(d) = parse_date(day) {
        K.with_borrow_mut(|k| k.day = Some(d))
    }
    open(a)
}
fn open_event(a: &Rc<App>, i: usize) {
    if let Some(e) = K.with_borrow(|k| k.events.get(i).cloned()) {
        event::show(a, e)
    }
}
fn move_to(a: &Rc<App>, forward: bool) {
    let g = day();
    go(
        a,
        match (view(a), forward) {
            (0, true) => g + Months::new(1),
            (0, false) => g - Months::new(1),
            (1, true) => g + Days::new(7),
            (1, false) => g - Days::new(7),
            (_, true) => g + Days::new(42),
            (_, false) => g - Days::new(42),
        },
    );
}

fn draw(a: &Rc<App>) {
    if !K.with_borrow(|k| k.is_open) {
        return;
    }
    let (g, which_is, shown_days) = (day(), view(a), days(a));
    let file_row =
        |origin: NaiveDate, b: NaiveDate| format!("{} – {}", dates::day_of_month(origin), dates::day_of_month(b));
    let heading = if which_is == 0 {
        capitalized(format!("{} {}", dates::month(g.month(), true), g.year()))
    } else {
        file_row(shown_days[0], shown_days[shown_days.len() - 1])
    };
    let l = visible_calendars();
    let (ev, errors, loaded) = K.with_borrow(|k| (k.events.clone(), k.errors.clone(), k.sources.is_some()));
    let mut c = Card::new(heading).wide().waiting(sheet::has("leggo") || !loaded && errors.is_empty());
    c.header_button("tasto2", "", tr!("Oggi"), true, |a, _| go(a, today()));
    c.header_button("", "i_left", tr!("Indietro"), false, |a, _| move_to(a, false)).header_button(
        "",
        "i_right",
        tr!("Avanti"),
        false,
        |a, _| move_to(a, true),
    );
    if !event::alerts(a).is_null() && !l.is_empty() {
        c.header_button("", "i_search", tr!("Cerca"), false, |a, _| look_for(a));
    }
    if l.iter().any(|x| x["writable"] == true) {
        c.header_button("tasto", "i_plus", tr!("Nuovo evento"), true, |a, _| new_event(a, day(), None));
    }
    c.tab();
    for e in errors {
        c.error(e);
    }
    if loaded && l.is_empty() {
        c.heading(tr!("Ancora nessun calendario.")).icon_button(
            "tasto",
            "i_calendar_add",
            tr!("Collega un calendario"),
            handle,
        );
        return c.show(a, NAME);
    }
    c.cards(vec![tr!("Mese"), tr!("Settimana"), tr!("Elenco")], which_is, |a, n| {
        a.store.change(|i| i.calendar_view = n);
        draw(a);
        load(a, true)
    });
    let now = today();
    let grid = a.f.global::<G>();
    grid.set_week(model((0..7).map(|n| dates::day(n, false).into()).collect()));
    if which_is < 2 {
        grid.set_days(model(
            shown_days
                .iter()
                .map(|d| {
                    let day_events: Vec<_> =
                        of_day(&ev, *d).into_iter().filter(|(_, e)| which_is == 0 || e.whole).collect();
                    Day {
                        id: d.to_string().into(),
                        number: d.day() as i32,
                        label: if which_is == 0 {
                            label(*d)
                        } else {
                            dates::day(d.weekday().num_days_from_monday(), false).into()
                        }
                        .into(),
                        today: *d == now,
                        selected: *d == g,
                        outside: d.month() != g.month(),
                        rest: (day_events.len() as i32 - 3).max(0),
                        engagements: model(
                            day_events
                                .iter()
                                .take(3)
                                .map(|(i, e)| CalendarItem {
                                    moves: e.change(),
                                    id: i.to_string().into(),
                                    heading: if e.whole {
                                        e.heading()
                                    } else {
                                        format!("{} {}", e.origin.format("%H:%M"), e.heading())
                                    }
                                    .into(),
                                    tint: tint_of(a, e, &l),
                                })
                                .collect(),
                        ),
                    }
                })
                .collect(),
        ));
    }
    if which_is == 1 {
        grid.set_blocks(model(
            shown_days
                .iter()
                .enumerate()
                .flat_map(|(i, d)| {
                    events::spots(&ev, *d)
                        .into_iter()
                        .map(|p| {
                            let e = &ev[p.which];
                            Lock {
                                moves: e.change(),
                                ends: e.change() && e.latest == *d,
                                id: p.which.to_string().into(),
                                heading: e.heading().into(),
                                now: e.moment().into(),
                                tint: tint_of(a, e, &l),
                                day: i as i32,
                                origin: p.origin,
                                a: p.a,
                                column: p.column,
                                columns: p.columns,
                            }
                        })
                        .collect::<Vec<_>>()
                })
                .collect(),
        ));
        let h = Local::now();
        grid.set_right_now((h.hour() * 60 + h.minute()) as i32);
        grid.set_today(shown_days.iter().position(|d| *d == now).map_or(-1, |n| n as i32));
    }
    if which_is < 2 {
        let shown_days = shown_days.clone();
        c.grid(if which_is == 0 { "mese" } else { "settimana" }, move |a, what, x| match what {
            "giorno" => {
                if let Some(d) = parse_date(x) {
                    if d.month() != day().month() {
                        go(a, d)
                    } else {
                        K.with_borrow_mut(|k| k.day = Some(d));
                        draw(a)
                    }
                }
            }
            "nuovo" => {
                if let Some(d) = parse_date(x) {
                    new_event(a, d, None)
                }
            }
            "ora" => {
                if let Some((d, h)) = x
                    .split_once(' ')
                    .and_then(|(d, h)| Some((*shown_days.get(d.parse::<usize>().ok()?)?, h.parse().ok()?)))
                {
                    new_event(a, d, Some(h))
                }
            }
            "sposta" | "allunga" => {
                let n: Vec<i64> = x.split(' ').filter_map(|n| n.parse().ok()).collect();
                if let [i, days, minutes] = n[..]
                    && let Some(e) = K.with_borrow(|k| k.events.get(i as usize).cloned())
                {
                    event::move_by(a, e, days, minutes, what == "allunga")
                }
            }
            _ => open_event(a, x.parse().unwrap_or(usize::MAX)),
        });
    }
    let said = |d: NaiveDate| if d == now { tr!("Oggi, {0}", label(d)) } else { capitalized(label(d)) };
    let entry = |i: usize, e: &EventData| {
        let location = text_of(&e.v, "location");
        let mut hint = e.moment();
        if !location.trim().is_empty() {
            hint += &format!(" · {location}")
        }
        if e.repeats_on() {
            hint += &format!(" · {}", tr!("Si ripete"))
        }
        Entry::of(e.heading()).hint(hint).tint(tint_of(a, e, &l)).tap(move |a| open_event(a, i))
    };
    if which_is < 2 {
        c.tab();
        c.heading(said(g));
        let day_events = of_day(&ev, g);
        if day_events.is_empty() {
            c.caption(tr!("Niente in programma."));
        }
        for (i, e) in day_events {
            c.entry(entry(i, e));
        }
    } else {
        if ev.is_empty() && !sheet::has("leggo") {
            c.caption(tr!("Niente in programma nelle prossime sei settimane."));
        }
        for d in &shown_days {
            let day_events = of_day(&ev, *d);
            if day_events.is_empty() {
                continue;
            }
            c.tab();
            c.heading(said(*d));
            for (i, e) in day_events {
                c.entry(entry(i, e));
            }
        }
    }
    c.tab();
    c.heading(tr!("Calendari"));
    for x in &l {
        let y = x.clone();
        c.switch(
            text_of(x, "name"),
            if x["writable"] == true { String::new() } else { tr!("sola lettura") },
            x["visible"] == true,
            move |a, yes| {
                let mut y = y.clone();
                y["visible"] = yes.into();
                save_agenda(a, &y, draw)
            },
        );
    }
    c.icon_button("tasto2", "i_settings", tr!("Gestisci i calendari"), handle);
    c.show(a, NAME);
}
/// The search among the events, from a year ago to a year from now.
fn look_for(a: &Rc<App>) {
    K.with_borrow_mut(|k| {
        k.found.clear();
        k.words.clear()
    });
    sheet::open(a, "cerca eventi");
    results(a)
}
fn results(a: &Rc<App>) {
    let (l, words) = K.with_borrow(|k| (k.found.clone(), k.words.clone()));
    let mut c = Card::new(tr!("Cerca fra gli appuntamenti")).back(open).waiting(sheet::has("cerco"));
    c.tab();
    c.mistakes();
    c.field_submit("parole", "", tr!("Scrivi un titolo, un luogo o una persona."), "", search).icon_button(
        "tasto2",
        "i_search",
        tr!("Cerca"),
        search,
    );
    if l.is_empty() && !words.is_empty() && !sheet::has("cerco") {
        c.caption(tr!("Nessun appuntamento con queste parole, da un anno fa a fra un anno."));
    }
    let (calendars, now) = (visible_calendars(), Local::now().naive_local());
    let (coming, mut gone): (Vec<_>, Vec<_>) = l.into_iter().partition(|e| e.a >= now);
    gone.reverse();
    for (heading, l) in [(tr!("In arrivo"), coming), (tr!("Passati"), gone)] {
        if l.is_empty() {
            continue;
        }
        c.tab();
        c.heading(heading);
        for e in l {
            let mut hint = format!("{} {} · {}", capitalized(label(e.first)), e.first.year(), e.moment());
            let location = text_of(&e.v, "location");
            if !location.trim().is_empty() {
                hint += &format!(" · {location}")
            }
            c.entry(
                Entry::of(e.heading())
                    .hint(hint)
                    .tint(tint_of(a, &e, &calendars))
                    .tap(move |a| event::show(a, e.clone())),
            );
        }
    }
    c.show(a, "cerca eventi");
}
fn search(a: &Rc<App>) {
    let words = typed("parole").trim().to_string();
    if words.chars().count() < 2 {
        return;
    }
    K.with_borrow_mut(|k| {
        k.words = words.clone();
        k.found.clear()
    });
    sheet::set_typed("cerco", "1");
    sheet::clear("errore");
    results(a);
    let (api, asked) = (a.api.clone(), words.clone());
    a.run(
        async move {
            api.load(&format!(
                "api/events/search?q={}&tz={}",
                crate::api::escape(&words),
                crate::api::escape(&events::zone())
            ))
            .await
        },
        move |a, r| {
            if !is_open("cerca eventi") || K.with_borrow(|k| k.words != asked) {
                return;
            }
            sheet::clear("cerco");
            match r {
                Ok(x) => K.with_borrow_mut(|k| {
                    k.found = list(&x["events"]).into_iter().filter_map(|e| EventData::of(e, &Local)).collect()
                }),
                Err(e) => sheet::set_typed("errore", e.explain()),
            }
            results(a);
        },
    );
}
pub fn save_agenda(a: &Rc<App>, x: &Value, redraw: fn(&Rc<App>)) {
    sheet::submit(
        a,
        "PUT",
        format!("api/calendars/{}", crate::api::escape(text_of(x, "id"))),
        json!({"name": x["name"], "color": x["color"], "visible": x["visible"]}),
        redraw,
        |a, v| {
            sources(v);
            if is_open(NAME) {
                reload(a)
            }
        },
    )
}

/// For the walk through the screens: "0" opens that event, "vista 1" the week, "cerca riunione", "luogo Colosseo", "sposta 0 1 0".
#[cfg(debug_assertions)]
pub fn try_out(a: &Rc<App>, arg: &str) {
    let (c, x) = arg.split_once(' ').unwrap_or((arg, ""));
    let n: Vec<i64> = x.split(' ').filter_map(|n| n.parse().ok()).collect();
    match c {
        "vista" => {
            a.store.change(|i| i.calendar_view = n.first().map_or(0, |n| *n as usize));
            open(a)
        }
        "cerca" => {
            look_for(a);
            sheet::set_typed("parole", x);
            search(a)
        }
        "luogo" => {
            sheet::set_typed("luogo", x);
            crate::places::look(a, event::form)
        }
        "sposta" => {
            if let [i, days, minutes] = n[..]
                && let Some(e) = K.with_borrow(|k| k.events.get(i as usize).cloned())
            {
                event::move_by(a, e, days, minutes, false)
            }
        }
        i => open_event(a, i.parse().unwrap_or(0)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn capital_letter() {
        assert_eq!(super::capitalized("è marzo".into()), "È marzo")
    }
}
