//! The people on this server, for whoever manages it: who is there and how much they take, never their mail. As
//! UserSettings.tsx of the site. Drawn inside the settings (`settings.rs`).
use crate::{
    C, Meter,
    api::escape,
    app::App,
    dates, sections,
    settings::users,
    sheet::{self, Card, Entry, Face, clear, fetched, has, int_of, list, put, set_typed, text_of, typed},
    themes,
};
use serde_json::{Value, json};
use slint::{Color, ComponentHandle};
use std::rc::Rc;

const WHAT: [&str; 3] = ["accounts", "sends", "cache"];
const OWNER: u32 = 0xb45309;
/// The card of the limits of everybody who has none of their own.
const EVERYONE: &str = "*";

fn label(w: &str) -> String {
    match w {
        "accounts" => tr!("Caselle collegate"),
        "sends" => tr!("Messaggi al giorno"),
        _ => tr!("Spazio (MB)"),
    }
}
fn about(w: &str) -> String {
    match w {
        "accounts" => tr!("Ogni casella tiene aperti dei collegamenti sul server."),
        "sends" => tr!("Quanti ne può spedire in un giorno, con tutte le sue caselle."),
        _ => tr!(
            "Le mail tenute pronte sul server, per aprirle subito. Oltre, le più vecchie si riprendono dalla casella."
        ),
    }
}
fn glyph(w: &str) -> &'static str {
    match w {
        "accounts" => "i_inbox",
        "sends" => "i_send",
        _ => "i_disk",
    }
}
fn maximum(w: &str) -> i64 {
    if w == "accounts" { 50 } else { 100_000 }
}
/// What `mine` may do to somebody else: the same rules as the server (`managed_user` in its users.rs).
fn actions(mine: &str, role: &str, me: bool) -> &'static [&'static str] {
    if me || role == "owner" || (mine != "owner" && role != "user") {
        &[]
    } else if mine == "owner" {
        &["limits", "manager", "owner", "reset", "delete"]
    } else {
        &["limits", "reset", "delete"]
    }
}
/// The space is told in bytes and limited in MB.
fn used(w: &str, x: i64) -> f64 {
    if w == "cache" { (x as f64 / 104857.6).round() / 10.0 } else { x as f64 }
}
/// From 0 to 1; None: there's no limit.
fn fraction(x: f64, limit: i64) -> Option<f32> {
    (limit > 0).then(|| (x / limit as f64).min(1.0) as f32)
}
fn amount(x: f64) -> String {
    let t = format!("{x}");
    if crate::language::current() == "en" { t } else { t.replace('.', ",") }
}
fn limit_of(x: i64) -> String {
    if x == 0 { "∞".into() } else { x.to_string() }
}
fn day(x: &Value) -> String {
    x.as_str().and_then(dates::instant).map(|t| dates::short(t, chrono::Local::now())).unwrap_or_default()
}

pub fn ask(a: &Rc<App>) {
    sheet::ask(a, "api/users", "utenti", users)
}
/// The section's colour for icons and bars, lighter on dark themes.
fn own(a: &App) -> Color {
    if a.f.global::<C>().get_dark() { themes::rgb(0xd77be0) } else { themes::rgb(sections::find("utenti").hue) }
}
/// Nobody open, nothing half written.
fn close_all() {
    for k in ["aperta", "cosa", "password", "errore", "invita", "nota"] {
        clear(k)
    }
    for w in WHAT {
        clear(&format!("come {w}"));
        clear(&format!("quanto {w}"))
    }
}
fn changed(a: &Rc<App>, r: Value) {
    close_all();
    put("utenti", r);
    let _ = a;
}
fn linked(whom: &str, r: Value) {
    close_all();
    put("link", r);
    set_typed("per", whom)
}

