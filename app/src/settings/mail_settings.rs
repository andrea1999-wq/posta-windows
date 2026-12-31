//! The sections about mail: reading, writing, filters, categories, important messages. Drawn inside the settings (`settings.rs`).
use crate::{
    app::App,
    settings::{card, choice, pref, show, switch},
    sheet::{self, Card, Entry, clear, fetched, has, int_of, list, put, set_typed, text_of, typed},
    site_sign_in, state,
};
use serde_json::{Value, json};
use std::rc::Rc;

pub fn waiting(n: i64) -> String {
    match n {
        0 => tr!("Non aspettare: parte subito"),
        60 => tr!("1 minuto"),
        n if n < 60 => tr!("{0} secondi", n),
        n => tr!("{0} minuti", n / 60),
    }
}
pub fn spots() -> Vec<(String, String)> {
    vec![
        ("any".into(), tr!("Oggetto o testo")),
        ("subject".into(), tr!("Oggetto")),
        ("text".into(), tr!("Testo")),
        ("from".into(), tr!("Mittente")),
    ]
}
/// "Oggetto: fattura e Mittente: @example.com".
pub fn describe(r: &Value) -> String {
    let p = spots();
    list(&r["conditions"])
        .iter()
        .map(|c| {
            format!(
                "{}: “{}”",
                p.iter().find(|x| x.0 == text_of(c, "in")).map_or("", |x| x.1.as_str()),
                text_of(c, "words")
            )
        })
        .collect::<Vec<_>>()
        .join(&if r["all"] == true { tr!(" e ") } else { tr!(" oppure ") })
}
pub fn rule(place: &str, words: &str) -> Value {
    json!({"all": true, "conditions": [{"in": place, "words": words.trim()}]})
}
pub fn reading(a: &Rc<App>) {
    let (mut c, i) = (card(a, "lettura"), a.store.load());
    c.mistakes();
    c.tab();
    switch(a, &mut c, tr!("Segna come letti i messaggi aperti"), String::new(), "markReadOnOpen", reading);
    c.tab();
    switch(
        a,
        &mut c,
        tr!("Mostra sempre le immagini"),
        tr!(
            "Le immagini esterne si vedono appena apri un messaggio, senza chiedere. Restano bloccate nello spam, nel cestino e quando il mittente sembra falso."
        ),
        "alwaysShowImages",
        reading,
    );
    if pref(a, "alwaysShowImages") == true {
        switch(
            a,
            &mut c,
            tr!("Per tutte le mail, senza eccezioni"),
            tr!(
                "Anche nello spam, nel cestino e quando il mittente sembra falso. Chi manda spam può capire che il tuo indirizzo è attivo. I pixel di tracciamento restano bloccati, se lo hai scelto qui sotto."
            ),
            "imagesEverywhere",
            reading,
        );
    }
    switch(
        a,
        &mut c,
        tr!("Blocca i pixel di tracciamento degli altri"),
        tr!(
            "Le immagini invisibili di Amazon, Google, Mailchimp e simili non si scaricano mai, nemmeno quando mostri le immagini."
        ),
        "blockTrackers",
        reading,
    );
    if pref(a, "blockTrackers") == true {
        removable_list(&mut c, tr!("Possono sapere quando apri i loro messaggi"), "permessi", "api/pixel-allowed");
    }
    if pref(a, "alwaysShowImages") != true {
        c.tab();
        c.heading(tr!("Mostra sempre le immagini di"));
        let l = list(&fetched("domini").unwrap_or_default());
        if l.is_empty() && fetched("domini").is_some() {
            c.caption(tr!("Nessuno: le immagini restano bloccate finché non le chiedi tu."));
        }
        for d in &l {
            let (t, k) = (text_of(d, "display").to_string(), text_of(d, "domain").to_string());
            c.entry(Entry::of(&t).with("i_close", tr!("Togli {0}", t), move |a| {
                sheet::submit(
                    a,
                    "DELETE",
                    format!("api/image-domains/{}", crate::api::escape(&k)),
                    Value::Null,
                    reading,
                    |_, v| put("domini", v),
                )
            }));
        }
        let add = |a: &Rc<App>| {
            let d = typed("dominio").trim().to_string();
            if !d.is_empty() {
                sheet::submit(a, "POST", "api/image-domains".into(), json!({"domain": d}), reading, |_, v| {
                    put("domini", v);
                    clear("dominio")
                })
            }
        };
        c.field_submit("dominio", "", "example.com", "", add)
            .icon_button("tasto2", "i_plus", tr!("Aggiungi"), add)
            .caption(tr!(
                "Vale anche per i sottodomini, mai per i messaggi che falliscono il controllo del mittente (DMARC)."
            ));
    }
    crate::offline::push(a, &mut c);
    c.tab();
    c.heading(tr!("Salva gli allegati in"))
        .caption(i.folder.clone().unwrap_or_else(crate::file::downloads).display().to_string());
    c.icon_button("tasto2", "i_folder", tr!("Scegli la cartella…"), |a| {
        a.run(async { Ok(rfd::AsyncFileDialog::new().pick_folder().await.map(|f| f.path().to_path_buf())) }, |a, r| {
            if let Ok(Some(d)) = r {
                a.store.change(|i| i.folder = Some(d));
                if sheet::is_open("impostazioni/lettura") {
                    reading(a)
                }
            }
        })
    });
    if i.folder.is_some() {
        c.icon_button("tasto2", "", tr!("Torna a Download"), |a| {
            a.store.change(|i| i.folder = None);
            reading(a)
        });
    }
    c.caption(tr!("Solo su questo computer. “Scarica tutti” ci crea una cartella con l’oggetto della mail."));
    c.tab();
    c.switch(
        tr!("Leggi i PDF dentro Posta"),
        tr!("Spento, un clic li apre con il programma predefinito."),
        i.pdf_inside,
        |a, yes| {
            a.store.change(|i| i.pdf_inside = yes);
            reading(a)
        },
    );
    c.tab();
    c.heading(tr!("Apri da soli, appena scaricati"));
    c.switch("PDF", "", i.open_pdf, |a, yes| {
        a.store.change(|i| i.open_pdf = yes);
        reading(a)
    });
    c.switch(tr!("Word, Excel, PowerPoint, Visio e simili"), "", i.open_office, |a, yes| {
        a.store.change(|i| i.open_office = yes);
        reading(a)
    });
    c.switch(
        tr!("Programmi e app"),
        tr!("Un allegato può essere pericoloso: lascia spento se non sei sicuro."),
        i.open_programs,
        |a, yes| {
            a.store.change(|i| i.open_programs = yes);
            reading(a)
        },
    );
    c.switch(tr!("Archivi (.zip, .rar e simili)"), "", i.open_archives, |a, yes| {
        a.store.change(|i| i.open_archives = yes);
        reading(a)
    });
    c.caption(tr!("Si aprono con il programma predefinito. Dallo spam non si apre mai niente da solo."));
    show(c, a, "lettura");
}
pub fn writing(a: &Rc<App>) {
    let mut c = card(a, "scrittura");
    c.mistakes();
    if !crate::choose::supported(a) {
        signatures(a, &mut c)
    }
    c.tab();
    let now = pref(a, "undoSendSeconds").as_i64().unwrap_or(10);
    let mut l = vec![0, 5, 10, 20, 30, 40, 50, 60, 120, 300, 600, now];
    l.sort();
    l.dedup();
    choice(
        a,
        &mut c,
        tr!("Dopo “Invia” aspetta"),
        "undoSendSeconds",
        l.into_iter().map(|n| (n.into(), waiting(n))).collect(),
        writing,
    );
    c.caption(tr!(
        "Finché non parte puoi fermare il messaggio con “Annulla” o da “In uscita”. Parte anche se chiudi Posta."
    ));
    switch(
        a,
        &mut c,
        tr!("“Invia” chiede del pixel di lettura"),
        tr!(
            "Se è spento il messaggio parte subito, senza pixel. Per metterlo c’è l’occhio in basso, accanto ad “Allega file”."
        ),
        "askTracking",
        writing,
    );
    drives(&mut c);
    show(c, a, "scrittura");
}
pub fn filters(a: &Rc<App>) {
    let mut c = card(a, "filtri");
    c.mistakes();
    c.tab();
    switch(
        a,
        &mut c,
        tr!("Posta smart"),
        tr!(
            "Divide la posta nuova in Persone, Notifiche e Newsletter. Il gruppo di un mittente si corregge dal messaggio aperto."
        ),
        "smartInbox",
        filters,
    );
    spam(a, &mut c);
    topics(&mut c);
    stars(&mut c);
    show(c, a, "filtri");
}
pub fn removable_list(c: &mut Card, heading: String, k: &'static str, route: &'static str) {
    let l = list(&fetched(k).unwrap_or_default());
    if l.is_empty() {
        return;
    }
    c.tab();
    c.heading(heading);
    for x in l {
        let t = x.as_str().unwrap_or("").to_string();
        c.entry(Entry::of(&t).with("i_close", tr!("Togli {0}", t), move |a| {
            sheet::submit(
                a,
                "DELETE",
                format!("{route}/{}", crate::api::escape(&t)),
                Value::Null,
                reading,
                move |_, v| put(k, v),
            )
        }));
    }
}
pub fn spam(a: &App, c: &mut Card) {
    if pref(a, "spamFilter").is_null() {
        return;
    }
    c.tab();
    switch(
        a,
        c,
        tr!("Avvisami se un messaggio sembra spam"),
        tr!("Impara da ciò che segni con “È spam” e “Non è spam”. Il messaggio resta in arrivo: decidi tu."),
        "spamFilter",
        filters,
    );
    let Some(j) = fetched("spam").filter(|_| pref(a, "spamFilter") == true) else { return };
    c.caption(
        std::iter::once(tr!(
            "Messaggi imparati: {0} di spam, {1} buoni. Per riconoscere le parole ne servono almeno 10 e 10.",
            int_of(&j, "spam"),
            int_of(&j, "ham")
        ))
        .chain(list(&j["errors"]).iter().map(|e| text_of(e, "error").to_string()))
        .collect::<Vec<_>>()
        .join(" "),
    );
    c.icon_button(
        "tasto2",
        "",
        if sheet::busy() { tr!("Un momento…") } else { tr!("Impara dalla posta che ho già") },
        |a| {
            sheet::submit(a, "POST", "api/spam/learn".into(), Value::Null, filters, |a, v| {
                put("spam", v);
                a.refresh()
            })
        },
    );
    if int_of(&j, "spam") + int_of(&j, "ham") > 0 {
        c.icon_button("tasto2", "", tr!("Dimentica tutto"), |a| {
            a.ask(
                &tr!("Dimentica tutto"),
                &tr!("Dimenticare tutto quello che il filtro ha imparato?"),
                &tr!("Dimentica tutto"),
                true,
                |a| {
                    sheet::submit(a, "DELETE", "api/spam".into(), Value::Null, filters, |a, v| {
                        put("spam", v);
                        a.refresh()
                    })
                },
            )
        });
    }
}
pub fn topics_request(a: &Rc<App>, method: &'static str, route: String, body: Value) {
    sheet::submit(a, method, format!("api/topics{route}"), body, filters, |a, v| {
        put("argomenti", v);
        for k in ["categoria", "nome categoria", "dove categoria", "parole categoria"] {
            clear(k)
        }
        clear("regole categoria");
        a.folders();
        a.refresh()
    })
}
pub fn topics(c: &mut Card) {
    let Some(j) = fetched("argomenti").filter(|j| j["available"] == true) else { return };
    let lit = j["on"] == true;
    c.tab();
    c.switch(
        tr!("Dividi le mail in categorie"),
        tr!("Lavoro, acquisti, banca, bollette… Le mail restano dove sono: le categorie sono un altro modo di vederle, nel menu. Il server impara dalle tue mail e dalle tue correzioni, e niente esce da lì."),
        lit,
        |a, yes| topics_request(a, "PUT", "/settings".into(), json!({"on": yes})),
    );
    if !lit {
        return;
    }
    if j["preparing"] == true {
        c.caption(tr!("Sto leggendo le mail per dividerle: fra poco compaiono anche i numeri."));
    }
    for t in list(&j["topics"]) {
        let (id, label, hidden) = (text_of(&t, "id").to_string(), text_of(&t, "name").to_string(), t["hidden"] == true);
        if typed("categoria") == id {
            category_form(c, id);
            continue;
        }
        let mut r = Entry::of(&label).glyph(state::topic_icon(&id));
        if int_of(&t, "total") > 0 {
            r = r.value(crate::more::number(int_of(&t, "total")))
        }
        let (i1, i2, i3) = (crate::api::escape(&id), id.clone(), crate::api::escape(&id));
        let rules = t["rules"].clone();
        let n2 = label.clone();
        c.entry(
            r.with(
                if hidden { "i_eye_off" } else { "i_eye" },
                if hidden { tr!("Mostra nel menu") } else { tr!("Nascondi dal menu") },
                move |a| topics_request(a, "PUT", format!("/{i1}/menu"), json!({"on": hidden})),
            )
            .with("i_write", tr!("Modifica"), move |a| {
                set_typed("categoria", &i2);
                set_typed("nome categoria", &n2);
                put("regole categoria", if rules.is_array() { rules.clone() } else { json!([]) });
                clear("parole categoria");
                filters(a)
            })
            .with("i_delete", tr!("Elimina"), move |a| {
                let id = i3.clone();
                a.ask(
                    &tr!("Eliminare la categoria “{0}”?", label),
                    &tr!("Le mail non si toccano: restano nelle loro cartelle."),
                    &tr!("Elimina"),
                    true,
                    move |a| topics_request(a, "DELETE", format!("/{id}"), Value::Null),
                )
            }),
        );
    }
    if typed("categoria") == "nuova" {
        category_form(c, String::new())
    } else {
        c.icon_button("tasto2", "i_plus", tr!("Aggiungi una categoria"), |a| {
            set_typed("categoria", "nuova");
            set_typed("nome categoria", "");
            put("regole categoria", json!([]));
            clear("parole categoria");
            filters(a)
        });
    }
    if int_of(&j, "removed") > 0 {
        c.icon_button("tasto2", "", tr!("Rimetti quelle di serie"), |a| {
            topics_request(a, "POST", "/defaults".into(), Value::Null)
        });
    }
    let l = list(&j["suggestions"]);
    if !l.is_empty() {
        c.caption(tr!("Scrivono spesso e non sono in nessuna categoria:"));
    }
    for p in l {
        let (label, words) = (text_of(&p, "name").to_string(), text_of(&p, "words").to_string());
        c.entry(Entry::of(&label).hint(&words).with("i_plus", tr!("Aggiungi una categoria"), move |a| {
            topics_request(a, "POST", String::new(), json!({"name": label, "rules": [rule("from", &words)]}))
        }));
    }
}
/// Name and rules of a category, new (empty id) or already there.
pub fn category_form(c: &mut Card, id: String) {
    c.field("nome categoria", tr!("Nome della categoria"), "", "");
    for (i, r) in list(&fetched("regole categoria").unwrap_or_default()).iter().enumerate() {
        c.entry(Entry::of(describe(r)).with("i_close", tr!("Togli questa regola"), move |a| {
            let mut l = list(&fetched("regole categoria").unwrap_or_default());
            if i < l.len() {
                l.remove(i);
            }
            put("regole categoria", l.into());
            filters(a)
        }));
    }
    let place = if has("dove categoria") { typed("dove categoria") } else { "any".into() };
    c.caption(tr!("Regola precisa, se vuoi: le mail con queste parole vanno sempre qui."))
        .chosen(tr!("Dove cercare"), spots(), &place, |a, k| {
            set_typed("dove categoria", k);
            filters(a)
        })
        .field("parole categoria", tr!("Parola o frase"), "", "");
    // What is still being typed counts too.
    let collect_rules = move || {
        let mut l = list(&fetched("regole categoria").unwrap_or_default());
        if typed("parole categoria").trim().chars().count() >= 2 {
            l.push(rule(&place, &typed("parole categoria")))
        }
        l
    };
    {
        let collect_rules = collect_rules.clone();
        c.icon_button("tasto2", "i_plus", tr!("Un’altra regola"), move |a| {
            put("regole categoria", collect_rules().into());
            clear("parole categoria");
            filters(a)
        });
    }
    c.icon_button("tasto", "", tr!("Salva"), move |a| {
        let label = typed("nome categoria").trim().to_string();
        if label.is_empty() {
            return a.say(&tr!("Dai un nome alla categoria."));
        }
        let (m, route) =
            if id.is_empty() { ("POST", String::new()) } else { ("PUT", format!("/{}", crate::api::escape(&id))) };
        topics_request(a, m, route, json!({"name": label, "rules": collect_rules()}))
    });
    c.icon_button("tasto2", "", tr!("Annulla"), |a| {
        clear("categoria");
        filters(a)
    });
}
pub fn word_count() -> usize {
    typed("quante parole").parse().unwrap_or(1)
}
pub fn stars(c: &mut Card) {
    let Some(j) = fetched("regole") else { return };
    c.tab();
    c.heading(tr!("Contrassegna da sola le mail con queste parole"));
    for r in list(&j) {
        let id = crate::api::escape(text_of(&r, "id"));
        c.entry(Entry::of(describe(&r)).glyph("i_star").with("i_close", tr!("Togli questa regola"), move |a| {
            sheet::submit(a, "DELETE", format!("api/star-rules/{id}"), Value::Null, filters, |_, v| put("regole", v))
        }));
    }
    let count = word_count();
    for i in 0..count {
        let k = format!("dove {i}");
        let place = if has(&k) { typed(&k) } else { "any".into() };
        c.chosen(tr!("Dove cercare"), spots(), &place, move |a, x| {
            set_typed(&k, x);
            filters(a)
        });
        c.field(
            &format!("parola {i}"),
            "",
            if place == "from" { "@example.com".into() } else { tr!("Parola o frase") },
            "",
        );
    }
    if count > 1 {
        c.cards(vec![tr!("Ci sono tutte"), tr!("Ne basta una")], has("ne basta una") as usize, |a, i| {
            if i == 1 {
                set_typed("ne basta una", "1")
            } else {
                clear("ne basta una")
            }
            filters(a)
        });
    }
    c.switch(tr!("Vale anche per le ultime 500 mail di ogni casella"), "", has("anche prima"), |a, yes| {
        if yes {
            set_typed("anche prima", "1")
        } else {
            clear("anche prima")
        }
        filters(a)
    });
    if count < 10 {
        c.icon_button("tasto2", "i_plus", tr!("Un’altra parola"), |a| {
            set_typed("quante parole", (word_count() + 1).to_string());
            filters(a)
        });
    }
    c.icon_button("tasto", "", tr!("Salva la regola"), |a| {
        let l: Vec<(String, String)> = (0..word_count())
            .map(|i| {
                (
                    if has(&format!("dove {i}")) { typed(&format!("dove {i}")) } else { "any".into() },
                    typed(&format!("parola {i}")).trim().to_string(),
                )
            })
            .filter(|x| !x.1.is_empty())
            .collect();
        if l.is_empty() || l.iter().any(|x| x.1.chars().count() < 2) {
            return a.say(&tr!("Scrivi almeno due lettere."));
        }
        sheet::submit(
            a,
            "POST",
            "api/star-rules".into(),
            json!({
                "all": !has("ne basta una"),
                "existing": has("anche prima"),
                "conditions": l.iter().map(|(d, t)| json!({"in": d, "words": t})).collect::<Vec<_>>(),
            }),
            filters,
            |a, r| {
                for i in 0..word_count() {
                    clear(&format!("dove {i}"));
                    clear(&format!("parola {i}"))
                }
                clear("quante parole");
                let silent = list(&r["unreachable"])
                    .iter()
                    .filter_map(|x| x.as_str().map(String::from))
                    .collect::<Vec<_>>()
                    .join(", ");
                let mut t = if int_of(&r, "starred") > 0 {
                    tr!("Regola salvata. Mail contrassegnate adesso: {0}.", int_of(&r, "starred"))
                } else {
                    tr!("Regola salvata: vale per le mail che arrivano da ora.")
                };
                if !silent.is_empty() {
                    t += " ";
                    t += &tr!("Queste caselle non hanno risposto: {0}.", silent)
                }
                put("regole", r["rules"].clone());
                a.say(&t);
                a.refresh();
            },
        );
    });
    c.caption(tr!("Basta l’inizio della parola: “fattur” trova fattura e fatture. Maiuscole e accenti non contano. Se togli la stella a mano, la regola non la rimette."));
}
pub fn drives(c: &mut Card) {
    let Some(j) = fetched("dischi") else { return };
    let (mine, rest) = (list(&j["drives"]), list(&j["available"]));
    if mine.is_empty() && rest.is_empty() {
        return;
    }
    c.tab();
    c.heading(tr!("File troppo grandi per una mail"));
    for x in mine {
        let (id, label) =
            (crate::api::escape(text_of(&x, "id")), crate::uploads::drive(text_of(&x, "kind")).to_string());
        c.entry(Entry::of(format!("{label} · {}", text_of(&x, "email"))).with("", tr!("Scollega"), move |a| {
            let id = id.clone();
            a.ask(
                &tr!("Scollegare {0}?", label),
                &tr!("I file già caricati e i loro link restano."),
                &tr!("Scollega"),
                true,
                move |a| {
                    sheet::submit(a, "DELETE", format!("api/drives/{id}"), Value::Null, writing, |_, v| {
                        put("dischi", v)
                    })
                },
            )
        }));
    }
    for who in ["google", "microsoft"] {
        if rest.iter().any(|x| x == who) {
            if typed("disco") == who {
                site_sign_in::push(
                    c,
                    who,
                    site_sign_in::What::File,
                    json!({"email": "", "displayName": "", "color": ""}),
                    writing,
                    |a, t| {
                        clear("disco");
                        if let Some(t) = t {
                            a.say(&t)
                        }
                        writing(a);
                        sheet::ask(a, "api/drives", "dischi", writing)
                    },
                );
            } else {
                c.icon_button(
                    "tasto2",
                    if who == "google" { "i_google" } else { "i_microsoft" },
                    tr!("Collega {0}", crate::uploads::drive(who)),
                    move |a| {
                        clear("aspetto");
                        set_typed("disco", who);
                        writing(a)
                    },
                );
            }
        }
    }
    c.caption(tr!("Vanno nel tuo spazio e nella mail resta un link di sola lettura. Posta te lo chiede ogni volta, prima di caricare."));
}
pub fn signatures(a: &App, c: &mut Card) {
    let mailboxes: Vec<(String, String)> =
        a.p.borrow().mailboxes.iter().map(|c: &state::Mailbox| (c.id.clone(), c.view().to_string())).collect();
    let signature_choices = pref(a, "signatures");
    let id = typed("firma di");
    c.tab();
    c.heading(tr!("Firma"));
    if mailboxes.len() > 1 {
        let l = std::iter::once((String::new(), tr!("Tutte le caselle")))
            .chain(mailboxes.iter().map(|(k, n)| {
                (
                    k.clone(),
                    if signature_choices[k].is_string() { format!("{n} {}", tr!("(diversa)")) } else { n.clone() },
                )
            }))
            .collect();
        c.chosen(tr!("Casella della firma"), l, &id, |a, k| {
            set_typed("firma di", k);
            clear("firma");
            writing(a)
        });
    }
    let has_own = signature_choices[&id].is_string();
    if !id.is_empty() {
        let (k, current, shared) = (id.clone(), signature_choices.clone(), pref(a, "signature"));
        c.switch(tr!("Firma diversa per questa casella"), "", has_own, move |a, yes| {
            let mut t = if current.is_object() { current.clone() } else { json!({}) };
            if yes {
                t[&k] = shared.clone()
            } else if let Some(o) = t.as_object_mut() {
                o.remove(&k);
            }
            clear("firma");
            a.set_preference("signatures", t, writing)
        });
        if !has_own {
            return;
        }
    }
    let now = if id.is_empty() { pref(a, "signature") } else { signature_choices[&id].clone() };
    c.area("firma", "", now.as_str().unwrap_or("")).icon_button("tasto2", "", tr!("Salva"), move |a| {
        let t: Value = typed("firma").into();
        let after = |a: &Rc<App>| {
            a.say(&tr!("Firma salvata"));
            writing(a)
        };
        if id.is_empty() {
            a.set_preference("signature", t, after)
        } else {
            let mut l = signature_choices.clone();
            l[&id] = t;
            a.set_preference("signatures", l, after)
        }
    });
}

// ---- notifications and this computer ----

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rules_and_waits() {
        assert_eq!(
            describe(&json!({
                "all": true,
                "conditions": [{"in": "subject", "words": "fattura"}, {"in": "from", "words": "@example.com"}],
            })),
            "Oggetto: “fattura” e Mittente: “@example.com”"
        );
        assert!(
            describe(&json!({"all": false, "conditions": [{"in": "any", "words": "a"}, {"in": "any", "words": "b"}]}))
                .contains(" oppure ")
        );
        assert_eq!(rule("from", " x "), json!({"all": true, "conditions": [{"in": "from", "words": "x"}]}));
        assert_eq!(
            (waiting(0), waiting(30), waiting(60), waiting(120)),
            (tr!("Non aspettare: parte subito"), "30 secondi".into(), "1 minuto".into(), "2 minuti".into())
        );
    }
}
