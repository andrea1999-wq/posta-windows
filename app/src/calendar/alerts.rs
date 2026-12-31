//! The section "Calendario" of the settings, as CalendarSettings.tsx on the site: the notices of the appointments, apart from those of
//! the mail, and where the invitations go.
use crate::{
    app::App,
    calendar::{K, sources, visible_calendars},
    event, notices, reminders,
    settings::{card, show},
    sheet::{self, list, text_of},
};
use serde_json::Value;
use std::rc::Rc;

const LATE: [i64; 5] = [0, 15, 60, 240, 1440];
const REFRESH: [i64; 6] = [5, 10, 15, 30, 60, 120];
fn minutes(n: i64) -> String {
    match n {
        60 => tr!("Un'ora"),
        1440 => tr!("Un giorno"),
        n if n < 60 => tr!("{0} minuti", n),
        n => tr!("{0} ore", n / 60),
    }
}
/// Those offered, plus the one in use if it came from elsewhere.
fn offered(l: &[i64], now: i64) -> Vec<i64> {
    let mut l = l.to_vec();
    l.push(now);
    l.sort();
    l.dedup();
    l
}

pub fn open(a: &Rc<App>) {
    draw(a);
    if K.with_borrow(|k| k.sources.is_some()) {
        return;
    }
    let api = a.api.clone();
    a.run(async move { api.load("api/calendars").await }, |a, r| {
        if let Ok(v) = r {
            sources(v);
            if sheet::is_open("impostazioni/calendario") {
                draw(a)
            }
        }
    });
}
fn change(a: &Rc<App>, k: &str, x: Value) {
    let mut v = event::alerts(a);
    v[k] = x;
    a.set_preference("calendarAlerts", v, draw)
}
fn draw(a: &Rc<App>) {
    let (mut c, alert_settings, here) = (card(a, "calendario"), event::alerts(a), a.store.load().calendar_notices);
    c.mistakes();
    c.tab();
    c.heading(tr!("Su questo dispositivo"));
    c.switch(
        tr!("Avvisami degli appuntamenti"),
        tr!("Arrivano anche con Posta chiusa accanto all’orologio. Non dipendono dalle notifiche della posta."),
        here,
        |a, yes| {
            a.store.change(|i| i.calendar_notices = yes);
            notices::wake();
            draw(a)
        },
    );
    c.tab();
    c.heading(tr!("Su tutti i dispositivi"));
    c.switch(
        tr!("Avvisi degli appuntamenti"),
        tr!("Spenti qui, non arrivano da nessuna parte."),
        alert_settings["enabled"] == true,
        |a, yes| change(a, "enabled", yes.into()),
    );
    if alert_settings["enabled"] == true {
        c.chosen(
            tr!("Cosa mostrano"),
            vec![
                ("full".into(), tr!("Titolo, ora e luogo")),
                ("minimal".into(), tr!("Con privacy: solo “Appuntamento” e fra quanto")),
            ],
            text_of(&alert_settings, "content"),
            |a, k| change(a, "content", k.into()),
        );
        c.tab();
        reminders::push(
            &mut c,
            tr!("Promemoria dei nuovi eventi"),
            false,
            &reminders::usual(&alert_settings, false).unwrap_or_default(),
            |a, l| change(a, "timed", l.into()),
        );
        c.tab();
        reminders::push(
            &mut c,
            tr!("Se durano tutto il giorno"),
            true,
            &reminders::usual(&alert_settings, true).unwrap_or_default(),
            |a, l| change(a, "allDay", l.into()),
        );
        c.tab();
        c.switch(
            tr!("Usali anche per gli eventi senza promemoria"),
            tr!(
                "Per quelli creati altrove, per esempio in Google Calendar o in un calendario che si può solo leggere."
            ),
            alert_settings["forAll"] == true,
            |a, yes| change(a, "forAll", yes.into()),
        );
        let (l, muted) = (visible_calendars(), list(&alert_settings["muted"]));
        if !l.is_empty() {
            c.tab();
            c.heading(tr!("Quali calendari avvisano"));
        }
        for x in &l {
            let (id, muted) = (x["id"].clone(), muted.clone());
            c.switch(text_of(x, "name"), "", !muted.contains(&id), move |a, yes| {
                let mut l = muted.clone();
                l.retain(|y| *y != id);
                if !yes {
                    l.push(id.clone())
                }
                change(a, "muted", l.into())
            });
        }
        if !l.is_empty() {
            c.caption(tr!("Un calendario nascosto non avvisa comunque."));
        }
        c.tab();
        for (k, heading, l) in [
            ("lateMinutes", tr!("Se il server era spento, avvisa in ritardo fino a"), &LATE[..]),
            ("refreshMinutes", tr!("Rileggi i calendari ogni"), &REFRESH[..]),
        ] {
            let now = alert_settings[k].as_i64().unwrap_or(l[1]);
            c.chosen(
                heading,
                offered(l, now)
                    .into_iter()
                    .map(|n| (n.to_string(), if n == 0 { tr!("Mai in ritardo") } else { minutes(n) }))
                    .collect(),
                &now.to_string(),
                move |a, x| {
                    if let Ok(n) = x.parse::<i64>() {
                        change(a, k, n.into())
                    }
                },
            );
        }
    }
    c.tab();
    let mut l = vec![(String::new(), tr!("Chiedi ogni volta"))];
    l.extend(
        visible_calendars()
            .iter()
            .filter(|x| x["writable"] == true)
            .map(|x| (text_of(x, "id").into(), text_of(x, "name").into())),
    );
    l.push(("app".into(), tr!("Un'altra app")));
    let now = a.p.borrow().preference("inviteTarget").as_str().unwrap_or("").to_string();
    let now = if l.iter().any(|x| x.0 == now) { now } else { String::new() };
    c.chosen(tr!("Gli appuntamenti ricevuti per posta vanno in"), l, &now, |a, k| {
        a.set_preference("inviteTarget", k.into(), draw)
    });
    show(c, a, "calendario");
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn times() {
        assert_eq!(
            (offered(&LATE, 15).len(), offered(&LATE, 20), minutes(240), minutes(30)),
            (5, vec![0, 15, 20, 60, 240, 1440], "4 ore".into(), "30 minuti".into())
        )
    }
}
