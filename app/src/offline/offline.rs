//! What one sees of the copy: the notice above the list, and the choices in the settings, under Reading.
use crate::{app::App, collect, dates, file, settings, sheet::Card};
use std::rc::Rc;

const DAYS: [u32; 7] = [7, 14, 30, 60, 90, 180, 365];
const ROOM: [u32; 6] = [100, 250, 500, 1000, 2000, 5000];
const MINUTES: [u32; 4] = [5, 10, 30, 60];
const SECONDS: [u32; 4] = [3, 5, 10, 20];

/// After a round, or when the server goes and comes back.
pub fn drawn(a: &Rc<App>) {
    let i = a.store.load();
    let t = if a.kept.is_away() { tr!("Server non raggiungibile: vedi la copia di questo computer, aggiornata {0}.", dates::whole_one(i.offline_at)) } else { String::new() };
    a.f.set_away(t.into());
    if crate::sheet::here("impostazioni/lettura") { settings::reading(a) }
}
/// The server answered, or it didn't.
pub fn heard(a: &Rc<App>, away: bool) { if a.kept.is_away() != away { a.kept.away(away); drawn(a) } }

pub fn push(a: &Rc<App>, c: &mut Card) {
    let i = a.store.load();
    c.tab();
    c.yes(tr!("Leggi la posta anche senza server"), tr!("Tiene su questo computer, cifrati, posta in arrivo, inviati e ciò che apri nelle altre cartelle, con gli allegati già aperti. Si cancella quando esci o la spegni."), i.offline, |a, yes| {
        a.store.change(|i| i.offline = yes);
        if yes { collect::now(a) } else { a.kept.empty_out() }
        drawn(a); settings::reading(a)
    });
    if !i.offline { return }
    let mut one = |t: String, l: &[u32], now: u32, name: fn(u32) -> String, f: fn(&mut crate::store::Settings, u32), again: bool| {
        let mut l = l.to_vec(); if !l.contains(&now) { l.push(now); l.sort() }
        c.chosen(t, l.into_iter().map(|n| (n.to_string(), name(n))).collect(), &now.to_string(), move |a, k| {
            if let Ok(n) = k.parse() { a.store.change(|i| f(i, n)) }
            if again { a.kept.trim(); collect::now(a) }
            settings::reading(a)
        });
    };
    one(tr!("Giorni da tenere"), &DAYS, i.offline_days, |n| n.to_string(), |i, n| i.offline_days = n, true);
    one(tr!("Spazio massimo"), &ROOM, i.offline_mb, |n| file::weight(i64::from(n) << 20), |i, n| i.offline_mb = n, true);
    one(tr!("Aggiorna la copia ogni"), &MINUTES, i.offline_minutes, |n| tr!("{0} minuti", n), |i, n| i.offline_minutes = n, false);
    one(tr!("Se il server è lento, usa la copia dopo"), &SECONDS, i.offline_wait, |n| tr!("{0} secondi", n), |i, n| i.offline_wait = n, false);
    let used = tr!("Occupa {0} su {1}.", file::weight(a.kept.stash.used() as i64), file::weight(i64::from(i.offline_mb) << 20));
    let state = if collect::working() && !a.kept.is_away() { tr!("Scarico i messaggi…") } else if i.offline_at > 0 { tr!("Aggiornata: {0}.", dates::whole_one(i.offline_at)) } else { String::new() };
    c.caption(format!("{used} {state} {}", tr!("Quando lo spazio finisce se ne vanno le mail più vecchie e gli allegati aperti da più tempo.")));
}
