//! The section about notifications: when they come, how they look and how they sound.
use crate::{
    app::App,
    notices, popups,
    settings::{card, choice, show, switch},
    sheet::{Card, clear, set_typed, typed},
    sounds, state, themes, tray,
};
use std::rc::Rc;

/// Changed from the icon next to the clock: the page, if open, follows.
pub fn notices_changed(a: &Rc<App>) {
    if crate::sheet::is_open("impostazioni/avvisi") {
        notices_tab(a)
    }
}
pub fn notices_tab(a: &Rc<App>) {
    let mut c = card(a, "avvisi");
    let lit = a.store.load().notices;
    c.tab();
    c.heading(tr!("Su questo dispositivo")).switch(
        tr!("Avvisami della posta nuova"),
        tr!("Il programma resta collegato al tuo server, anche chiuso accanto all’orologio."),
        lit,
        |a, yes| {
            a.store.change(|i| i.notices = yes);
            notices::wake();
            tray::update(a);
            notices_tab(a)
        },
    );
    if lit {
        switch(a, &mut c, tr!("Solo per i messaggi di persone"), String::new(), "notifyPeopleOnly", notices_tab);
        choice(
            a,
            &mut c,
            tr!("Cosa mostrano"),
            "notificationContent",
            vec![
                ("preview".into(), tr!("Mittente, oggetto e inizio del messaggio")),
                ("full".into(), tr!("Mittente e oggetto")),
                ("minimal".into(), tr!("Con privacy: solo “Nuovo messaggio” e la casella")),
            ],
            notices_tab,
        );
        mailbox_sounds(a, &mut c);
        how_they_look(a, &mut c);
    }
    show(c, a, "avvisi");
}
pub fn mailbox_sounds(a: &App, c: &mut Card) {
    if !sounds::kept(a) {
        return;
    }
    let l: Vec<(String, String)> =
        a.p.borrow().mailboxes.iter().map(|m: &state::Mailbox| (m.id.clone(), m.view().to_string())).collect();
    if l.is_empty() {
        return;
    }
    c.tab();
    c.heading(tr!("Suono di ogni casella"));
    for (id, label) in l {
        let now = sounds::of(a, &id);
        sounds::picker(c, label, &now, move |a, k| sounds::choose(a, &id, k, |a| notices_changed(a)))
    }
    c.caption(tr!("Vale su tutti i tuoi dispositivi: computer, telefono e sito."));
}
/// Something about the notifications of this computer: kept, and those on the screen follow.
pub fn notice(a: &Rc<App>, f: impl FnOnce(&mut crate::store::Settings)) {
    a.store.change(f);
    popups::changed(a);
    notices_tab(a)
}
pub fn how_they_look(a: &Rc<App>, c: &mut Card) {
    let i = a.store.load();
    c.tab();
    c.heading(tr!("Aspetto delle notifiche"))
        .caption(tr!("Solo su questo computer. Ne compare sempre una sola per mail."));
    let styles = [popups::SYSTEM, popups::FULL, popups::SIMPLE];
    c.cards(
        vec![tr!("Del sistema"), tr!("Completa"), tr!("Semplice")],
        styles.iter().position(|s| *s == i.notice_style).unwrap_or(0),
        move |a, n| {
            if let Some(s) = styles.get(n) {
                notice(a, |i| i.notice_style = s.to_string())
            }
        },
    );
    c.caption(match i.notice_style.as_str() {
        popups::FULL => tr!("Titolo, inizio della mail e i tasti Segna come letto, Rispondi ed Elimina."),
        popups::SIMPLE => tr!("Titolo, inizio della mail e un solo tasto, Vai alla mail."),
        _ => tr!("Le solite notifiche di Windows o di Linux: come e dove si vedono lo decide il sistema."),
    });
    let test = |c: &mut Card| {
        c.icon_button("tasto", "i_bell", tr!("Prova sullo schermo"), popups::try_out);
    };
    if i.notice_style == popups::SYSTEM {
        return test(c);
    }
    let (one, many) = popups::preview(a);
    c.tab();
    c.heading(tr!("Anteprima"))
        .caption(tr!("Una mail sola"))
        .notices(one)
        .caption(tr!("Più mail insieme, con una toccata"))
        .notices(many);
    test(c);
    c.tab();
    c.chosen(
        tr!("Raggruppa per"),
        vec![
            (popups::BY_MAILBOX.into(), tr!("Casella")),
            (popups::BY_SENDER.into(), tr!("Mittente")),
            (popups::BY_NOTHING.into(), tr!("Nessun gruppo")),
        ],
        &i.notice_groups,
        |a, k| notice(a, |i| i.notice_groups = k.into()),
    );
    if i.notice_groups != popups::BY_NOTHING {
        c.chosen(
            tr!("Righe per gruppo"),
            (1..=10).map(|n| (n.to_string(), n.to_string())).collect(),
            &i.notice_rows.to_string(),
            |a, k| notice(a, |i| i.notice_rows = k.parse().unwrap_or(4)),
        );
        c.caption(tr!("Le altre si aprono con un tocco."));
    }
    c.tab();
    c.heading(tr!("Dove"));
    let names = vec![
        tr!("In alto a sinistra"),
        tr!("In alto al centro"),
        tr!("In alto a destra"),
        tr!("In basso a sinistra"),
        tr!("In basso al centro"),
        tr!("In basso a destra"),
    ];
    c.caption(names[i.notice_place.min(5) as usize].clone());
    let tint = a.p.borrow().mailboxes.first().map_or(themes::rgb(themes::TINTS[0].1), |c| themes::from_text(&c.color));
    c.place(names, i.notice_place as usize, tint, |a, n| notice(a, |i| i.notice_place = n as u32));
    c.tab();
    c.heading(tr!("Quanto restano"));
    c.switch(tr!("Finché non le chiudi"), "", i.notice_stays, |a, yes| notice(a, |i| i.notice_stays = yes));
    if !i.notice_stays {
        let keep = |a: &Rc<App>| match seconds(&typed("secondi")) {
            Some(n) => {
                clear("errore secondi");
                clear("secondi");
                a.say(&tr!("Salvato: {0} secondi", n));
                notice(a, |i| i.notice_seconds = n)
            }
            None => {
                set_typed("errore secondi", tr!("Scrivi un numero di secondi da 2 a 3600."));
                notices_tab(a)
            }
        };
        c.field_submit("secondi", tr!("Secondi"), "8", &i.notice_seconds.to_string(), keep)
            .error(typed("errore secondi"))
            .icon_button("tasto2", "", tr!("Salva"), keep);
        c.caption(tr!("Con il mouse sopra il tempo si ferma."));
    }
    if cfg!(windows) {
        c.tab();
        c.switch(
            tr!("Aspetta quando c’è qualcosa a schermo intero"),
            tr!("Durante giochi, film e presentazioni non compaiono: le vedi tutte appena finisci."),
            i.notice_waits,
            |a, yes| notice(a, |i| i.notice_waits = yes),
        );
    }
}
pub fn seconds(t: &str) -> Option<u32> {
    t.trim().parse().ok().filter(|n| (2..=3600).contains(n))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn free_seconds() {
        assert_eq!((seconds(" 25 "), seconds("1"), seconds("4000"), seconds("otto")), (Some(25), None, None, None))
    }
}