fn meters(a: &App, u: &Value, limits: &Value) -> Vec<Meter> {
    let (k, own) = (a.f.global::<C>(), own(a));
    WHAT.iter()
        .map(|w| {
            let (x, limit) = (used(w, int_of(u, w)), int_of(limits, w));
            let p = fraction(x, limit);
            let tint = match p {
                Some(p) if p >= 1.0 => k.get_danger(),
                Some(p) if p >= 0.8 => k.get_notification(),
                _ => own,
            };
            Meter {
                glyph: glyph(w).into(),
                label: label(w).into(),
                value: amount(x).into(),
                limit: limit_of(limit).into(),
                part: p.unwrap_or(0.0),
                tint,
                bare: false,
            }
        })
        .collect()
}
fn face(a: &App, u: &Value, open: bool, fresh: bool) -> Face {
    let (role, badge, role_tint) = match text_of(u, "role") {
        "owner" => (tr!("Proprietario"), "i_crown", themes::rgb(OWNER)),
        "manager" => (tr!("Gestore"), "i_shield", themes::rgb(sections::find("utenti").hue)),
        _ => Default::default(),
    };
    let mut hint = if u["lastSeen"].is_string() {
        tr!("visto {0}", day(&u["lastSeen"]))
    } else {
        tr!("nessun dispositivo collegato")
    };
    if u["twoFactor"] == true {
        hint = format!("{hint} · {}", tr!("due passaggi"))
    }
    Face {
        name: text_of(u, "name").into(),
        you: if u["me"] == true { tr!("tu") } else { String::new() },
        role,
        badge,
        role_tint,
        hint,
        meters: meters(a, u, &u["limits"]),
        open,
        fresh,
    }
}
pub fn cards(a: &Rc<App>, c: &mut Card) {
    c.tab();
    c.caption(tr!("Ognuno ha le sue caselle, i suoi calendari e le sue impostazioni. Qui vedi chi c'è e quanto usa, mai la loro posta.")).error(typed("errore utenti"));
    let Some(d) = fetched("utenti") else { return };
    // The bars fill only once, not at every touch.
    let fresh = !has("visti");
    set_typed("visti", "1");
    let (all, open) = (list(&d["users"]), typed("aperta"));
    let mine = all.iter().find(|u| u["me"] == true).map_or("manager", |u| text_of(u, "role")).to_string();
    invitation(a, c, &d, &open);
    for u in &all {
        let (id, can) = (text_of(u, "id").to_string(), actions(&mine, text_of(u, "role"), u["me"] == true));
        let is_open = !can.is_empty() && open == id;
        let tap: Option<sheet::Doing> = if can.is_empty() {
            None
        } else {
            Some(Rc::new(move |a, _, _| {
                close_all();
                clear("link");
                if !is_open {
                    set_typed("aperta", id.as_str())
                }
                users(a)
            }))
        };
        c.tab();
        c.person(face(a, u, is_open, fresh), tap);
        if is_open {
            person_open(a, c, u, can, &d["limits"])
        }
    }
    if mine != "owner" {
        return;
    }
    let own = own(a);
    c.tab();
    c.heading(tr!("Limiti di chi non ne ha di suoi"))
        .caption(tr!("Valgono per tutti tranne te. Abbassandoli non si toglie nulla: si fermano solo le aggiunte."));
    if open == EVERYONE {
        limits(c, &d["limits"], None, "api/users/limits".into())
    } else {
        c.meters(
            WHAT.iter()
                .map(|w| Meter {
                    glyph: glyph(w).into(),
                    label: label(w).into(),
                    value: limit_of(int_of(&d["limits"], w)).into(),
                    part: 0.0,
                    tint: own,
                    bare: true,
                    ..Default::default()
                })
                .collect(),
        );
        c.icon_button("tasto2", "i_limits", tr!("Cambia"), |a| {
            close_all();
            set_typed("aperta", EVERYONE);
            users(a)
        });
    }
}
fn invitation(a: &App, c: &mut Card, d: &Value, open: &str) {
    let own = own(a);
    c.tab();
    if let Some(l) = fetched("link") {
        c.heading(if typed("per").is_empty() {
            tr!("Manda questo collegamento a chi vuoi invitare")
        } else {
            tr!("Manda questo collegamento a {0}", typed("per"))
        });
        c.copy(text_of(&l, "url")).caption(tr!("Vale una volta sola, fino al {0}. Chi lo apre entra: mandalo solo alla persona giusta. Non lo rivedrai più.", day(&l["expiresAt"])));
        c.icon_button("tasto", "", tr!("Fatto"), |a| {
            clear("link");
            clear("per");
            users(a)
        });
    } else if has("invita") {
        c.heading(tr!("Invita qualcuno"))
            .field_submit("nota", tr!("Per chi è (solo per ricordartelo)"), "", "", invite)
            .mistakes();
        c.icon_button("tasto", "i_user_add", tr!("Crea l'invito"), invite).icon_button(
            "tasto2",
            "",
            tr!("Annulla"),
            |a| {
                close_all();
                users(a)
            },
        );
    } else {
        c.entry(
            Entry::of(tr!("Invita qualcuno"))
                .glyph("i_user_add")
                .tint(own)
                .hint(tr!("Un collegamento che vale una volta sola, per 7 giorni."))
                .tap(|a| {
                    close_all();
                    set_typed("invita", "1");
                    users(a)
                }),
        );
        // Of what went wrong elsewhere, its own card says.
        if open.is_empty() {
            c.mistakes();
        }
    }
    for x in list(&d["invites"]) {
        let id = text_of(&x, "id").to_string();
        let name = if text_of(&x, "note").is_empty() { tr!("Invito") } else { text_of(&x, "note").into() };
        c.entry(
            Entry::of(name)
                .glyph("i_unread")
                .tint(own)
                .hint(tr!("in attesa, scade il {0}", day(&x["expiresAt"])))
                .with("i_close", tr!("Togli l'invito"), move |a| {
                    sheet::submit(
                        a,
                        "DELETE",
                        format!("api/users/invites/{}", escape(&id)),
                        Value::Null,
                        users,
                        changed,
                    )
                }),
        );
    }
}
fn invite(a: &Rc<App>) {
    let note: String = typed("nota").trim().chars().take(60).collect();
    sheet::submit(a, "POST", "api/users/invites".into(), json!({"note": note}), users, |a, r| {
        linked("", r);
        ask(a)
    });
}
fn person_open(a: &Rc<App>, c: &mut Card, u: &Value, can: &[&'static str], default_limits: &Value) {
    let (id, name, manages) =
        (text_of(u, "id").to_string(), text_of(u, "name").to_string(), text_of(u, "role") == "manager");
    let what = typed("cosa");
    if what == "limits" {
        return limits(c, &u["ownLimits"], Some(default_limits), format!("api/users/{}/limits", escape(&id)));
    }
    if let Some(what) = can.iter().find(|x| **x == what) {
        return confirm(c, id, name, manages, what);
    }
    let (own, danger) = (own(a), a.f.global::<C>().get_danger());
    for &k in can {
        let (t, glyph, tint): (String, &'static str, Color) = match k {
            "limits" => (tr!("Limiti"), "i_limits", own),
            "manager" if manages => (tr!("Togli la gestione"), "i_user_less", own),
            "manager" => (tr!("Nomina gestore"), "i_shield", own),
            "owner" => (
                tr!("Cedi il server"),
                "i_crown",
                if a.f.global::<C>().get_dark() { themes::rgb(0xe08a4a) } else { themes::rgb(OWNER) },
            ),
            "reset" => (tr!("Ha perso la password"), "i_key", own),
            _ => (tr!("Elimina utente"), "i_delete", danger),
        };
        c.entry(Entry::of(t).glyph(glyph).tint(tint).tap(move |a| {
            clear("errore");
            set_typed("cosa", k);
            users(a)
        }));
    }
}
fn back(a: &Rc<App>) {
    let open = typed("aperta");
    close_all();
    if open != EVERYONE {
        set_typed("aperta", open)
    }
    users(a)
}
/// The question before doing something to somebody, with what will happen and one's own password.
fn confirm(c: &mut Card, id: String, name: String, manages: bool, what: &'static str) {
    let (heading, explain, yes) = match what {
        "manager" if manages => (
            tr!("Togliere la gestione a {0}?", name),
            tr!("Resta un utente come gli altri. Gli inviti che ha creato e non ancora usati non valgono più."),
            tr!("Togli la gestione"),
        ),
        "manager" => (
            tr!("{0} gestirà il server con te?", name),
            tr!(
                "Potrà invitare persone, farle rientrare, eliminarle, cambiare i loro limiti e gli accessi di Google e Microsoft. Non potrà toccare te né gli altri gestori."
            ),
            tr!("Nomina gestore"),
        ),
        "owner" => (
            tr!("Cedere il server a {0}?", name),
            tr!(
                "{0} diventa il proprietario e tu resti gestore. Per tornare indietro dovrà essere {1} a ridarti il server.",
                name,
                name
            ),
            tr!("Cedi il server"),
        ),
        "reset" => (
            tr!("Nuovo accesso per {0}", name),
            tr!(
                "Finché non usa il collegamento non cambia nulla. {0} riceverà un avviso sui dispositivi ancora collegati.",
                name
            ),
            tr!("Crea il collegamento"),
        ),
        _ => (
            tr!("Eliminare {0}?", name),
            tr!(
                "Spariscono da questo server le sue caselle collegate, i contatti, le regole e i messaggi non ancora spediti. La posta resta nelle sue caselle. Non si può annullare."
            ),
            tr!("Elimina utente"),
        ),
    };
    c.heading(heading).caption(explain).secret("password", tr!("La tua password di Posta"), "").mistakes();
    c.icon_button(if what == "delete" { "rosso" } else { "tasto" }, "", yes, move |a| {
        let mut body = json!({"password": typed("password")});
        if what == "manager" {
            body["manager"] = (!manages).into()
        }
        let (route, name) =
            (format!("api/users/{}/{}", escape(&id), if what == "manager" { "role" } else { what }), name.clone());
        sheet::submit(a, "POST", route, body, users, move |a, r| {
            if what == "reset" {
                return linked(&name, r);
            }
            changed(a, r);
            if what == "owner" {
                let api = a.api.clone();
                a.run(async move { api.load("api/me").await }, |a, r| {
                    if let Ok(v) = r {
                        a.p.borrow_mut().io = v;
                        if sheet::is_open("impostazioni/utenti") {
                            users(a)
                        }
                    }
                })
            }
        });
    })
    .icon_button("tasto2", "", tr!("Annulla"), back);
}

// ---- limits ----

/// How a limit is written on the page: like everyone, a number, or none.
fn way(x: &Value) -> &'static str {
    match x.as_i64() {
        None => "same",
        Some(0) => "free",
        _ => "number",
    }
}
/// What the page says, as the server wants it: null is like everyone, 0 without limit. None: that isn't a number.
fn chosen(w: &str, way: &str, typed: &str) -> Option<Value> {
    match way {
        "same" => Some(Value::Null),
        "free" => Some(0.into()),
        _ => typed.trim().parse::<i64>().ok().filter(|x| (1..=maximum(w)).contains(x)).map(Into::into),
    }
}
/// `default_limits` None: these are the limits of everyone else.
fn limits(c: &mut Card, now: &Value, default_limits: Option<&Value>, route: String) {
    for w in WHAT {
        let (how, much) = (format!("come {w}"), format!("quanto {w}"));
        let is = if has(&how) { typed(&how) } else { way(&now[w]).to_string() };
        let mut l = vec![("number".to_string(), tr!("Al massimo")), ("free".to_string(), tr!("Senza limite"))];
        if let Some(e) = default_limits {
            l.insert(0, ("same".into(), format!("{} ({})", tr!("Come tutti"), limit_of(int_of(e, w)))))
        }
        c.heading(label(w)).caption(about(w));
        let (at, ids) =
            (l.iter().position(|x| x.0 == is).unwrap_or(0), l.iter().map(|x| x.0.clone()).collect::<Vec<_>>());
        c.cards(l.into_iter().map(|x| x.1).collect(), at, move |a, i| {
            if let Some(k) = ids.get(i) {
                set_typed(&how, k.as_str());
                users(a)
            }
        });
        let start = [int_of(now, w), default_limits.map_or(0, |e| int_of(e, w))]
            .into_iter()
            .find(|x| *x > 0)
            .unwrap_or(match w {
                "accounts" => 5,
                "sends" => 200,
                _ => 50,
            });
        if is == "number" {
            c.field(&much, "", "", &start.to_string());
        }
    }
    let before = now.clone();
    c.mistakes()
        .icon_button("tasto", "i_done", tr!("Salva i limiti"), move |a| {
            let mut body = json!({});
            for w in WHAT {
                let how = format!("come {w}");
                let how = if has(&how) { typed(&how) } else { way(&before[w]).to_string() };
                let Some(x) = chosen(w, &how, &typed(&format!("quanto {w}"))) else {
                    set_typed("errore", tr!("{0}: scrivi un numero da 1 a {1}.", label(w), maximum(w)));
                    return users(a);
                };
                body[w] = x;
            }
            sheet::submit(a, "PUT", route.clone(), body, users, changed);
        })
        .icon_button("tasto2", "", tr!("Annulla"), back);
}

