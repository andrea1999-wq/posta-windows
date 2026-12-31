//! The assistants that may read the mail: their keys, permissions and activity. As AssistantSettings.tsx.
use crate::{
    app::App,
    dates,
    more::mailbox_name,
    security::short,
    settings::assistants,
    sheet::{self, Card, Entry, clear, fetched, has, list, put, set_typed, text_of, typed},
};
use serde_json::{Value, json};
use std::rc::Rc;

pub fn grants() -> [(&'static str, String, String); 6] {
    [
        ("mail:read", tr!("Leggere la posta"), String::new()),
        ("mail:organize", tr!("Riordinarla"), tr!("segna, archivia, sposta, cestina; mai elimina per sempre")),
        ("mail:draft", tr!("Preparare bozze"), tr!("le rileggi e le spedisci tu")),
        ("mail:send", tr!("Spedire da solo"), tr!("ricevi un avviso e hai un minuto per fermarlo")),
        ("calendar:read", tr!("Leggere i calendari"), String::new()),
        ("calendar:write", tr!("Creare e cambiare eventi"), String::new()),
    ]
}
pub fn ask_assistants(a: &Rc<App>) {
    sheet::ask(a, "api/assistants", "assistenti", assistants);
    sheet::ask(a, "api/assistants/activity", "registro", assistants)
}
pub fn assistant_cards(a: &Rc<App>, c: &mut Card) {
    c.tab();
    c.caption(tr!("Un assistente come Claude può leggere la tua posta e i calendari, solo con i permessi che scegli tu. Quello che legge arriva a chi lo gestisce: per Claude, ad Anthropic.")).error(typed("errore assistenti"));
    let j = fetched("assistenti").unwrap_or_default();
    for t in list(&j["tokens"]) {
        let p = grants();
        let can = list(&t["scopes"])
            .iter()
            .filter_map(|k| p.iter().find(|x| k == x.0).map(|x| x.1.clone()))
            .collect::<Vec<_>>()
            .join(" · ");
        let mailboxes = t["accounts"].as_array().map_or_else(
            || tr!("Tutte le caselle"),
            |l| l.iter().filter_map(|x| x.as_str()).map(|x| mailbox_name(a, x)).collect::<Vec<_>>().join(", "),
        );
        let expires = match t["expiresAt"].as_str().and_then(dates::instant) {
            None => tr!("senza scadenza"),
            Some(x) if x < chrono::Local::now().timestamp_millis() => tr!("scaduta"),
            Some(_) => tr!("scade il {0}", short(&t["expiresAt"])),
        };
        let last_used = if t["lastUsed"].is_string() {
            tr!("usata {0} da {1}", short(&t["lastUsed"]), text_of(&t, "lastIp"))
        } else {
            tr!("mai usata")
        };
        let (id, label) = (text_of(&t, "id").to_string(), text_of(&t, "name").to_string());
        c.entry(
            Entry::of(&label).glyph("i_assistant").hint(format!("{can}\n{mailboxes} · {expires} · {last_used}")).with(
                "",
                tr!("Scollega"),
                move |a| {
                    let id = id.clone();
                    a.ask(&tr!("Scollega"), &tr!("Scollegare {0}?", label), &tr!("Scollega"), true, move |a| {
                        sheet::submit(
                            a,
                            "DELETE",
                            format!("api/assistants/{}", crate::api::escape(&id)),
                            Value::Null,
                            assistants,
                            |a, _| ask_assistants(a),
                        )
                    })
                },
            ),
        );
    }
    let url = text_of(&j, "url").to_string();
    c.icon_button("tasto2", "i_assistant", tr!("Collega un assistente"), move |a| {
        sheet::open(a, "assistente");
        set_typed("url", &url);
        for k in ["mail:read", "mail:draft", "calendar:read", "tutte"] {
            set_typed(k, "1")
        }
        set_typed("giorni", "90");
        new_assistant(a)
    });
    let direct = a.p.borrow().preference("assistantDirect").clone();
    if !direct.is_null() {
        c.tab();
        c.switch(
            tr!("Risposta diretta"),
            tr!("Il testo che chiedi all'assistente finisce subito nel messaggio, senza ripassare dalla sua chat; con “Annulla” torna il tuo. Spenta, Posta te lo propone e decidi tu. Non parte mai niente da solo."),
            direct == true,
            |a, yes| a.set_preference("assistantDirect", yes.into(), assistants),
        );
    }
    let l = list(&fetched("registro").unwrap_or_default());
    if !l.is_empty() {
        c.tab();
        c.heading(tr!("Che cosa hanno fatto"));
        for e in l.iter().take(20) {
            let t = [text_of(e, "tool"), text_of(e, "detail")]
                .into_iter()
                .filter(|x| !x.is_empty())
                .collect::<Vec<_>>()
                .join(" · ");
            c.entry(
                Entry::of(t).hint(
                    [text_of(e, "assistant").to_string(), text_of(e, "mailbox").to_string(), short(&e["at"])]
                        .into_iter()
                        .filter(|x| !x.is_empty())
                        .collect::<Vec<_>>()
                        .join(" · "),
                ),
            );
        }
    }
}
pub fn toggle_flag(k: &str, yes: bool) {
    if yes { set_typed(k, "1") } else { clear(k) }
}
pub fn new_assistant(a: &Rc<App>) {
    let reopen = |a: &Rc<App>| crate::settings::open(a, "assistenti");
    let mut c = Card::new(tr!("Collega un assistente")).back(reopen);
    if let Some(t) = fetched("gettone") {
        c.tab();
        c.heading(tr!("Fatto. Copia la chiave adesso: non la rivedrai più."))
            .copy(text_of(&t, "token"))
            .caption(tr!("Indirizzo"))
            .copy(typed("url"));
        c.caption(tr!("Su claude.ai: Connettori, «Aggiungi connettore personalizzato», incolla l'indirizzo e scegli «API key» con la chiave. Se non c'è, scegli «No sign-in» e fra le «Request headers» metti {0} con valore {1}, uno spazio e la chiave.", "Authorization", "Bearer"));
        c.footer_button("tasto", "", tr!("L'ho copiata"), reopen);
        return c.show(a, "assistente");
    }
    c.tab();
    c.field("nome", tr!("Nome"), "", "Claude");
    c.tab();
    c.heading(tr!("Può"));
    for (k, t, hint) in grants() {
        c.switch(t, hint, has(k), move |a, yes| {
            toggle_flag(k, yes);
            new_assistant(a)
        });
    }
    if has("mail:send") {
        c.error(tr!("Attenzione: una mail scritta apposta può provare a dare ordini all'assistente. Con questo permesso potrebbe spedire a tuo nome. Le bozze sono più sicure."));
    }
    let mailboxes: Vec<(String, String)> =
        a.p.borrow().mailboxes.iter().map(|c| (c.id.clone(), c.view().to_string())).collect();
    if mailboxes.len() > 1 {
        c.tab();
        c.heading(tr!("Caselle")).switch(tr!("Tutte, anche quelle che aggiungerai"), "", has("tutte"), |a, yes| {
            toggle_flag("tutte", yes);
            new_assistant(a)
        });
        if !has("tutte") {
            for (id, n) in &mailboxes {
                let k = format!("casella {id}");
                c.switch(n, "", has(&k), move |a, yes| {
                    toggle_flag(&k, yes);
                    new_assistant(a)
                });
            }
        }
    }
    c.tab();
    c.chosen(
        tr!("Vale per"),
        vec![
            ("30".into(), tr!("30 giorni")),
            ("90".into(), tr!("3 mesi")),
            ("365".into(), tr!("Un anno")),
            ("".into(), tr!("Senza scadenza")),
        ],
        &typed("giorni"),
        |a, k| {
            set_typed("giorni", k);
            new_assistant(a)
        },
    );
    c.secret("password", tr!("La tua password di Posta"), "").mistakes();
    c.footer_button("tasto", "", tr!("Crea la chiave"), move |a| {
        let scopes: Vec<&str> = grants().iter().map(|p| p.0).filter(|k| has(k)).collect();
        let its_mailboxes: Vec<&String> =
            mailboxes.iter().map(|c| &c.0).filter(|id| has(&format!("casella {id}"))).collect();
        if scopes.is_empty() || !has("tutte") && its_mailboxes.is_empty() {
            return a.say(&tr!("Scegli almeno un permesso e una casella."));
        }
        sheet::submit(
            a,
            "POST",
            "api/assistants".into(),
            json!({
                "name": typed("nome").trim(),
                "scopes": scopes,
                "accounts": if has("tutte") { Value::Null } else { json!(its_mailboxes) },
                "days": typed("giorni").parse::<u32>().ok(),
                "password": typed("password"),
            }),
            new_assistant,
            |_, r| put("gettone", r),
        );
    });
    c.show(a, "assistente");
}

// ---- Google's and Microsoft's sign-ins, set once by the server's manager ----

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn every_grant_has_a_name() {
        for (k, n, _) in grants() {
            assert!(k.contains(':') && !n.is_empty())
        }
    }
}
