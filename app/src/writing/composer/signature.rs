//! Signatures while writing: the one under the text, the button that changes it, and the window where one is made. That window is the
//! same as a message's, without its fields: `State::signature` says so.
use super::*;
use crate::choose;

/// It saves by itself: a setting is left soon.
const EVERY: Duration = Duration::from_millis(1500);
/// How wide a picture is seen at first.
const START: i64 = 120;

pub(super) fn signing() -> bool {
    S.with_borrow(|s| s.as_ref().is_some_and(|s| s.signature.is_some()))
}
/// What goes under a message of this mailbox. With an older server it's a plain text.
pub(super) fn under(a: &App, mailbox: &str, reply: bool) -> String {
    let l = choose::all();
    if !choose::supported(a) || l.is_empty() {
        return signature_html(&signature_of(&preferences(a), mailbox));
    }
    let u = choose::using(a);
    choose::block(choose::chosen(&l, &u, mailbox, reply).as_ref(), u["line"] == true)
}
/// A draft has its own already.
fn follows(s: &State) -> Option<bool> {
    (s.i.draft.is_none() && !s.resumed && s.signature.is_none())
        .then(|| s.i.reply_to_of.is_some() || s.i.forwarded.is_some())
}
/// The mailbox changed, or the signatures were read again: changed by hand, it stays.
pub(super) fn renew(a: &App) {
    let Some((mailbox, Some(reply))) = st(|s| (s.i.mailbox.clone(), follows(s))) else { return };
    js(&format!("posta.setSignature({})", text_js(&under(a, &mailbox, reply))));
}
/// Whether there is one to choose; and they are read again, for those written elsewhere.
pub(super) fn refresh(a: &Rc<App>) {
    let shown = |a: &App| {
        let l = st(|s| (s.signature.is_none(), s.i.mailbox.clone()))
            .is_some_and(|(yes, m)| yes && !choose::usable(&choose::all(), &m).is_empty());
        a.f.set_s_signs(l)
    };
    shown(a);
    let round = st(|s| s.round);
    if !signing() {
        choose::load(a, move |a, yes| {
            if yes && st(|s| s.round) == round {
                shown(a);
                renew(a)
            }
        })
    }
}
/// The signature came under a text nobody has touched: there is still nothing to save.
pub(super) fn signed(a: &App, html: String) {
    let still = !touched(a);
    st(|s| s.html = html);
    if still {
        let now = fingerprint(a);
        st(|s| {
            s.saved = now.clone();
            s.before = now
        });
    }
}
/// What whoever manages the server has decided will be under the message.
pub(super) fn office(a: &Rc<App>, mailbox: &str) {
    a.f.set_s_office("".into());
    if signing() || !choose::office_known(a) {
        return;
    }
    let (api, id, round) = (a.api.clone(), mailbox.to_string(), st(|s| s.round));
    let dismiss = format!("api/office/mine?accountId={}", escape(mailbox));
    a.run(async move { api.load(&dismiss).await }, move |a, r| {
        if let Ok(v) = r
            && st(|s| (s.round, s.i.mailbox == id)) == round.map(|n| (n, true))
        {
            a.f.set_s_office(choose::office(&v).into())
        }
    });
}
pub(super) fn menu(a: &Rc<App>, at: f32) {
    let Some(mailbox) = st(|s| s.i.mailbox.clone()) else { return };
    let mine = choose::usable(&choose::all(), &mailbox);
    let mut l: Vec<_> = mine
        .iter()
        .map(|x| choice(text_of(x, "id"), "i_signature", text_of(x, "name").into()).hint(choose::plain_text(x)))
        .collect();
    l.push(choice("nessuna", "i_close", tr!("Nessuna firma")));
    panel(
        a,
        at,
        Panel { menu: true, heading: tr!("Quale firma?"), choices: l, ..Default::default() },
        move |a, id, _| {
            if !id.is_empty() {
                js(&format!(
                    "posta.setSignature({},true)",
                    text_js(&choose::block(mine.iter().find(|x| x["id"] == id), choose::using(a)["line"] == true))
                ))
            }
            in_text()
        },
    );
}

// ---- making one ----

