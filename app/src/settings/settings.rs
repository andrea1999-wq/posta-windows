//! The settings. Those of Posta live on the server and apply everywhere; those under "Questo computer" stay here.
use crate::{
    app::App,
    assistants, lock, mail_links,
    mail_settings::{filters, reading, writing},
    notice_settings::notices_tab,
    sections, security as sic, server_sign_ins,
    sheet::{self, Card, clear, has, set_typed, typed},
    startup, store,
    store::WIDTHS,
    themes, tray, update, users as people,
};
use serde_json::Value;
use slint::Color;
use std::rc::Rc;

pub fn open(a: &Rc<App>, which: &str) {
    let k = sections::find(which).id;
    let before = sheet::label(a);
    sheet::slide(
        a,
        &format!("impostazioni/{k}"),
        before.strip_prefix("impostazioni/").map_or(0, |b| sections::way(b, k)),
    );
    let ask = |l: &[(&str, &'static str)], redraw: fn(&Rc<App>)| {
        for (route, k) in l {
            sheet::ask(a, route, k, redraw)
        }
    };
    match k {
        "aspetto" => look(a),
        "elenco" => list_look(a),
        "avvisi" => notices_tab(a),
        "calendario" => crate::alerts::open(a),
        "firme" => crate::signatures::open(a),
        "risposte" => crate::replies::open(a),
        "trasferimenti" => crate::transfer::open(a),
        "computer" => {
            computer(a);
            mail_links::ask(a)
        }
        "lettura" => {
            reading(a);
            ask(&[("api/pixel-allowed", "permessi"), ("api/image-domains", "domini")], reading)
        }
        "scrittura" => {
            writing(a);
            ask(&[("api/drives", "dischi")], writing)
        }
        "filtri" => {
            filters(a);
            ask(&[("api/spam", "spam"), ("api/topics", "argomenti"), ("api/star-rules", "regole")], filters)
        }
        "sicurezza" => {
            security(a);
            sic::ask(a)
        }
        "assistenti" => {
            assistants(a);
            assistants::ask_assistants(a)
        }
        "utenti" => {
            users(a);
            people::ask(a)
        }
        _ => {
            sign_ins(a);
            if is_manager(a) {
                server_sign_ins::ask_sign_ins(a)
            }
        }
    }
}
pub fn pref(a: &App, k: &str) -> Value {
    a.p.borrow().preference(k).clone()
}
pub fn is_manager(a: &App) -> bool {
    a.p.borrow().io["manager"] == true
}
pub fn card(a: &App, k: &'static str) -> Card {
    // An older server doesn't say the role, and has no users to manage.
    let (manager, with_users) = (is_manager(a), a.p.borrow().io["role"].is_string());
    let has = sections::Has {
        manager,
        users: with_users,
        alerts: pref(a, "calendarAlerts").is_object(),
        signatures: crate::choose::supported(a),
        transfers: crate::state::has(a.p.borrow().io["version"].as_str().unwrap_or(""), (1, 26), (0, 40)),
        answers: crate::waiting::supported(a),
    };
    let l: Vec<&sections::Section> = sections::ALL.iter().filter(|x| sections::shown(x.id, &has)).collect();
    let mut c = Card::new(tr!("Impostazioni"));
    let ids: Vec<&'static str> = l.iter().map(|x| x.id).collect();
    let tabs = l.iter().map(|x| {
        let mut t = sections::tab(x);
        if x.id == "accessi" && !manager {
            t.hint = tr!("La versione che hai e come aggiornarla").into()
        }
        t
    });
    c.sections(tabs.collect(), ids.iter().position(|x| *x == k).unwrap_or(0), move |a, i| {
        if let Some(q) = ids.get(i)
            && *q != k
        {
            open(a, q)
        }
    });
    c
}
pub fn show(c: Card, a: &Rc<App>, k: &str) {
    c.show(a, &format!("impostazioni/{k}"))
}
/// A setting of Posta, on or off; an older server may not have it.
pub fn switch(a: &App, c: &mut Card, t: String, hint: String, k: &'static str, redraw: fn(&Rc<App>)) {
    let x = pref(a, k);
    if !x.is_null() {
        c.switch(t, hint, x == true, move |a, yes| a.set_preference(k, yes.into(), redraw));
    }
}
pub fn choice(a: &App, c: &mut Card, t: String, k: &'static str, entries: Vec<(Value, String)>, redraw: fn(&Rc<App>)) {
    let key = |v: &Value| v.as_str().map_or_else(|| v.to_string(), Into::into);
    let l = entries.iter().map(|(v, n)| (key(v), n.clone())).collect();
    c.chosen(t, l, &key(&pref(a, k)), move |a, chosen| {
        if let Some((v, _)) = entries.iter().find(|x| key(&x.0) == chosen) {
            a.set_preference(k, v.clone(), redraw)
        }
    });
}

fn percent() -> Vec<(String, String)> {
    (80..=130).step_by(5).map(|x| (x.to_string(), format!("{x}%"))).collect()
}
/// Something of this computer only: kept, and shown at once.
fn change_on_this_computer(a: &Rc<App>, f: impl FnOnce(&mut crate::store::Settings)) {
    a.store.change(f);
    a.arrange();
    a.colors();
    if sheet::is_open("impostazioni/elenco") { list_look(a) } else { look(a) }
}
fn look(a: &Rc<App>) {
    let mut c = card(a, "aspetto");
    c.tab();
    choice(
        a,
        &mut c,
        tr!("Tema"),
        "theme",
        std::iter::once("system")
            .chain(themes::THEMES.iter().map(|t| t.id))
            .map(|id| (id.into(), themes::label(id)))
            .collect(),
        look,
    );
    c.heading(tr!("Colore"));
    let (now, i) = (pref(a, "accent"), a.store.load());
    c.tints(
        themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect::<Vec<Color>>(),
        themes::TINTS.iter().position(|t| now == t.0 && !i.pc_tint),
        |a, n| a.choose_tint(n, look),
    );
    if cfg!(windows) {
        c.switch(
            tr!("Usa il colore di Windows"),
            tr!("Al posto di quello scelto qui sopra, e lo segue quando lo cambi. Solo su questo computer."),
            i.pc_tint,
            |a, yes| {
                a.store.change(|i| i.pc_tint = yes);
                a.colors();
                look(a)
            },
        );
    }
    choice(
        a,
        &mut c,
        tr!("Lingua"),
        "language",
        vec![
            (Value::Null, tr!("Come il dispositivo")),
            ("it".into(), "Italiano".into()),
            ("en".into(), "English".into()),
            ("de".into(), "Deutsch".into()),
        ],
        look,
    );
    c.tab();
    c.heading(tr!("Dimensioni"));
    c.chosen(tr!("Dimensione dell’interfaccia"), percent(), &i.interface.to_string(), |a, k| {
        change_on_this_computer(a, |i| i.interface = k.parse().unwrap_or(100))
    });
    c.caption(tr!("Rimpicciolisce o ingrandisce tutto insieme: icone, spazi e testo. Solo su questo dispositivo."));
    c.chosen(tr!("Dimensione del testo delle mail"), percent(), &i.zoom.to_string(), |a, k| {
        change_on_this_computer(a, |i| i.zoom = k.parse().unwrap_or(100))
    });
    c.tab();
    c.heading(tr!("Larghezza dei riquadri"));
    c.caption(if (i.menu_width, i.list_width) == WIDTHS {
        tr!("Menu ed elenco sono già alla larghezza di serie. Per cambiarla trascina il loro bordo.")
    } else {
        tr!("Trascina il bordo fra menu, elenco e messaggio. Vale solo su questo dispositivo.")
    });
    c.icon_button("tasto2", "", tr!("Rimetti le larghezze di serie"), usual_widths);
    show(c, a, "aspetto");
}
/// The settings cover the panes: it is said, or it would look as if nothing happened.
pub fn usual_widths(a: &Rc<App>) {
    let already = {
        let i = a.store.load();
        (i.menu_width, i.list_width) == WIDTHS
    };
    change_on_this_computer(a, |i| (i.menu_width, i.list_width) = WIDTHS);
    a.say(&if already {
        tr!("Menu ed elenco sono già alla larghezza di serie. Per cambiarla trascina il loro bordo.")
    } else {
        tr!("Fatto: menu ed elenco sono tornati alla larghezza di serie.")
    });
}
fn list_look(a: &Rc<App>) {
    let (mut c, i) = (card(a, "elenco"), a.store.load());
    c.tab();
    c.chosen(
        tr!("Righe di anteprima nell'elenco"),
        (0..=5).map(|n| (n.to_string(), if n == 0 { tr!("Nessuna") } else { n.to_string() })).collect(),
        &i.preview_lines.to_string(),
        |a, k| change_on_this_computer(a, |i| i.preview_lines = k.parse().unwrap_or(1)),
    );
    switch(
        a,
        &mut c,
        tr!("Foto dei mittenti"),
        tr!(
            "Il server le cerca su Gravatar, Libravatar, DuckDuckGo o sul sito del mittente: quei servizi vedono di chi si chiede la foto, mai il tuo indirizzo IP. Spenta, si vedono le iniziali."
        ),
        "contactPhotos",
        list_look,
    );
    choice(
        a,
        &mut c,
        tr!("Messaggi per pagina"),
        "pageSize",
        [25, 50, 100].iter().map(|n| ((*n).into(), n.to_string())).collect(),
        list_look,
    );
    c.tab();
    c.heading(tr!("Disposizione"));
    c.chosen(
        tr!("Colonne"),
        vec![("3".into(), tr!("Tre colonne")), ("2".into(), tr!("Due colonne"))],
        if i.two_columns { "2" } else { "3" },
        |a, k| {
            a.hide_list(false);
            change_on_this_computer(a, |i| i.two_columns = k == "2")
        },
    );
    c.caption(tr!("Con due colonne la mail aperta prende il posto dell'elenco: chiudendola torni lì. Con tre, un tasto accanto al titolo nasconde l'elenco per il momento. In una finestra stretta succede da sé."));
    c.chosen(
        tr!("Voci comuni del menu"),
        vec![("0".into(), tr!("Sopra le caselle")), ("1".into(), tr!("Sotto le caselle"))],
        if i.menu_below { "1" } else { "0" },
        |a, k| change_on_this_computer(a, |i| i.menu_below = k == "1"),
    );
    c.caption(tr!("Dove stanno Tutte le caselle, Contrassegnate e le altre voci comuni, solo su questo dispositivo."));
    show(c, a, "elenco");
}

// ---- mail ----

pub fn computer(a: &Rc<App>) {
    let i = a.store.load();
    let mut c = card(a, "computer");
    c.tab();
    c.heading(tr!("Apertura"));
    let start = startup::at_start();
    c.chosen(
        tr!("Quando accendi il PC"),
        startup::Start::ALL
            .iter()
            .map(|(s, k)| {
                (
                    k.to_string(),
                    match s {
                        startup::Start::No => tr!("Non si apre"),
                        startup::Start::Hidden => tr!("Accanto all’orologio"),
                        startup::Start::Large => tr!("Finestra ingrandita"),
                    },
                )
            })
            .collect(),
        start.key(),
        |a, k| {
            if let Err(e) = startup::change(startup::Start::from_key(k)) {
                a.say(&e.to_string())
            }
            tray::update(a);
            computer(a)
        },
    );
    c.caption(match start {
        startup::Start::No => tr!("Finché non la apri tu non avvisa della posta nuova."),
        startup::Start::Hidden => tr!("Resta un’icona accanto all’orologio, e avvisa della posta nuova."),
        startup::Start::Large => tr!("Si apre da sola, grande quanto lo schermo."),
    });
    c.chosen(
        tr!("Quando la apri tu"),
        vec![("normale".into(), tr!("Finestra normale")), ("grande".into(), tr!("Finestra ingrandita"))],
        if i.open_large { "grande" } else { "normale" },
        |a, k| {
            a.store.change(|i| i.open_large = k == "grande");
            computer(a)
        },
    );
    c.tab();
    mail_links::choice(&mut c);
    c.tab();
    c.chosen(
        tr!("Disegno della finestra"),
        vec![(store::CARD.into(), tr!("La scheda grafica")), (store::SOFTWARE.into(), tr!("Il processore"))],
        if i.renderer == store::SOFTWARE { store::SOFTWARE } else { store::CARD },
        |a, k| {
            a.store.change(|i| i.renderer = k.into());
            computer(a)
        },
    );
    c.caption(tr!(
        "Con il processore Posta usa meno memoria, ma le scritte vengono meno curate. Vale dal prossimo avvio."
    ));
    c.tab();
    if cfg!(windows) {
        c.switch(
            tr!("Chiedi Windows Hello per aprire"),
            tr!("Impronta, volto o PIN all’avvio e dopo cinque minuti senza usarla."),
            i.lock,
            |a, yes| {
                lock::change(a, yes);
                computer(a)
            },
        );
    }
    crate::way_settings::card(a, &mut c, computer);
    c.tab();
    c.heading(tr!("Server")).caption(tr!("Per usare un altro server esci e scrivi il suo indirizzo."));
    c.icon_button("rosso", "i_leave", tr!("Esci"), |a| {
        sheet::close(a);
        a.f.invoke_footer("esci".into())
    });
    show(c, a, "computer");
}
pub fn security(a: &Rc<App>) {
    let mut c = card(a, "sicurezza");
    sic::cards(a, &mut c);
    show(c, a, "sicurezza")
}
pub fn assistants(a: &Rc<App>) {
    let mut c = card(a, "assistenti");
    assistants::assistant_cards(a, &mut c);
    show(c, a, "assistenti")
}
pub fn users(a: &Rc<App>) {
    let mut c = card(a, "utenti");
    people::cards(a, &mut c);
    show(c, a, "utenti")
}
/// The version of this app, and where newer ones come from.
fn version(c: &mut Card, a: &App) {
    c.heading(format!("Posta {}", env!("CARGO_PKG_VERSION")));
    c.icon_button("tasto2", "i_refresh", tr!("Cerca aggiornamenti"), |a| {
        a.say(&tr!("Cerco…"));
        update::search_now()
    });
    if has("da dove") {
        c.field("repo", tr!("Repo su GitHub"), "", &update::place(&a.store)).secret(
            "gettone",
            tr!("Token di GitHub"),
            if a.store.token().is_some() { tr!("Non cambiato") } else { tr!("Solo se la repo è privata") },
        );
        c.caption(tr!("Da qualunque parte arrivino, si installano solo versioni firmate con la chiave di questa app."))
            .error(typed("esito"));
        c.icon_button("tasto", "", tr!("Salva e prova"), |a| {
            let (r, g) = (typed("repo").trim().to_string(), typed("gettone").trim().to_string());
            let repo = update::repo(&r);
            if !r.is_empty() && repo.is_none() {
                set_typed("esito", tr!("Questa non è una repo di GitHub."));
                return sign_ins(a);
            }
            if !g.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_') {
                set_typed("esito", tr!("Questo non sembra un token di GitHub."));
                return sign_ins(a);
            }
            a.store.change(|i| i.repo = repo);
            if !g.is_empty() {
                a.store.put_token(Some(g));
                clear("gettone")
            }
            set_typed("esito", tr!("Provo…"));
            sign_ins(a);
            let d = a.store.clone();
            a.run(async move { Ok(update::sample(d).await) }, |a, r| {
                if let Ok(r) = r
                    && sheet::is_open("impostazioni/accessi")
                {
                    set_typed("esito", r.unwrap_or_else(|e| e));
                    sign_ins(a)
                }
            });
        });
    } else {
        c.icon_button("tasto2", "", tr!("Da dove si aggiorna"), |a| {
            set_typed("da dove", "1");
            sign_ins(a)
        });
    }
}
pub fn sign_ins(a: &Rc<App>) {
    let mut c = card(a, "accessi");
    version(&mut c, a);
    if is_manager(a) {
        c.tab();
        server_sign_ins::sign_in_cards(a, &mut c)
    }
    show(c, a, "accessi");
}
