//! What one sees of the copy: the notice above the list, and how much room it may take, in the settings under Reading.
use crate::{app::App, collect, dates, file, mail_settings, sheet::Card};
use std::rc::Rc;

/// In megabytes.
const ROOM: [u32; 5] = [250, 500, 1024, 2048, 5120];

/// After a round, or when the server goes and comes back.
pub fn drawn(a: &Rc<App>) {
    let i = a.store.load();
    let t = if a.kept.is_away() {
        tr!("Server non raggiungibile: vedi la copia di questo computer, aggiornata {0}.", dates::full(i.offline_at))
    } else {
        String::new()
    };
    a.f.set_away(t.into());
    if crate::sheet::is_open("impostazioni/lettura") {
        mail_settings::reading(a)
    }
}
/// The server answered, or it didn't.
pub fn heard(a: &Rc<App>, away: bool) {
    if a.kept.is_away() != away {
        a.kept.away(away);
        drawn(a)
    }
}

pub fn push(a: &Rc<App>, c: &mut Card) {
    let i = a.store.load();
    let mut l = ROOM.to_vec();
    if !l.contains(&i.offline_room) {
        l.push(i.offline_room);
        l.sort()
    }
    let name = |n: u32| file::size_text(i64::from(n) << 20);
    c.tab();
    c.heading(tr!("Leggi la posta anche senza server"));
    c.chosen(
        tr!("Spazio massimo"),
        l.into_iter().map(|n| (n.to_string(), name(n))).collect(),
        &i.offline_room.to_string(),
        |a, k| {
            if let Ok(n) = k.parse() {
                a.store.change(|i| i.offline_room = n)
            }
            a.kept.trim();
            collect::collect_now(a);
            mail_settings::reading(a)
        },
    );
    c.caption(tr!("Tiene su questo computer, cifrati, gli ultimi 90 giorni di posta in arrivo e inviati, e ciò che apri nelle altre cartelle con i suoi allegati. Si aggiorna ogni ora. Si cancella quando esci."));
    let used = tr!("Occupa {0} su {1}.", file::size_text(a.kept.stash.used() as i64), name(i.offline_room));
    let state = if collect::is_running() && !a.kept.is_away() {
        tr!("Scarico i messaggi…")
    } else if i.offline_at > 0 {
        tr!("Aggiornata: {0}.", dates::full(i.offline_at))
    } else {
        String::new()
    };
    c.caption(format!(
        "{used} {state} {}",
        tr!("Quando lo spazio finisce se ne vanno le mail più vecchie e gli allegati aperti da più tempo.")
    ));
}