/// Opens a signature, or a template, to change it.
pub fn sign(a: &Rc<App>, x: Value) {
    if !can_replace(a) {
        return;
    }
    placeholder(a);
    let (html, name) = (text_of(&x, "html").to_string(), text_of(&x, "name").to_string());
    a.f.set_s_signing(true);
    a.f.set_s_template(x["template"] == true);
    a.f.set_s_subject(name.as_str().into());
    st(|s| {
        s.html = html.clone();
        s.i = Start { mailbox: sheet::text_of(&x, "accountId").into(), subject_line: name, html, ..Default::default() };
        s.signature = Some(x)
    });
    heading(a);
    a.f.set_s_ready(true);
}
/// The page is ready: an empty one starts from the layouts.
pub(super) fn begun(a: &Rc<App>) {
    if st(|s| s.html.len() < 30).unwrap_or(false) { drawn(a, "layout") } else { in_text() }
}
/// Nothing to send, here: what is pressed and what it does. False: as for a message.
pub(super) fn tap(a: &Rc<App>, what: &str) -> bool {
    if !signing() {
        return false;
    }
    match what {
        "chiudi" | "invia" | "bozza" => finish(a, true),
        "modelli" => drawn(a, "layout"),
        "social" => drawn(a, "social"),
        "modello" => with_text(|a| {
            let Some(mut x) = now(a) else { return };
            x["id"] = Value::Null;
            x["accountId"] = Value::Null;
            x["template"] = true.into();
            a.submit("POST", "api/signatures".into(), x, |a, v| {
                choose::put(&text_of(&v, "id").to_string(), v.clone());
                a.say(&tr!("Modello salvato"))
            });
        }),
        "tardi" | "allega" | "pixel" | "da" | "butta" | "firma" | "aiuto" => {}
        _ => return false,
    }
    true
}
/// The panel with the layouts, or the one with the icons of the services.
fn drawn(a: &Rc<App>, kind: &str) {
    let Some(x) = st(|s| s.signature.clone()).flatten() else { return };
    let then: Answer = Box::new(|_, _, _| in_text());
    let Some(n) = st(|s| {
        s.readings += 1;
        s.panel = Some((s.readings, then));
        s.readings
    }) else {
        return;
    };
    let who = {
        let p = a.p.borrow();
        p.mailboxes
            .iter()
            .find(|c| x["accountId"] == c.id.as_str())
            .or_else(|| p.mailboxes.first())
            .map(|c| (c.display_name.clone(), c.email.clone()))
            .unwrap_or_default()
    };
    let templates: Vec<Value> =
        choose::all().into_iter().filter(|y| y["template"] == true && y["id"] != x["id"]).collect();
    let d = json!({
        "design": if x["design"].is_object() { x["design"].clone() } else { json!({}) },
        "name": who.0,
        "email": who.1,
        "templates": templates,
        "widest": widest(a),
    });
    let p = Panel {
        inside: true,
        heading: if kind == "layout" { tr!("Modelli") } else { tr!("Icone dei social") },
        choices: vec![choice("", "i_close", tr!("Chiudi"))],
        ..Default::default()
    };
    a.f.set_s_veil(2);
    js(&format!(
        "posta.openDesign({n},{},{},{},{d})",
        a.f.window().scale_factor(),
        text_js(&p.html(a.tints())),
        text_js(kind)
    ));
    V.with_borrow(|v| {
        if let Some(v) = v {
            let _ = v.v.focus();
        }
    });
}
fn widest(a: &App) -> i64 {
    choose::using(a)["photo"].as_i64().unwrap_or(800)
}
/// How a picture enters the text: no wider than this, and shown so wide. A message keeps it as it is.
pub(super) fn measures(a: &App) -> (i64, i64) {
    if signing() { (widest(a), START) } else { (0, 0) }
}
pub(super) fn designed(d: Value) {
    st(|s| {
        if let Some(x) = &mut s.signature {
            x["design"] = d;
            s.saved.clear()
        }
    });
}
/// As it is now, ready for the server.
fn now(a: &App) -> Option<Value> {
    let name = a.f.get_s_subject().trim().chars().take(60).collect::<String>();
    st(|s| {
        let mut x = s.signature.clone()?;
        x["html"] = s.html.as_str().into();
        if !name.is_empty() {
            x["name"] = name.into()
        }
        Some(x)
    })
    .flatten()
}
/// Called at every turn of the window.
pub(super) fn follow(a: &Rc<App>) {
    if !st(|s| s.ready && !s.sending && s.latest.is_none_or(|t| t.elapsed() > EVERY)).unwrap_or(false) {
        return;
    }
    st(|s| s.latest = Some(Instant::now()));
    save(a, |a, r| {
        let t = if r.is_ok() { tr!("Salvata") } else { tr!("Non salvato, riprovo") };
        a.f.set_s_state(t.into())
    });
}
/// Only if something changed; `f` then has nothing to do.
fn save(a: &Rc<App>, f: impl FnOnce(&Rc<App>, Outcome<()>) + Send + 'static) -> bool {
    let print = fingerprint(a);
    if st(|s| s.saved == print).unwrap_or(true) {
        return false;
    }
    let Some(x) = now(a) else { return false };
    let (api, round) = (a.api.clone(), st(|s| s.round));
    let dismiss = format!("api/signatures/{}", escape(text_of(&x, "id")));
    a.run(async move { api.submit("PUT", &dismiss, x).await }, move |a, r| {
        if let Ok(v) = &r {
            choose::put(&text_of(v, "id").to_string(), v.clone())
        }
        if st(|s| s.round) != round {
            return;
        }
        if r.is_ok() {
            st(|s| {
                s.saved = print.clone();
                s.before = print
            });
        }
        f(a, r.map(|_| ()));
    });
    true
}
/// Saves and closes; `back`: to the settings it was opened from.
pub(super) fn finish(a: &Rc<App>, back: bool) {
    let out = move |a: &Rc<App>| {
        dismiss(a);
        if back {
            crate::settings::open(a, "firme")
        }
    };
    if !st(|s| s.ready).unwrap_or(false) {
        return out(a);
    }
    with_text(move |a| {
        if !save(a, move |a, r| match r {
            Ok(()) => out(a),
            Err(e) => a.mistake(&e),
        }) {
            out(a)
        }
    });
}

