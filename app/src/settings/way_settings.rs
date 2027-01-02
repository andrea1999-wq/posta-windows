//! The way to the server, straight, through a proxy or through a private network: a page of its own from "This computer", and under the address the first time.
use crate::{
    app::{App, then},
    sheet::{self, Card, clear, has, set_typed, typed},
    tunnel::{self, OPENVPN, WIREGUARD, ZEROTIER},
    way::{KINDS, NAMES, PORTS, Way},
};
use std::{cell::RefCell, rc::Rc};

const FIELDS: [&str; 5] = ["via tipo", "via indirizzo", "via nome", "via password", "via file"];
const SAID: &str = "via esito";

/// What the page shows now: what was typed, otherwise what is kept, if it's of the same kind: a file isn't an address.
fn on_page(a: &App) -> (usize, String, String, String) {
    let w = a.store.way();
    let of = |k: &str, kept: String| if has(k) { typed(k) } else { kept };
    let kind = of(FIELDS[0], w.kind.to_string()).parse().unwrap_or(0);
    let w = if kind == w.kind || kind < PORTS.len() && !w.is_private() { w } else { Way::default() };
    (
        kind,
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
    if kind >= PORTS.len() {
        let file = if has(FIELDS[4]) || kind != now.kind { typed(FIELDS[4]) } else { now.file };
        return Way::private(kind, &place, &file, &user, &word, now.or_straight);
    }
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
        tr!("In uso: {0}", format!("{} · {}", NAMES[now.kind], now.place()))
    } else {
        tr!("Posta può raggiungerlo con un proxy, WireGuard, OpenVPN o ZeroTier.")
    });
    if let Some((how, _)) = tunnel::now(&now) {
        c.caption(how);
    }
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
        (0..KINDS.len())
            .map(|i| (i.to_string(), if i == 0 { tr!("Diretto") } else { NAMES[i].to_string() }))
            .collect(),
        &kind.to_string(),
        |a, k| {
            FIELDS.iter().for_each(|k| clear(k));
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
        "Con un proxy o una rete privata il server può restare chiuso a internet. Ci passa solo il collegamento di Posta con il server, sempre cifrato; gli aggiornamenti dell'app no."
    ));
    if kind == 0 {
        return page.show(a, PAGE);
    }
    let kept_word = if now.word.is_empty() || now.kind != kind {
        String::new()
    } else {
        tr!("Già salvata: scrivila solo per cambiarla")
    };
    if kind < PORTS.len() {
        c.field(FIELDS[1], tr!("Indirizzo del proxy"), format!("proxy.example.com:{}", PORTS[kind]), &place);
        c.field(FIELDS[2], tr!("Nome utente del proxy"), tr!("Solo se il proxy lo chiede"), &user);
        c.secret(FIELDS[3], tr!("Password del proxy"), kept_word);
    } else {
        c.caption(tr!("La rete privata sta dentro Posta: non c'è altro da installare, e il resto del computer non ci passa."));
        private_fields(a, c, kind, &place, &user, kept_word);
    }
    c.switch(
        tr!("Se non va, prova senza"),
        tr!("Spento, se il proxy o la rete privata non va Posta si ferma e lo dice. Le mail già scaricate restano leggibili."),
        now.or_straight,
        |a, yes| {
            a.store.change(|i| i.via_or_straight = yes);
            redraw(a)
        },
    );
    if has(SAID) {
        c.caption(typed(SAID));
    }
    c.icon_button("tasto2", "", tr!("Prova"), |a| {
        // From the start, also after a refusal: something may have been put right on the other side.
        if let Ok(w) = read(a) {
            tunnel::let_go(&w, true)
        }
        test(a)
    });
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
fn private_fields(a: &Rc<App>, c: &mut Card, kind: usize, place: &str, user: &str, kept_word: String) {
    if kind == ZEROTIER {
        c.field(FIELDS[1], tr!("Codice della rete ZeroTier"), "8056c2e21c000001".into(), place);
        let code = read(a).ok().and_then(|w| tunnel::now(&w)).map(|x| x.1).filter(|x| !x.is_empty());
        let Some(code) = code else {
            c.caption(tr!("La prima volta Posta ti dà il codice di questo computer, da autorizzare nel pannello di ZeroTier."));
            return;
        };
        c.caption(tr!("Codice di questo computer, da autorizzare nel pannello di ZeroTier: {0}", code));
        c.icon_button("tasto2", "", tr!("Copia il codice"), move |a| {
            a.f.invoke_copy(code.as_str().into());
            a.say(&tr!("Copiato"))
        });
        return;
    }
    if !place.is_empty() {
        c.caption(tr!("File scelto: {0}", place));
    }
    let choose = if kind == WIREGUARD { tr!("Scegli il file .conf") } else { tr!("Scegli il file .ovpn") };
    c.icon_button("tasto2", "", choose, move |a| {
        choose_file(a, kind, |a, r| {
            match r {
                Ok((name, text)) => {
                    clear(SAID);
                    set_typed(FIELDS[1], name);
                    set_typed(FIELDS[4], text)
                }
                Err(e) => set_typed(SAID, e),
            }
            if sheet::is_open(PAGE) {
                redraw(a)
            }
        })
    });
    if kind == OPENVPN {
        c.field(FIELDS[2], tr!("Nome utente di OpenVPN"), tr!("Solo se il server lo chiede"), user);
        c.secret(FIELDS[3], tr!("Password di OpenVPN"), kept_word);
    }
}
/// The name and the text of the file with the private network; nothing happens if none is chosen.
fn choose_file(a: &Rc<App>, kind: usize, f: impl FnOnce(&Rc<App>, Result<(String, String), String>) + Send + 'static) {
    let ending: &[&str] = if kind == WIREGUARD { &["conf"] } else { &["ovpn", "conf"] };
    a.run(
        async move {
            Ok(rfd::AsyncFileDialog::new()
                .add_filter(NAMES[kind], ending)
                .add_filter(tr!("Tutti i file"), &["*"])
                .pick_file()
                .await
                .map(|f| f.path().to_path_buf()))
        },
        move |a, r| {
            let Ok(Some(p)) = r else { return };
            let name = p.file_name().unwrap_or_default().to_string_lossy().into_owned();
            // A profile is a few KB: a film chosen by mistake isn't read.
            let text = std::fs::metadata(&p)
                .ok()
                .filter(|m| m.len() < 1 << 20)
                .and_then(|_| std::fs::read_to_string(&p).ok())
                .ok_or_else(|| tr!("Il file non va bene per {0}. Scaricalo di nuovo dal tuo server.", NAMES[kind]));
            f(a, text.map(|t| (name, t)))
        },
    )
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
                let fine = || tr!("Funziona: da qui si arriva al server di Posta.");
                set_typed(SAID, e.unwrap_or_else(fine));
                redraw(a)
            }
        })
    });
}

