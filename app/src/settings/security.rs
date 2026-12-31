//! Two-step verification, passkeys, devices, activity and password; the assistants; the sign-ins from Google's and Microsoft's
//! site. As SecuritySettings.tsx, AssistantSettings.tsx and ServerSignIns.tsx. Drawn inside the settings (`settings.rs`).
use crate::{
    C,
    app::App,
    dates,
    settings::security,
    sheet::{self, Card, Entry, clear, fetched, has, int_of, list, put, set_typed, text_of, typed},
};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

pub fn short(v: &Value) -> String {
    v.as_str().and_then(dates::instant).map(|t| dates::short(t, chrono::Local::now())).unwrap_or_default()
}

// ---- the user's own security ----

pub fn ask(a: &Rc<App>) {
    for (route, k) in [
        ("api/2fa", "2fa"),
        ("api/passkeys", "passkey"),
        ("api/sessions", "sessioni"),
        ("api/security-events", "eventi"),
    ] {
        sheet::ask(a, route, k, security)
    }
}
/// From the user agent to "Firefox su Windows".
fn device(ua: &str) -> String {
    let c = |l: &[&str]| l.iter().any(|x| ua.contains(x));
    let b = if c(&["PostaApp/"]) {
        "App"
    } else if c(&["Edg/"]) {
        "Edge"
    } else if c(&["OPR/"]) {
        "Opera"
    } else if c(&["Firefox/", "FxiOS"]) {
        "Firefox"
    } else if c(&["Chrome/", "CriOS"]) {
        "Chrome"
    } else if c(&["Safari/"]) {
        "Safari"
    } else {
        ""
    };
    let o = if c(&["Android"]) {
        "Android".into()
    } else if c(&["iPhone", "iPad"]) {
        tr!("iPhone o iPad")
    } else if c(&["Windows"]) {
        "Windows".into()
    } else if c(&["Mac OS X"]) {
        "Mac".into()
    } else if c(&["Linux"]) {
        "Linux".into()
    } else {
        String::new()
    };
    match (b.is_empty(), o.is_empty()) {
        (false, false) => tr!("{0} su {1}", b, o),
        (false, true) => b.into(),
        (true, false) => o,
        _ => tr!("Dispositivo sconosciuto"),
    }
}
fn event(k: &str) -> String {
    match k {
        "login" => tr!("Accesso con la password"),
        "passkey-login" => tr!("Accesso con passkey"),
        "app-login" => tr!("Accesso dell'app dal browser"),
        "recovery-login" => tr!("Accesso con un codice di recupero"),
        "registered" => tr!("Utente creato"),
        "wrong-password" => tr!("Password sbagliata"),
        "wrong-code-once" => tr!("Password giusta, codice sbagliato"),
        "wrong-code" => tr!("Password giusta, codice sbagliato più volte"),
        "login-blocked" => tr!("Troppi tentativi: accesso bloccato per un po'"),
        "password-changed" => tr!("Password cambiata"),
        "sessions-closed" => tr!("Altri dispositivi scollegati"),
        "2fa-on" => tr!("Verifica in due passaggi attivata"),
        "2fa-off" => tr!("Verifica in due passaggi disattivata"),
        "passkey-added" => tr!("Passkey aggiunta"),
        "passkey-removed" => tr!("Passkey tolta"),
        "assistant-added" => tr!("Assistente collegato"),
        "assistant-removed" => tr!("Assistente scollegato"),
        "reset" => tr!("Accesso reimpostato dal server"),
        "user-invited" => tr!("Invito creato"),
        "user-joined" => tr!("Un invitato si è iscritto"),
        "user-deleted" => tr!("Utente eliminato"),
        "access-link-made" => tr!("Collegamento di rientro creato"),
        "access-link" => tr!("Chi gestisce il server ha creato un collegamento per farti rientrare"),
        "manager-made" => tr!("Gestore nominato"),
        "manager-removed" => tr!("Gestione tolta"),
        "manager-on" => tr!("Ora gestisci anche tu il server"),
        "manager-off" => tr!("Non gestisci più il server"),
        "owner-given" => tr!("Server ceduto"),
        "owner-received" => tr!("Il server ora è tuo"),
        k => k.into(),
    }
}
pub fn cards(a: &Rc<App>, c: &mut Card) {
    let k = a.f.global::<C>();
    c.tab();
    c.heading(tr!("Verifica in due passaggi"));
    c.error(typed("errore 2fa"));
    if let Some(j) = fetched("2fa") {
        let yes = j["enabled"] == true;
        let mut t = if yes {
            tr!("Attiva. Codici di recupero rimasti: {0}.", int_of(&j, "recoveryCodes"))
        } else {
            tr!("Non attiva: chi scopre la password entra nella tua posta.")
        };
        if yes && int_of(&j, "recoveryCodes") <= 2 {
            t += " ";
            t += &tr!("Sono quasi finiti: disattivala e riattivala per averne di nuovi.")
        }
        c.entry(
            Entry::of(t)
                .glyph(if yes { "i_shield" } else { "i_shield_warning" })
                .tint(if yes { k.get_success() } else { k.get_danger() })
                .with("", if yes { tr!("Disattiva") } else { tr!("Attiva") }, move |a| {
                    sheet::open(a, "due");
                    if yes { turn_off(a) } else { turn_on(a) }
                }),
        );
    }
    if let Some(j) = fetched("passkey").filter(|j| j["available"] == true) {
        c.tab();
        c.heading(tr!("Impronta, volto o PIN (passkey)"))
            .caption(tr!("Entri dal browser senza scrivere la password: con Face ID su iPhone, l'impronta sul telefono, Windows Hello sul PC. Vale anche al posto del codice di verifica."));
        for p in list(&j["passkeys"]) {
            let (id, label) = (text_of(&p, "id").to_string(), text_of(&p, "name").to_string());
            c.entry(
                Entry::of(&label)
                    .glyph("i_fingerprint")
                    .hint(format!(
                        "{} · {}",
                        tr!("creata il {0}", short(&p["createdAt"])),
                        if p["lastUsed"].is_string() {
                            tr!("usata il {0}", short(&p["lastUsed"]))
                        } else {
                            tr!("mai usata")
                        }
                    ))
                    .with("i_delete", tr!("Togli"), move |a| {
                        let id = id.clone();
                        a.ask(
                            &tr!("Togli"),
                            &tr!("Togliere la passkey “{0}”?", label),
                            &tr!("Togli"),
                            true,
                            move |a| {
                                sheet::submit(
                                    a,
                                    "DELETE",
                                    format!("api/passkeys/{}", crate::api::escape(&id)),
                                    Value::Null,
                                    security,
                                    |a, _| ask(a),
                                )
                            },
                        )
                    }),
            );
        }
        c.icon_button("tasto2", "i_fingerprint", tr!("Aggiungi questo dispositivo"), |a| {
            if let Some(u) = a.store.load().url().and_then(|u| u.join("?settings=sicurezza").ok()) {
                crate::file::outside(u.as_str())
            }
        });
    }
    c.tab();
    c.heading(tr!("Dispositivi collegati")).error(typed("errore sessioni"));
    let l = list(&fetched("sessioni").unwrap_or_default());
    for x in &l {
        let here = x["current"] == true;
        let mut r = Entry::of(device(text_of(x, "userAgent")))
            .glyph(if text_of(x, "userAgent").contains("Android") || text_of(x, "userAgent").contains("iPhone") {
                "i_phone"
            } else {
                "i_computer"
            })
            .hint(format!("{} · {}", text_of(x, "ip"), tr!("usato {0}", short(&x["lastUsed"]))));
        if here {
            r = r.value(tr!("questo"))
        } else {
            let id = text_of(x, "id").to_string();
            r = r.with("i_leave", tr!("Scollega"), move |a| {
                sheet::submit(
                    a,
                    "DELETE",
                    format!("api/sessions/{}", crate::api::escape(&id)),
                    Value::Null,
                    security,
                    |a, _| ask(a),
                )
            })
        }
        c.entry(r);
    }
    if l.iter().filter(|x| x["current"] != true).count() > 1 {
        c.icon_button("rosso", "", tr!("Scollega tutti gli altri"), |a| {
            sheet::submit(a, "POST", "api/sessions/revoke-others".into(), Value::Null, security, |a, _| ask(a))
        });
    }
    c.tab();
    c.heading(tr!("Attività recente"))
        .caption(tr!("Accessi e modifiche alla sicurezza. Se una riga non ti torna, cambia la password: scollega tutti gli altri."))
        .error(typed("errore eventi"));
    let l = list(&fetched("eventi").unwrap_or_default());
    let all = has("tutti");
    if l.is_empty() && fetched("eventi").is_some() {
        c.caption(tr!("Ancora niente."));
    }
    for e in l.iter().take(if all { usize::MAX } else { 6 }) {
        let mut hint = vec![short(&e["at"])];
        if !text_of(e, "userAgent").is_empty() {
            hint.push(device(text_of(e, "userAgent")))
        }
        hint.push(text_of(e, "ip").into());
        hint.retain(|t| !t.is_empty());
        let t = event(text_of(e, "kind"))
            + &if text_of(e, "detail").is_empty() { String::new() } else { format!(" · {}", text_of(e, "detail")) };
        c.entry(
            Entry::of(t)
                .hint(hint.join(" · "))
                .glyph(if e["failed"] == true { "i_warning" } else { "i_done" })
                .tint(if e["failed"] == true { k.get_danger() } else { k.get_muted() }),
        );
    }
    if !all && l.len() > 6 {
        c.icon_button("tasto2", "", tr!("Mostra tutto"), |a| {
            set_typed("tutti", "1");
            security(a)
        });
    }
    c.tab();
    c.heading(tr!("Cambia password"));
    c.secret("ora", tr!("Password attuale"), "")
        .secret("nuova", tr!("Password nuova (almeno {0} caratteri)", 8), "")
        .secret("ancora", tr!("Ripeti la password nuova"), "");
    c.icon_button("tasto2", "", tr!("Cambia password"), |a| {
        if typed("nuova") != typed("ancora") {
            return a.say(&tr!("Le due password nuove non coincidono"));
        }
        sheet::submit(
            a,
            "PUT",
            "api/password".into(),
            json!({"current": typed("ora"), "next": typed("nuova")}),
            security,
            |a, _| {
                for k in ["ora", "nuova", "ancora"] {
                    clear(k)
                }
                a.say(&tr!("Password cambiata. Gli altri dispositivi devono rientrare."));
                ask(a)
            },
        );
    });
}
fn come_back(a: &Rc<App>) {
    crate::settings::open(a, "sicurezza")
}
fn turn_on(a: &Rc<App>) {
    let mut c = Card::new(tr!("Verifica in due passaggi")).back(come_back);
    c.tab();
    if let Some(l) = fetched("recupero") {
        let l = list(&l).iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>().join("\n");
        c.heading(tr!("Verifica attiva.")).caption(tr!("Salva questi codici di recupero fuori da qui: ognuno vale una volta sola, se perdi il telefono. Non li rivedrai più.")).copy(l);
        c.footer_button("tasto", "", tr!("Li ho salvati"), come_back);
    } else if let Some(j) = fetched("segreto") {
        c.caption(tr!(
            "Inquadra il quadrato con l’app di verifica del telefono (per esempio Aegis), poi scrivi le sei cifre."
        ))
        .qr_code(text_of(&j, "uri"))
        .caption(tr!("Oppure copia lì questo codice:"))
        .copy(text_of(&j, "secret"))
        .field_submit("codice", tr!("Codice a sei cifre"), "", "", confirm)
        .mistakes();
        c.footer_button("tasto", "", tr!("Attiva"), confirm);
    } else {
        let route = |a: &Rc<App>| {
            sheet::submit(a, "POST", "api/2fa/setup".into(), json!({"password": typed("password")}), turn_on, |_, r| {
                put("segreto", r)
            })
        };
        c.secret("password", tr!("La tua password"), "").mistakes();
        c.footer_button("tasto", "", tr!("Continua"), route);
    }
    c.show(a, "due");
}
fn confirm(a: &Rc<App>) {
    sheet::submit(a, "POST", "api/2fa/enable".into(), json!({"code": typed("codice").trim()}), turn_on, |a, r| {
        a.p.borrow_mut().io["twoFactor"] = true.into();
        put("recupero", r["recoveryCodes"].clone())
    })
}
fn turn_off(a: &Rc<App>) {
    let mut c = Card::new(tr!("Verifica in due passaggi")).back(come_back);
    c.tab();
    c.secret("password", tr!("La tua password"), "")
        .field("codice", tr!("Codice di verifica o di recupero"), "", "")
        .mistakes();
    c.footer_button("rosso", "", tr!("Disattiva"), |a| {
        sheet::submit(
            a,
            "POST",
            "api/2fa/disable".into(),
            json!({"password": typed("password"), "code": typed("codice").trim()}),
            turn_off,
            |a, _| {
                a.p.borrow_mut().io["twoFactor"] = false.into();
                come_back(a)
            },
        )
    });
    c.show(a, "due");
}

// ---- assistants ----

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_is_linked() {
        assert_eq!(device("Mozilla/5.0 (Windows NT 10.0) Chrome/120 Safari/537 Edg/120"), "Edge su Windows");
        assert_eq!(
            (device(&crate::api::agent()).split(' ').next(), device("curl")),
            (Some("App"), "Dispositivo sconosciuto".into())
        );
    }
}