// ---- pictures ----

/// What is done to the picture chosen.
pub(super) fn picture(a: &Rc<App>, what: &str) {
    match what.split_once(' ').unwrap_or((what, "")) {
        ("posto", how) => {
            in_text();
            js(&format!("posta.placePicture({})", text_js(how)))
        }
        ("togli", _) => {
            in_text();
            js("posta.removePicture()")
        }
        ("descrivi", _) => {
            let value = st(|s| sheet::text_of(&s.look, "alt").to_string()).unwrap_or_default();
            let fields = vec![Field {
                id: "testo",
                label: tr!("Descrizione, per chi non vede l’immagine"),
                value,
                kind: "text",
            }];
            let choices =
                vec![choice("salva", "i_done", tr!("Salva")).look("first"), choice("", "i_close", tr!("Annulla"))];
            panel(a, 0.0, Panel { heading: tr!("Descrizione"), fields, choices, ..Default::default() }, |_, id, v| {
                in_text();
                if id == "salva" {
                    js(&format!("posta.describePicture({})", text_js(text_of(v, "testo").trim())))
                }
            });
        }
        _ => {}
    }
}
/// One of the computer, for the panels: null if none was chosen.
pub(super) fn pick_picture(a: &Rc<App>) {
    a.run(chosen_file(), |a, r| {
        let r = r.ok().flatten();
        if let Some((n, None)) = &r {
            a.say(&tr!("Immagine non leggibile: {0}", n))
        }
        js(&format!("posta.pictureChosen({})", json!(r.and_then(|x| x.1))));
    });
}
/// Name and contents, ready for the text; without contents, it isn't a picture.
pub(super) async fn chosen_file() -> Outcome<Option<(String, Option<String>)>> {
    let Some(f) = rfd::AsyncFileDialog::new()
        .add_filter(tr!("Immagine nel testo"), &["png", "jpg", "jpeg", "gif", "webp"])
        .pick_file()
        .await
    else {
        return Ok(None);
    };
    Ok(Some((f.file_name(), crate::header::picture(&f.read().await))))
}

/// The words of the page's scripts, in the language of the program: a test looks for those left out.
pub(super) fn words() -> Value {
    macro_rules! words { ($($t:literal),* $(,)?) => { Value::Object([$(($t.to_string(), Value::from(tr!($t)))),*].into_iter().collect()) } }
    words![
        "Altro…",
        "Cambia foto",
        "Aggiungi foto",
        "Togli foto",
        "Larghezza della foto",
        "I tuoi modelli",
        "I tuoi dati",
        "Saluto, per esempio “Cordiali saluti”",
        "Aspetto",
        "Carattere",
        "Carattere normale",
        "Grandezza del testo",
        "Automatico",
        "Scegli la disposizione",
        "Premine una per metterla nella firma: poi cambi tutto quello che vuoi, a mano.",
        "Numero con il prefisso, per esempio +39",
        "Nome utente o indirizzo",
        "Indirizzo§web",
        "Nome che si legge",
        "Cambia icona",
        "Scegli icona",
        "Sposta prima",
        "Sposta dopo",
        "Togli",
        "Aggiungi un’icona",
        "Forma delle icone",
        "Tonde",
        "Quadrate",
        "Solo il simbolo",
        "Grandezza",
        "Distanza",
        "Di ognuno il suo",
        "Metti nella firma",
        "Sostituire quello che c’è nella firma?",
        "Sostituisci",
        "Annulla",
        "Sito web",
        "Email",
        "Telefono",
        "Indirizzo",
        "Altro",
        "Saluto",
        "Nome",
        "Ruolo",
        "Azienda",
        "Foto a sinistra",
        "Foto a destra",
        "Con una riga colorata",
        "Due colonne",
        "Al centro",
        "Breve",
        "Trascina per spostare l’immagine"
    ]
}
