//! The pages reached from the menu on the left: subscriptions, reading pixel, outgoing mail. The others have a file of their own.
use crate::{
    C,
    app::App,
    conversations::Person,
    dates,
    sheet::{self, Card, Entry, fetched, int_of, is_open, list, open as page, text_of, typed},
    state::Where,
    themes,
};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::{rc::Rc, time::Duration};

pub fn open(a: &Rc<App>, which: &str) {
    if a.f.get_screen() != "posta" {
        return;
    }
    if which != "calendario" {
        crate::calendar::go_away()
    }
    match which {
        "calendario" => crate::calendar::open(a),
        "caselle" => crate::mailboxes::open(a),
        "iscrizioni" => {
            page(a, "iscrizioni");
            subscriptions(a);
            read_subscriptions(a)
        }
        "pixel" => {
            page(a, "pixel");
            sheet::set_typed("quali", "0");
            pixel(a);
            sheet::ask(a, "api/tracked", "tutte", pixel)
        }
        "uscita" => {
            page(a, "uscita");
            sheet::put("uscita", a.p.borrow().outbox.clone().into());
            outbox(a);
            read_outbox(a);
            refresh_while_open(a)
        }
        "attesa" => crate::waiting::open(a),
        "impostazioni" => crate::settings::open(a, ""),
        q => {
            if let Some(t) = q.strip_prefix("impostazioni ") {
                crate::settings::open(a, t)
            }
        }
    }
}
/// The language changed: the page on the screen starts again, unless something is being typed there.
pub fn reload(a: &Rc<App>) {
    let n = sheet::label(a);
    match n.split_once('/') {
        Some(("impostazioni", k)) => crate::settings::open(a, k),
        None if ["calendario", "caselle", "iscrizioni", "pixel", "uscita", "attesa"].contains(&n.as_str()) => {
            open(a, &n)
        }
        _ => {}
    }
}
pub fn close(a: &Rc<App>) {
    crate::calendar::go_away();
    sheet::close(a)
}
/// "it" 1234 -> "1.234".
pub fn number(x: i64) -> String {
    let t = x.to_string();
    let point = if crate::language::current() == "en" { ',' } else { '.' };
    let mut o = String::new();
    for (i, c) in t.chars().enumerate() {
        if i > 0 && (t.len() - i) % 3 == 0 {
            o.push(point)
        }
        o.push(c)
    }
    o
}
pub fn mailbox_name(a: &App, id: &str) -> String {
    a.p.borrow().mailboxes.iter().find(|c| c.id == id).map_or_else(|| tr!("Casella"), |c| c.view().into())
}
pub fn has_many_mailboxes(a: &App) -> bool {
    a.p.borrow().mailboxes.len() > 1
}
pub fn moment(t: &str) -> String {
    dates::instant(t).map(|t| dates::short(t, chrono::Local::now())).unwrap_or_default()
}
pub fn people(v: &Value) -> Vec<Person> {
    serde_json::from_value(v.clone()).unwrap_or_default()
}

// ---- subscriptions ----

