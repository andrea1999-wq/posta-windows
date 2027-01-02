//! The way to the server, straight or through a proxy: a page of its own from "This computer", and under the address the first time.
use crate::{
    app::{App, then},
    sheet::{self, Card, clear, has, set_typed, typed},
    way::{KINDS, PORTS, Way},
};
use std::rc::Rc;

const FIELDS: [&str; 4] = ["via tipo", "via indirizzo", "via nome", "via password"];
const SAID: &str = "via esito";

/// What the page shows now: what was typed, otherwise what is kept.
fn on_page(a: &App) -> (usize, String, String, String) {
    let w = a.store.way();
    let of = |k: &str, kept: String| if has(k) { typed(k) } else { kept };
    (
        of(FIELDS[0], w.kind.to_string()).parse().unwrap_or(0),
        of(FIELDS[1], w.place()),
        of(FIELDS[2], w.user.clone()),
        // The one kept isn't shown: left empty it stays, as long as the name is the same.
        typed(FIELDS[3]),
    )
}
fn read(a: &App) -> Result<Way, String> {
    let now = a.store.way();
    let (kind, place, user, word) = on_page(a);
    let word = if word.is_empty() && user.trim() == now.user { now.word.clone() } else { word };
    Way::typed(kind, &place, &user, &word, now.or_straight)
}
/// Kept, and used from the next request; the connection of the notices is still on the old way.
fn keep(a: &Rc<App>, w: Way) {
    a.store.put_way(w);
    FIELDS.iter().for_each(|k| clear(k));
    crate::notices::wake()
}
/// In "This computer": the question, what is in use now, and the button to the page with the fields.
pub fn card(a: &Rc<App>, c: &mut Card) {
    let now = a.store.way();
    c.tab();
    c.heading(tr!("Non vuoi esporre il server su internet?"));
    c.caption(if now.is_on() {
        tr!("In uso: {0}", format!("{} · {}", if now.kind == 1 { "HTTP" } else { "SOCKS5" }, now.place()))
    } else {
        tr!("Posta può raggiungerlo con un proxy della tua rete.")
    });
    c.icon_button("tasto2", "", tr!("Impostazioni proxy / VPN"), open);
}
const PAGE: &str = "strada";
pub fn open(a: &Rc<App>) {
    sheet::open(a, PAGE);
    redraw(a)
}
fn redraw(a: &Rc<App>) {
    let now = a.store.way();
    let (kind, place, user, _) = on_page(a);
    let mut page = Card::new(tr!("Impostazioni proxy / VPN")).back(crate::settings::computer);
    let c = &mut page;
    c.tab();
    c.chosen(
        tr!("Tipo di collegamento"),
        vec![("0".into(), tr!("Diretto")), ("1".into(), "Proxy HTTP".into()), ("2".into(), "Proxy SOCKS5".into())],
        &kind.to_string(),
        |a, k| {
            clear(SAID);
            set_typed(FIELDS[0], k);
            if k == "0" && a.store.way().is_on() {
                keep(a, Way::default());
                a.say(&tr!("Salvato"))
            }
            redraw(a)
        },
    );
    c.caption(tr!(
        "Con un proxy della tua rete il server può restare chiuso a internet. Ci passa solo il collegamento di Posta con il server, sempre cifrato; gli aggiornamenti dell'app no."
    ));
    if kind == 0 {
        return page.show(a, PAGE);
    }
    c.field(FIELDS[1], tr!("Indirizzo del proxy"), format!("proxy.example.com:{}", PORTS[kind]), &place);
    c.field(FIELDS[2], tr!("Nome utente del proxy"), tr!("Solo se il proxy lo chiede"), &user);
    c.secret(
        FIELDS[3],
        tr!("Password del proxy"),
        if now.word.is_empty() { String::new() } else { tr!("Già salvata: scrivila solo per cambiarla") },
    );
    c.switch(
        tr!("Se il proxy non va, prova senza"),
        tr!("Spento, se il proxy non va Posta si ferma e lo dice. Le mail già scaricate restano leggibili."),
        now.or_straight,
        |a, yes| {
            a.store.change(|i| i.via_or_straight = yes);
            redraw(a)
        },
    );
    if has(SAID) {
        c.caption(typed(SAID));
    }
    c.icon_button("tasto2", "", tr!("Prova"), test);
    c.icon_button("tasto", "", tr!("Salva"), |a| {
        match read(a) {
            Ok(w) => {
                clear(SAID);
                keep(a, w);
                a.say(&tr!("Salvato"))
            }
            Err(e) => set_typed(SAID, e),
        }
        redraw(a)
    });
    page.show(a, PAGE)
}
/// Without keeping anything.
pub fn test(a: &Rc<App>) {
    let (w, u) = match (read(a), a.store.load().url()) {
        (Ok(w), Some(u)) => (w, u),
        (Err(e), _) => {
            set_typed(SAID, e);
            return redraw(a);
        }
        _ => return,
    };
    set_typed(SAID, tr!("Provo…"));
    redraw(a);
    a.rt.spawn(async move {
        let e = w.mistake(&u).await;
        then(move |a| {
            // Changed or left in the meantime: the answer is no longer about what is seen.
            if sheet::is_open(PAGE) && has(SAID) && read(a).is_ok_and(|now| now == w) {
                set_typed(SAID, e.unwrap_or_else(|| tr!("Funziona: il proxy arriva al server di Posta.")));
                redraw(a)
            }
        })
    });
}

/// On the first page, before there is a server: what is kept goes into its fields…
pub fn show_first(a: &App) {
    let w = a.store.way();
    a.f.set_way_open(w.is_on());
    a.f.set_way_kind(w.kind as i32);
    a.f.set_way_place(w.place().into());
    a.f.set_way_user(w.user.into());
    a.f.set_way_word(w.word.into());
}
/// …and what is typed there is the way to try, and to keep once the server answers.
pub fn read_first(a: &App) -> Result<Way, String> {
    Way::typed(
        (a.f.get_way_kind().max(0) as usize).min(KINDS.len() - 1),
        &a.f.get_way_place(),
        &a.f.get_way_user(),
        &a.f.get_way_word(),
        a.store.way().or_straight,
    )
}