thread_local! {
    /// The file chosen on the first page, where its name only is seen.
    static FIRST_FILE: RefCell<String> = const { RefCell::new(String::new()) };
}
pub fn choose_first(a: &Rc<App>) {
    let kind = a.f.get_way_kind().max(0) as usize;
    choose_file(a, kind, |a, r| match r {
        Ok((name, text)) => {
            a.f.set_error("".into());
            a.f.set_way_place(name.into());
            FIRST_FILE.set(text)
        }
        Err(e) => a.f.set_error(e.into()),
    })
}
/// On the first page, before there is a server: what is kept goes into its fields…
pub fn show_first(a: &App) {
    let w = a.store.way();
    a.f.set_way_open(w.is_on());
    a.f.set_way_kind(w.kind as i32);
    a.f.set_way_place(w.place().into());
    a.f.set_way_user(w.user.into());
    a.f.set_way_word(w.word.into());
    FIRST_FILE.set(w.file);
}
/// …and what is typed there is the way to try, and to keep once the server answers.
pub fn read_first(a: &App) -> Result<Way, String> {
    let kind = (a.f.get_way_kind().max(0) as usize).min(KINDS.len() - 1);
    let (place, user, word) = (a.f.get_way_place(), a.f.get_way_user(), a.f.get_way_word());
    let or_straight = a.store.way().or_straight;
    if kind < PORTS.len() {
        Way::typed(kind, &place, &user, &word, or_straight)
    } else {
        FIRST_FILE.with_borrow(|file| Way::private(kind, &place, file, &user, &word, or_straight))
    }
}