/// While the server is still going through the mail, one looks again.
fn read_subscriptions(a: &Rc<App>) {
    let api = a.api.clone();
    a.run(async move { api.load("api/subscriptions").await }, |a, r| {
        if !is_open("iscrizioni") {
            return;
        }
        match r {
            Ok(v) => {
                let again = list(&v["mailboxes"]).iter().any(|m| m["scanning"] == true);
                sheet::clear("errore");
                sheet::put("iscrizioni", v);
                if again {
                    slint::Timer::single_shot(Duration::from_secs(1), || {
                        crate::app::then(|a| {
                            if is_open("iscrizioni") {
                                read_subscriptions(a)
                            }
                        })
                    })
                }
            }
            Err(e) => sheet::set_typed("errore", e.explain()),
        }
        subscriptions(a);
    });
}
const DAYS_3: i64 = 3 * 86_400_000;
/// Whoever sends has a few days to stop; if they still write after that, one can ask again.
fn still_typing(x: &Value) -> bool {
    dates::instant(text_of(x, "unsubscribedAt"))
        .is_some_and(|c| dates::instant(text_of(x, "last")).unwrap_or(0) - c > DAYS_3)
}
fn already_asked(x: &Value) -> bool {
    x["unsubscribedAt"].is_string()
}
/// Without those already asked to stop: their mail stays, they only leave this page.
fn senders(v: &Value, filter: &str, recents: bool) -> Vec<Value> {
    let f = filter.trim().to_lowercase();
    let mut l: Vec<Value> = list(&v["senders"])
        .into_iter()
        .filter(|x| !already_asked(x) || still_typing(x))
        .filter(|x| {
            f.is_empty()
                || text_of(x, "address").to_lowercase().contains(&f)
                || text_of(x, "name").to_lowercase().contains(&f)
        })
        .collect();
    if recents {
        l.sort_by_key(|x| std::cmp::Reverse(dates::instant(text_of(x, "last")).unwrap_or(0)))
    }
    l
}
fn subscriptions(a: &Rc<App>) {
    let d = fetched("iscrizioni");
    let v0 = d.clone().unwrap_or_default();
    let mailboxes = list(&v0["mailboxes"]);
    let in_progress: Vec<&Value> =
        mailboxes.iter().filter(|m| m["scanning"] == true && m["complete"] != true).collect();
    let reading = !in_progress.is_empty() || d.is_none() && !sheet::has("errore");
    let mut c = Card::new(tr!("Iscrizioni")).waiting(reading);
    let recents = typed("recenti") == "1";
    c.tab();
    c.caption(tr!("Newsletter e liste nella posta in arrivo di chi ti ha scritto negli ultimi 3 mesi. Il cestino prende solo quelle: ordini, ricevute e altre mail dello stesso mittente restano, se non sono state mandate come lista."));
    c.cards(vec![tr!("Scrivono di più"), tr!("Più recenti")], recents as usize, |a, n| {
        sheet::set_typed("recenti", n.to_string());
        subscriptions(a)
    });
    c.field_submit("cerca", "", tr!("Cerca un mittente"), "", subscriptions);
    if reading {
        let t: i64 = in_progress.iter().map(|m| int_of(m, "total")).sum();
        c.caption(if t > 0 {
            tr!(
                "Leggo la posta in arrivo: {0} di {1}…",
                number(in_progress.iter().map(|m| int_of(m, "scanned")).sum()),
                number(t)
            )
        } else {
            tr!("Leggo la posta in arrivo…")
        });
    }
    c.mistakes();
    for m in &mailboxes {
        if let Some(e) = m["error"].as_str() {
            c.error(format!("{}: {e}", mailbox_name(a, text_of(m, "accountId"))));
        } else if m["limited"] == true {
            c.caption(tr!(
                "{0}: guardati solo i {1} messaggi più recenti.",
                mailbox_name(a, text_of(m, "accountId")),
                number(int_of(m, "total"))
            ));
        }
    }
    let l = senders(&v0, &typed("cerca"), recents);
    c.tab();
    if l.is_empty() && !reading {
        c.caption(if typed("cerca").is_empty() {
            tr!("Nessuna newsletter in arrivo.")
        } else {
            tr!("Nessun mittente con questo nome.")
        });
    }
    let danger = a.f.global::<C>().get_danger();
    for x in l.into_iter().take(300) {
        let (mailbox, addr) = (text_of(&x, "accountId").to_string(), text_of(&x, "address").to_string());
        let who = Person { name: text_of(&x, "name").into(), address: addr.clone(), photo: None };
        let last = moment(text_of(&x, "last"));
        let mut hint = if who.name.trim().is_empty() { String::new() } else { format!("{addr}\n") };
        hint += &if int_of(&x, "count") == 1 {
            tr!("Una mail · {0}", last)
        } else {
            tr!("{0} mail · ultima {1}", number(int_of(&x, "count")), last)
        };
        if has_many_mailboxes(a) {
            hint += &format!(" · {}", mailbox_name(a, &mailbox))
        }
        let again = still_typing(&x);
        if again {
            hint +=
                &format!("\n{}", tr!("Scrive ancora, dopo la richiesta del {0}", moment(text_of(&x, "unsubscribedAt"))))
        }
        let mut r = Entry::of(who.view()).hint(hint).tint(if again { danger } else { themes::tint_of(&addr) });
        {
            let (mailbox, addr) = (mailbox.clone(), addr.clone());
            r = r.tap(move |a| search(a, &mailbox, &format!("da:{addr}"), "INBOX"));
        }
        let u = x["unsubscribe"].clone();
        if u.is_null() {
            r = r.value(tr!("Non lo permette"))
        } else if u["kind"] == "pagina" {
            let url = text_of(&u, "url").to_string();
            r = r.with("", tr!("Sul sito"), move |_| crate::file::outside(&url))
        } else if u["kind"] == "mail" {
            let m = text_of(&u, "mailto").to_string();
            r = r.with("", tr!("Disiscriviti"), move |a| {
                close(a);
                crate::composer::to_whom(a, &m)
            })
        } else {
            let (m, host, who) = (x["message"].clone(), text_of(&u, "host").to_string(), who.view().to_string());
            r = r.with("", tr!("Disiscriviti"), move |a| {
                let m = m.clone();
                a.ask(
                    &tr!("Disiscriviti"),
                    &tr!("Chiedere a {0} di non mandarti più i messaggi di {1}? Chi li manda saprà che l’indirizzo è in uso. Se è spam, meglio di no.", host, who),
                    &tr!("Disiscriviti"),
                    false,
                    move |a| {
                        sheet::submit(a, "POST", "api/message/unsubscribe".into(), m, subscriptions, |a, _| {
                            a.say(&tr!("Richiesta accettata. Può servire qualche giorno perché smettano."));
                            read_subscriptions(a)
                        })
                    },
                )
            })
        }
        {
            let (addr, view) = (addr.clone(), who.view().to_string());
            r = r.with("i_group", tr!("Non è una newsletter"), move |a| {
                let i = addr.clone();
                a.ask(
                    &tr!("Non è una newsletter"),
                    &format!("{view}\n{}", tr!("Vale per tutte le mail di questo mittente")),
                    &tr!("Non è una newsletter"),
                    false,
                    move |a| {
                        sheet::submit(
                            a,
                            "POST",
                            "api/categories".into(),
                            json!({"address": i, "category": "notification"}),
                            subscriptions,
                            |a, _| {
                                a.say(&tr!("Fatto: vale anche per i prossimi messaggi."));
                                a.refresh();
                                read_subscriptions(a)
                            },
                        )
                    },
                )
            });
        }
        let is_complete = mailboxes.iter().any(|m| m["accountId"] == mailbox && m["complete"] == true);
        if is_complete {
            let (x, view) = (x.clone(), who.view().to_string());
            r = r.with("i_delete", tr!("Tutte le sue mail nel cestino"), move |a| {
                let q = int_of(&x, "count");
                let mut t = if q == 1 {
                    tr!("Spostare nel cestino l’unica mail di {0}?", view)
                } else {
                    tr!("Spostare nel cestino tutte le {0} mail di {1}?", number(q), view)
                };
                if !x["unsubscribe"].is_null() && x["unsubscribedAt"].is_null() {
                    t += " ";
                    t += &tr!("Non ti disiscrive: se vuoi anche quello, fallo prima.")
                }
                let body = json!({"accountId": x["accountId"], "address": x["address"]});
                a.ask(&tr!("Tutte le sue mail nel cestino"), &t, &tr!("Sposta nel cestino"), true, move |a| {
                    empty_in_steps(a, body)
                });
            })
        }
        c.entry(r);
    }
    c.show(a, "iscrizioni");
}
/// The server moves some at a time: until none are left.
fn empty_in_steps(a: &Rc<App>, body: Value) {
    if sheet::busy() {
        return;
    }
    sheet::set_typed("occupata", "1");
    subscriptions(a);
    let api = a.api.clone();
    a.run(
        async move {
            let (mut undo, mut move_steps) = (vec![], 0);
            loop {
                let r = api.submit("POST", "api/subscriptions/trash", body.clone()).await?;
                undo.extend(list(&r["undo"]));
                move_steps += int_of(&r, "moved");
                if int_of(&r, "moved") == 0 || int_of(&r, "remaining") == 0 {
                    break;
                }
            }
            Ok((undo, move_steps))
        },
        |a, r| {
            sheet::clear("occupata");
            match r {
                Ok((undo, m)) => {
                    if m > 0 {
                        a.done_with_undo(
                            &if m == 1 { tr!("Una mail nel cestino") } else { tr!("{0} mail nel cestino", number(m)) },
                            undo,
                        )
                    }
                }
                Err(e) => a.mistake(&e),
            }
            a.refresh();
            if is_open("iscrizioni") {
                subscriptions(a);
                read_subscriptions(a)
            }
        },
    );
}
/// Closes the page and shows the mail that answers.
fn search(a: &Rc<App>, mailbox: &str, t: &str, mail_folder: &str) {
    close(a);
    a.close_reading();
    a.f.set_search(t.into());
    a.go(Where { search: t.into(), ..Where::of(Some(mailbox), mail_folder) });
}