/// Only for the pictures: "u2", "u3 limits", "invito", "link".
#[cfg(debug_assertions)]
pub fn try_out(a: &Rc<App>, arg: &str) {
    close_all();
    clear("link");
    match arg.split_once(' ').unwrap_or((arg, "")) {
        ("invito", _) => set_typed("invita", "1"),
        ("link", _) => linked(
            "",
            json!({
                "url": "https://posta.example.com/?invito=esempio-di-codice-da-mandare",
                "expiresAt": chrono::Local::now().to_rfc3339(),
            }),
        ),
        (id, what) => {
            set_typed("aperta", id);
            if !what.is_empty() {
                set_typed("cosa", what)
            }
        }
    }
    users(a);
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_may_do_what() {
        assert_eq!(actions("owner", "user", false), ["limits", "manager", "owner", "reset", "delete"]);
        assert_eq!(actions("owner", "manager", false), actions("owner", "user", false));
        assert_eq!(actions("manager", "user", false), ["limits", "reset", "delete"]);
        for (mine, role, me) in [
            ("owner", "owner", true),
            ("manager", "manager", false),
            ("manager", "owner", false),
            ("manager", "manager", true),
        ] {
            assert!(actions(mine, role, me).is_empty(), "{mine} {role}")
        }
    }
    #[test]
    fn how_full() {
        assert_eq!((used("cache", 13_002_342), used("sends", 7)), (12.4, 7.0));
        assert_eq!(
            (fraction(4.0, 5), fraction(9.0, 5), fraction(0.0, 5), fraction(9.0, 0)),
            (Some(0.8), Some(1.0), Some(0.0), None)
        );
        assert_eq!((limit_of(0), limit_of(200)), ("∞".into(), "200".into()));
    }
    #[test]
    fn limits_there_and_back() {
        assert_eq!((way(&Value::Null), way(&json!(0)), way(&json!(7))), ("same", "free", "number"));
        assert_eq!(
            (chosen("accounts", "same", "9"), chosen("accounts", "free", ""), chosen("accounts", "number", " 7 ")),
            (Some(Value::Null), Some(json!(0)), Some(json!(7)))
        );
        for (w, t) in [("accounts", "51"), ("accounts", "0"), ("sends", "tanti"), ("sends", "-3"), ("cache", "100001")]
        {
            assert_eq!(chosen(w, "number", t), None, "{w} {t}")
        }
        assert_eq!(chosen("sends", "number", "100000"), Some(json!(100000)));
    }
}