// ---- reading pixel ----

/// 0 all, 1 opened, 2 not opened.
fn choices(l: &[Value], filter: usize) -> Vec<Value> {
    l.iter().filter(|m| filter == 0 || (int_of(&m["reads"], "opens") > 0) == (filter == 1)).cloned().collect()
}
/// How many times and when.
pub fn openings(r: &Value, many_of: bool) -> String {
    let t = |k: &str| dates::instant(text_of(r, k)).map(dates::full).unwrap_or_default();
    if int_of(r, "opens") > 0 && r["first"].is_string() {
        let o = if many_of {
            tr!("Probabilmente letto da almeno un destinatario: {0}", t("first"))
        } else {
            tr!("Probabilmente letto: {0}", t("first"))
        };
        return if int_of(r, "opens") > 1 && r["last"].is_string() {
            format!("{o} · {}", tr!("{0} volte, l'ultima {1}", int_of(r, "opens"), t("last")))
        } else {
            o
        };
    }
    if r["auto"] == true {
        tr!("Scaricato in automatico da un programma: forse non è stato letto.")
    } else {
        tr!("Non risulta aperto. Se il destinatario blocca le immagini, non si può sapere.")
    }
}
fn pixel(a: &Rc<App>) {
    let d = fetched("tutte");
    let l = d.as_ref().map(|d| list(&d["messages"])).unwrap_or_default();
    let filter: usize = typed("quali").parse().unwrap_or(0);
    let e = typed("errore tutte");
    let mut c = Card::new(tr!("Pixel di lettura")).waiting(d.is_none() && e.is_empty());
    c.tab();
    c.caption(tr!("Le mail che hai inviato chiedendo di sapere se vengono aperte. È un’indicazione, non una prova: chi blocca le immagini non risulta, e certi programmi le scaricano da soli."));
    c.cards(
        [tr!("Tutte"), tr!("Aperte"), tr!("Non aperte")]
            .into_iter()
            .enumerate()
            .map(|(i, t)| if d.is_some() { format!("{t} {}", choices(&l, i).len()) } else { t })
            .collect(),
        filter,
        |a, n| {
            sheet::set_typed("quali", n.to_string());
            pixel(a)
        },
    );
    c.error(e);
    c.tab();
    let yes = choices(&l, filter);
    if d.is_some() && yes.is_empty() {
        c.caption(if l.is_empty() {
            tr!("Nessuna mail inviata con il pixel. Quando ne mandi una, Posta ti chiede se vuoi sapere quando viene aperta.")
        } else {
            tr!("Nessuna mail qui.")
        });
    }
    let (green, muted) = {
        let k = a.f.global::<C>();
        (k.get_success(), k.get_muted())
    };
    for m in yes.into_iter().take(300) {
        let r = &m["reads"];
        let opened = int_of(r, "opens") > 0;
        let to_whom = people(&m["to"]);
        let outcome = if opened {
            tr!("Probabilmente letta")
        } else if dates::instant(text_of(&m, "sentAt")).unwrap_or(0) > chrono::Local::now().timestamp_millis() {
            tr!("Deve partire")
        } else if r["auto"] == true {
            tr!("Scaricata in automatico, forse non letta")
        } else {
            tr!("Non risulta aperta")
        };
        let mut hint = vec![];
        if !to_whom.is_empty() {
            hint.push(tr!("A: {0}", to_whom.iter().map(|p| p.view()).collect::<Vec<_>>().join(", ")))
        }
        hint.push(moment(text_of(&m, "sentAt")));
        if has_many_mailboxes(a) {
            hint.push(mailbox_name(a, text_of(&m, "accountId")))
        }
        let mut hint = hint.join(" · ");
        if opened || r["auto"] == true {
            hint += "\n";
            hint += &openings(r, to_whom.len() > 1)
        }
        let heading = match m["subject"].as_str() {
            Some(t) if t.trim().is_empty() => tr!("(senza oggetto)"),
            Some(t) => t.into(),
            None => tr!("(non è più negli inviati)"),
        };
        let mut x = Entry::of(heading)
            .hint(hint)
            .value(outcome)
            .glyph(if opened { "i_eye" } else { "i_eye_off" })
            .tint(if opened { green } else { muted });
        if m["subject"].is_string() {
            let m = m.clone();
            x = x.tap(move |a| see_sent(a, &m))
        }
        let body = json!({"accountId": m["accountId"], "messageId": m["messageId"]});
        x = x.with("i_delete", tr!("Togli dalla lista"), move |a| {
            let body = body.clone();
            a.ask(
                &tr!("Non seguire più questa mail?"),
                &tr!("Non saprai più se viene aperta. La mail resta negli inviati."),
                &tr!("Togli dalla lista"),
                true,
                move |a| {
                    sheet::submit(a, "POST", "api/tracked/forget".into(), body, pixel, |a, _| {
                        sheet::ask(a, "api/tracked", "tutte", pixel)
                    })
                },
            )
        });
        c.entry(x);
    }
    c.show(a, "pixel");
}

/// That very message in Sent. Its subject is only searched for with an older server, or when the mailbox doesn't find it.
fn see_sent(a: &Rc<App>, m: &Value) {
    let (k, o) = (text_of(m, "accountId").to_string(), text_of(m, "subject").to_string());
    let (api, path) = (a.api.clone(), where_sent(&k, text_of(m, "messageId")));
    a.run(async move { api.load(&path).await }, move |a, r| {
        match r.ok().and_then(|v| v["url"].as_str().map(String::from)) {
            Some(u) => a.open_notice(&u),
            None => {
                let f =
                    a.p.borrow()
                        .mailboxes
                        .iter()
                        .find(|c| c.id == k)
                        .and_then(|c| c.for_usage("sent"))
                        .map(|f| f.path.clone());
                if let Some(f) = f {
                    search(a, &k, &o, &f)
                }
            }
        }
    });
}
fn where_sent(mailbox: &str, id: &str) -> String {
    let q = reqwest::Url::parse_with_params("https://x", [("accountId", mailbox), ("messageId", id)])
        .ok()
        .and_then(|u| u.query().map(String::from));
    format!("api/tracked/open?{}", q.unwrap_or_default())
}

// ---- outgoing mail ----

fn read_outbox(a: &Rc<App>) {
    let api = a.api.clone();
    a.run(async move { api.load("api/outbox").await }, |a, r| {
        if let Ok(v) = r {
            let change = a.p.borrow().outbox != list(&v);
            if change {
                a.p.borrow_mut().outbox = list(&v);
                a.folders()
            }
            if is_open("uscita") && !sheet::busy() && fetched("uscita").as_ref() != Some(&v) {
                sheet::put("uscita", v);
                outbox(a)
            }
        }
    });
}
/// Its state changes by itself: while one looks, it's kept up to date.
fn refresh_while_open(_: &Rc<App>) {
    slint::Timer::single_shot(Duration::from_secs(5), || {
        crate::app::then(|a| {
            if is_open("uscita") {
                read_outbox(a);
                refresh_while_open(a)
            }
        })
    })
}
fn describe(x: &Value) -> String {
    let t = dates::instant(text_of(x, "sendAt")).map(dates::when_due).unwrap_or_default();
    match text_of(x, "state") {
        "failed" => x["error"].as_str().map_or_else(|| tr!("Non è partito"), Into::into),
        "sending" => tr!("Sta partendo…"),
        "saving" => tr!("Partito. Salvo la copia in Inviati…"),
        "sent" => tr!("Partito. Manca la copia in Inviati: riprovo {0}", t),
        _ => {
            if int_of(x, "attempts") > 0 {
                tr!("Riprovo {0}", t)
            } else {
                tr!("Parte {0}", t)
            }
        }
    }
}
fn outbox(a: &Rc<App>) {
    let l = list(&fetched("uscita").unwrap_or_default());
    let mut c = Card::new(tr!("Posta in uscita"));
    if l.is_empty() {
        c.caption(tr!("Niente in attesa: tutto è partito."));
    }
    for x in l {
        let (id, status) = (crate::api::escape(text_of(&x, "id")), text_of(&x, "state").to_string());
        let departed = status == "sent" || status == "saving";
        let who = people(&x["to"]).iter().map(|p| p.view().to_string()).collect::<Vec<_>>().join(", ");
        let what = if text_of(&x, "subject").trim().is_empty() {
            tr!("(senza oggetto)")
        } else {
            text_of(&x, "subject").into()
        };
        let mut hint = vec![
            tr!("A {0}", if who.is_empty() { tr!("(solo destinatari nascosti)") } else { who }),
            mailbox_name(a, text_of(&x, "accountId")),
        ];
        if let Some(t) = x["assistant"].as_str() {
            hint.push(tr!("scritto da “{0}”", t))
        }
        c.tab();
        c.heading(&what).caption(hint.join(" · "));
        if status == "failed" {
            c.error(describe(&x));
        } else {
            c.caption(describe(&x));
            if let Some(e) = x["error"].as_str() {
                c.error(e);
            }
        }
        if status == "sending" || status == "saving" {
            continue;
        }
        let after = |a: &Rc<App>, _: Value| read_outbox(a);
        {
            let id = id.clone();
            c.icon_button(
                "tasto",
                "i_send",
                if departed {
                    tr!("Riprova la copia")
                } else if status == "failed" {
                    tr!("Riprova")
                } else {
                    tr!("Invia ora")
                },
                move |a| sheet::submit(a, "POST", format!("api/outbox/{id}/send-now"), Value::Null, outbox, after),
            );
        }
        if !departed {
            let id = id.clone();
            c.icon_button("tasto2", "i_write", tr!("Ferma e modifica"), move |a| {
                sheet::submit(a, "POST", format!("api/outbox/{id}/cancel"), Value::Null, outbox, |a, v| {
                    match serde_json::from_value(v["draft"].clone()) {
                        Ok(r) => {
                            close(a);
                            a.folders();
                            crate::composer::draft(a, &r)
                        }
                        Err(_) => {
                            a.say(&tr!("Invio annullato: il messaggio è in Bozze."));
                            read_outbox(a)
                        }
                    }
                })
            });
        }
        let label = if departed { tr!("Rinuncia alla copia") } else { tr!("Elimina") };
        c.icon_button("rosso", "i_delete", &label.clone(), move |a| {
            let id = id.clone();
            a.ask(
                &label,
                &if departed {
                    tr!("“{0}” è già partito. Rinunciare alla copia in Inviati?", what)
                } else {
                    tr!("Eliminare “{0}” senza inviarlo?", what)
                },
                &label,
                true,
                move |a| sheet::submit(a, "DELETE", format!("api/outbox/{id}"), Value::Null, outbox, after),
            )
        });
    }
    c.show(a, "uscita");
}

/// For the pictures taken by the pipeline.
#[cfg(debug_assertions)]
pub fn try_out(a: &Rc<App>, command: &str, arg: &str) {
    match command {
        "utenti" => crate::users::try_out(a, arg),
        // The row of the list of tracked messages, counted from the top.
        "pixel-apri" => {
            if let Some(m) =
                sheet::fetched("tutte").and_then(|d| list(&d["messages"]).into_iter().nth(arg.parse().unwrap_or(0)))
            {
                see_sent(a, &m)
            }
        }
        "tocca" => {
            sheet::tap(a, arg.split(' ').next().unwrap_or(""), arg.split(' ').nth(1).unwrap_or(""), (300.0, 200.0))
        }
        x => eprintln!("passo sconosciuto: {x}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numbers() {
        assert_eq!((number(7).as_str(), number(1234).as_str(), number(1234567).as_str()), ("7", "1.234", "1.234.567"))
    }
    #[test]
    fn the_very_message() {
        assert_eq!(where_sent("c1", "<a+b&c@x>"), "api/tracked/open?accountId=c1&messageId=%3Ca%2Bb%26c%40x%3E")
    }
    #[test]
    fn who_writes() {
        let v = json!({
            "senders": [
                {"address": "a@example.com", "name": "Ada", "last": "2026-03-01T00:00:00Z"},
                {
                    "address": "b@example.org",
                    "name": "Bottega",
                    "last": "2026-03-05T00:00:00Z",
                    "unsubscribedAt": "2026-03-01T00:00:00Z",
                },
                {
                    "address": "c@example.org",
                    "name": "",
                    "last": "2026-03-02T00:00:00Z",
                    "unsubscribedAt": "2026-03-01T00:00:00Z",
                },
            ],
        });
        let names = |l: Vec<Value>| l.iter().map(|x| text_of(x, "address")[..1].to_string()).collect::<String>();
        assert_eq!(
            (
                names(senders(&v, "", false)),
                names(senders(&v, "", true)),
                names(senders(&v, " BOTT", false)),
                names(senders(&v, "example.org", false))
            ),
            ("ab".into(), "ba".into(), "b".into(), "b".into())
        );
        assert_eq!(senders(&v, "", false).iter().map(still_typing).collect::<Vec<_>>(), [false, true]);
    }
    #[test]
    fn open_and_not() {
        let l = [json!({"reads": {"opens": 2}}), json!({"reads": {"opens": 0, "auto": true}}), json!({})];
        assert_eq!((choices(&l, 0).len(), choices(&l, 1).len(), choices(&l, 2).len()), (3, 1, 2));
        let r = json!({"opens": 2, "first": "2026-03-01T08:00:00Z", "last": "2026-03-02T08:00:00Z"});
        assert!(
            openings(&r, false).starts_with("Probabilmente letto: ")
                && openings(&r, true).contains("almeno")
                && openings(&r, false).contains("2 volte")
                && openings(&l[1]["reads"], false).starts_with("Scaricato")
        );
    }
    #[test]
    fn outgoing() {
        assert_eq!(describe(&json!({"state": "failed", "error": "Rifiutato"})), "Rifiutato");
        assert!(
            describe(&json!({"state": "queued", "attempts": 1, "sendAt": "2026-03-01T00:00:00Z"}))
                .starts_with("Riprovo")
        );
    }
}
