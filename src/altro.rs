//! The pages reached from the menu on the left: subscriptions, reading pixel, outgoing mail. The others have a file of their own.
use crate::{C, app::App, conversazioni::Persona, foglio::{self, Carta, Voce, apri as pagina, dato, lista, n, qui, s, v}, stato::Dove, temi, tempo};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::{rc::Rc, time::Duration};

pub fn apri(a: &Rc<App>, quale: &str) {
    if a.f.get_schermata() != "posta" { return }
    if quale != "calendario" { crate::calendario::via() }
    match quale {
        "calendario" => crate::calendario::apri(a),
        "caselle" => crate::caselle::apri(a),
        "iscrizioni" => { pagina(a, "iscrizioni"); iscrizioni(a); leggi_iscrizioni(a) }
        "pixel" => { pagina(a, "pixel"); foglio::scrivi("quali", "0"); pixel(a); foglio::chiedi(a, "api/tracked", "tutte", pixel) }
        "uscita" => { pagina(a, "uscita"); foglio::metti("uscita", a.p.borrow().uscita.clone().into()); uscita(a); leggi_uscita(a); batti(a) }
        "impostazioni" => crate::impostazioni::apri(a, ""),
        q => if let Some(t) = q.strip_prefix("impostazioni ") { crate::impostazioni::apri(a, t) },
    }
}
/// The language changed: the page on the screen starts again, unless something is being typed there.
pub fn rileggi(a: &Rc<App>) {
    let n = foglio::nome(a);
    match n.split_once('/') { Some(("impostazioni", k)) => crate::impostazioni::apri(a, k), None if ["calendario", "caselle", "iscrizioni", "pixel", "uscita"].contains(&n.as_str()) => apri(a, &n), _ => {} }
}
pub fn chiudi(a: &Rc<App>) { crate::calendario::via(); foglio::chiudi(a) }
/// "it" 1234 -> "1.234".
pub fn numero(x: i64) -> String {
    let t = x.to_string();
    let punto = if crate::lingua::adesso() == "en" { ',' } else { '.' };
    let mut o = String::new();
    for (i, c) in t.chars().enumerate() { if i > 0 && (t.len() - i) % 3 == 0 { o.push(punto) } o.push(c) }
    o
}
pub fn nome_casella(a: &App, id: &str) -> String { a.p.borrow().caselle.iter().find(|c| c.id == id).map_or_else(|| tr!("Casella"), |c| c.vista().into()) }
fn molte(a: &App) -> bool { a.p.borrow().caselle.len() > 1 }
fn quando(t: &str) -> String { tempo::istante(t).map(|t| tempo::breve(t, chrono::Local::now())).unwrap_or_default() }
pub fn persone(v: &Value) -> Vec<Persona> { serde_json::from_value(v.clone()).unwrap_or_default() }

// ---- subscriptions ----

/// While the server is still going through the mail, one looks again.
fn leggi_iscrizioni(a: &Rc<App>) {
    let api = a.api.clone();
    a.fai(async move { api.leggi("api/subscriptions").await }, |a, r| {
        if !qui("iscrizioni") { return }
        match r {
            Ok(v) => {
                let ancora = lista(&v["mailboxes"]).iter().any(|m| m["scanning"] == true);
                foglio::togli("errore"); foglio::metti("iscrizioni", v);
                if ancora { slint::Timer::single_shot(Duration::from_secs(1), || crate::app::poi(|a| if qui("iscrizioni") { leggi_iscrizioni(a) })) }
            }
            Err(e) => foglio::scrivi("errore", e.spiega()),
        }
        iscrizioni(a);
    });
}
const GIORNI_3: i64 = 3 * 86_400_000;
/// Whoever sends has a few days to stop; if they still write after that, one can ask again.
fn scrive_ancora(x: &Value) -> bool { tempo::istante(s(x, "unsubscribedAt")).is_some_and(|c| tempo::istante(s(x, "last")).unwrap_or(0) - c > GIORNI_3) }
fn mittenti(v: &Value, filtro: &str, recenti: bool) -> Vec<Value> {
    let f = filtro.trim().to_lowercase();
    let mut l: Vec<Value> = lista(&v["senders"]).into_iter().filter(|x| f.is_empty() || s(x, "address").to_lowercase().contains(&f) || s(x, "name").to_lowercase().contains(&f)).collect();
    if recenti { l.sort_by_key(|x| std::cmp::Reverse(tempo::istante(s(x, "last")).unwrap_or(0))) }
    l
}
fn iscrizioni(a: &Rc<App>) {
    let d = dato("iscrizioni");
    let v0 = d.clone().unwrap_or_default();
    let caselle = lista(&v0["mailboxes"]);
    let lette: Vec<&Value> = caselle.iter().filter(|m| m["scanning"] == true && m["complete"] != true).collect();
    let leggo = !lette.is_empty() || d.is_none() && !foglio::c_e("errore");
    let mut c = Carta::nuova(tr!("Iscrizioni")).attesa(leggo);
    let recenti = v("recenti") == "1";
    c.scheda();
    c.testo(tr!("Newsletter e liste nella posta in arrivo di chi ti ha scritto negli ultimi 3 mesi. Il cestino prende solo quelle: ordini, ricevute e altre mail dello stesso mittente restano, se non sono state mandate come lista."));
    c.schede(vec![tr!("Scrivono di più"), tr!("Più recenti")], recenti as usize, |a, n| { foglio::scrivi("recenti", n.to_string()); iscrizioni(a) });
    c.campo_invio("cerca", "", tr!("Cerca un mittente"), "", iscrizioni);
    if leggo { let t: i64 = lette.iter().map(|m| n(m, "total")).sum(); c.testo(if t > 0 { tr!("Leggo la posta in arrivo: {0} di {1}…", numero(lette.iter().map(|m| n(m, "scanned")).sum()), numero(t)) } else { tr!("Leggo la posta in arrivo…") }); }
    c.sbagli();
    for m in &caselle {
        if let Some(e) = m["error"].as_str() { c.errore(format!("{}: {e}", nome_casella(a, s(m, "accountId")))); }
        else if m["limited"] == true { c.testo(tr!("{0}: guardati solo i {1} messaggi più recenti.", nome_casella(a, s(m, "accountId")), numero(n(m, "total")))); }
    }
    let l = mittenti(&v0, &v("cerca"), recenti);
    c.scheda();
    if l.is_empty() && !leggo { c.testo(if v("cerca").is_empty() { tr!("Nessuna newsletter in arrivo.") } else { tr!("Nessun mittente con questo nome.") }); }
    let pericolo = a.f.global::<C>().get_pericolo();
    for x in l.into_iter().take(300) {
        let (casella, indirizzo) = (s(&x, "accountId").to_string(), s(&x, "address").to_string());
        let chi = Persona { name: s(&x, "name").into(), address: indirizzo.clone(), photo: None };
        let ultima = quando(s(&x, "last"));
        let mut nota = if chi.name.trim().is_empty() { String::new() } else { format!("{indirizzo}\n") };
        nota += &if n(&x, "count") == 1 { tr!("Una mail · {0}", ultima) } else { tr!("{0} mail · ultima {1}", numero(n(&x, "count")), ultima) };
        if molte(a) { nota += &format!(" · {}", nome_casella(a, &casella)) }
        let (chiesto, ancora) = (x["unsubscribedAt"].is_string(), scrive_ancora(&x));
        if ancora { nota += &format!("\n{}", tr!("Scrive ancora, dopo la richiesta del {0}", quando(s(&x, "unsubscribedAt")))) }
        let mut r = Voce::di(chi.vista()).nota(nota).tinta(if ancora { pericolo } else { temi::tinta_di(&indirizzo) });
        { let (casella, indirizzo) = (casella.clone(), indirizzo.clone()); r = r.tocco(move |a| cerca(a, &casella, &format!("da:{indirizzo}"), "INBOX")); }
        let u = x["unsubscribe"].clone();
        if chiesto && !ancora { r = r.valore(tr!("Disiscritto")) }
        else if u.is_null() { r = r.valore(tr!("Non lo permette")) }
        else if u["kind"] == "pagina" { let url = s(&u, "url").to_string(); r = r.con("", tr!("Sul sito"), move |_| crate::file::fuori(&url)) }
        else if u["kind"] == "mail" { let m = s(&u, "mailto").to_string(); r = r.con("", tr!("Disiscriviti"), move |a| { chiudi(a); crate::scrivi::a_chi(a, &m) }) }
        else { let (m, host, chi) = (x["message"].clone(), s(&u, "host").to_string(), chi.vista().to_string()); r = r.con("", tr!("Disiscriviti"), move |a| { let m = m.clone(); a.chiedi(&tr!("Disiscriviti"), &tr!("Chiedere a {0} di non mandarti più i messaggi di {1}? Chi li manda saprà che l’indirizzo è in uso. Se è spam, meglio di no.", host, chi), &tr!("Disiscriviti"), false, move |a| foglio::manda(a, "POST", "api/message/unsubscribe".into(), m, iscrizioni, |a, _| { a.di(&tr!("Richiesta accettata. Può servire qualche giorno perché smettano.")); leggi_iscrizioni(a) })) }) }
        { let (indirizzo, vista) = (indirizzo.clone(), chi.vista().to_string());
          r = r.con("i_gruppo", tr!("Non è una newsletter"), move |a| { let i = indirizzo.clone(); a.chiedi(&tr!("Non è una newsletter"), &format!("{vista}\n{}", tr!("Vale per tutte le mail di questo mittente")), &tr!("Non è una newsletter"), false, move |a| foglio::manda(a, "POST", "api/categories".into(), json!({"address": i, "category": "notification"}), iscrizioni, |a, _| { a.di(&tr!("Fatto: vale anche per i prossimi messaggi.")); a.rinfresca(); leggi_iscrizioni(a) })) }); }
        let intera = caselle.iter().any(|m| m["accountId"] == casella && m["complete"] == true);
        if intera { let (x, vista) = (x.clone(), chi.vista().to_string()); r = r.con("i_elimina", tr!("Tutte le sue mail nel cestino"), move |a| {
            let q = n(&x, "count");
            let mut t = if q == 1 { tr!("Spostare nel cestino l’unica mail di {0}?", vista) } else { tr!("Spostare nel cestino tutte le {0} mail di {1}?", numero(q), vista) };
            if !x["unsubscribe"].is_null() && x["unsubscribedAt"].is_null() { t += " "; t += &tr!("Non ti disiscrive: se vuoi anche quello, fallo prima.") }
            let corpo = json!({"accountId": x["accountId"], "address": x["address"]});
            a.chiedi(&tr!("Tutte le sue mail nel cestino"), &t, &tr!("Sposta nel cestino"), true, move |a| cestina(a, corpo));
        }) }
        c.voce(r);
    }
    c.mostra(a, "iscrizioni");
}
/// The server moves some at a time: until none are left.
fn cestina(a: &Rc<App>, corpo: Value) {
    if foglio::occupata() { return }
    foglio::scrivi("occupata", "1"); iscrizioni(a);
    let api = a.api.clone();
    a.fai(async move {
        let (mut undo, mut mosse) = (vec![], 0);
        loop { let r = api.manda("POST", "api/subscriptions/trash", corpo.clone()).await?; undo.extend(lista(&r["undo"])); mosse += n(&r, "moved"); if n(&r, "moved") == 0 || n(&r, "remaining") == 0 { break } }
        Ok((undo, mosse))
    }, |a, r| {
        foglio::togli("occupata");
        match r { Ok((undo, m)) => if m > 0 { a.fatto_con_ritorno(&if m == 1 { tr!("Una mail nel cestino") } else { tr!("{0} mail nel cestino", numero(m)) }, undo) }, Err(e) => a.sbaglio(&e) }
        a.rinfresca();
        if qui("iscrizioni") { iscrizioni(a); leggi_iscrizioni(a) }
    });
}
/// Closes the page and shows the mail that answers.
fn cerca(a: &Rc<App>, casella: &str, t: &str, cartella: &str) {
    chiudi(a); a.chiudi_lettura();
    a.f.set_cerca(t.into());
    a.vai(Dove { cerca: t.into(), ..Dove::di(Some(casella), cartella) });
}

// ---- reading pixel ----

/// 0 all, 1 opened, 2 not opened.
fn scelte(l: &[Value], quali: usize) -> Vec<Value> { l.iter().filter(|m| quali == 0 || (n(&m["reads"], "opens") > 0) == (quali == 1)).cloned().collect() }
/// How many times and when.
pub fn aperture(r: &Value, molti: bool) -> String {
    let t = |k: &str| tempo::istante(s(r, k)).map(tempo::intera).unwrap_or_default();
    if n(r, "opens") > 0 && r["first"].is_string() {
        let o = if molti { tr!("Aperto da almeno un destinatario: {0}", t("first")) } else { tr!("Aperto: {0}", t("first")) };
        return if n(r, "opens") > 1 && r["last"].is_string() { format!("{o} · {}", tr!("{0} volte, l'ultima {1}", n(r, "opens"), t("last"))) } else { o };
    }
    if r["auto"] == true { tr!("Forse aperto: il programma del destinatario scarica le immagini da solo, quindi non si può dire.") } else { tr!("Non risulta aperto. Se il destinatario blocca le immagini, non si può sapere.") }
}
fn pixel(a: &Rc<App>) {
    let d = dato("tutte");
    let l = d.as_ref().map(|d| lista(&d["messages"])).unwrap_or_default();
    let quali: usize = v("quali").parse().unwrap_or(0);
    let e = v("errore tutte");
    let mut c = Carta::nuova(tr!("Pixel di lettura")).attesa(d.is_none() && e.is_empty());
    c.scheda();
    c.testo(tr!("Le mail che hai inviato chiedendo di sapere se vengono aperte. È un’indicazione, non una prova: chi blocca le immagini non risulta, e certi programmi le scaricano da soli."));
    c.schede([tr!("Tutte"), tr!("Aperte"), tr!("Non aperte")].into_iter().enumerate().map(|(i, t)| if d.is_some() { format!("{t} {}", scelte(&l, i).len()) } else { t }).collect(), quali, |a, n| { foglio::scrivi("quali", n.to_string()); pixel(a) });
    c.errore(e);
    c.scheda();
    let si = scelte(&l, quali);
    if d.is_some() && si.is_empty() { c.testo(if l.is_empty() { tr!("Nessuna mail inviata con il pixel. Quando ne mandi una, Posta ti chiede se vuoi sapere quando viene aperta.") } else { tr!("Nessuna mail qui.") }); }
    let (verde, tenue) = { let k = a.f.global::<C>(); (k.get_successo(), k.get_tenue()) };
    for m in si.into_iter().take(300) {
        let r = &m["reads"];
        let aperta = n(r, "opens") > 0;
        let a_chi = persone(&m["to"]);
        let esito = if aperta { tr!("Aperta") } else if tempo::istante(s(&m, "sentAt")).unwrap_or(0) > chrono::Local::now().timestamp_millis() { tr!("Deve partire") } else if r["auto"] == true { tr!("Forse aperta") } else { tr!("Non aperta") };
        let mut nota = vec![];
        if !a_chi.is_empty() { nota.push(tr!("A: {0}", a_chi.iter().map(|p| p.vista()).collect::<Vec<_>>().join(", "))) }
        nota.push(quando(s(&m, "sentAt")));
        if molte(a) { nota.push(nome_casella(a, s(&m, "accountId"))) }
        let mut nota = nota.join(" · ");
        if aperta || r["auto"] == true { nota += "\n"; nota += &aperture(r, a_chi.len() > 1) }
        let titolo = match m["subject"].as_str() { Some(t) if t.trim().is_empty() => tr!("(senza oggetto)"), Some(t) => t.into(), None => tr!("(non è più negli inviati)") };
        let mut x = Voce::di(titolo).nota(nota).valore(esito).icona(if aperta { "i_occhio" } else { "i_occhio_no" }).tinta(if aperta { verde } else { tenue });
        if let Some(o) = m["subject"].as_str() { let (o, k) = (o.to_string(), s(&m, "accountId").to_string()); x = x.tocco(move |a| { let f = a.p.borrow().caselle.iter().find(|c| c.id == k).and_then(|c| c.per_uso("sent")).map(|f| f.path.clone()); if let Some(f) = f { cerca(a, &k, &o, &f) } }) }
        let corpo = json!({"accountId": m["accountId"], "messageId": m["messageId"]});
        x = x.con("i_elimina", tr!("Togli dalla lista"), move |a| { let corpo = corpo.clone(); a.chiedi(&tr!("Non seguire più questa mail?"), &tr!("Non saprai più se viene aperta. La mail resta negli inviati."), &tr!("Togli dalla lista"), true, move |a| foglio::manda(a, "POST", "api/tracked/forget".into(), corpo, pixel, |a, _| foglio::chiedi(a, "api/tracked", "tutte", pixel))) });
        c.voce(x);
    }
    c.mostra(a, "pixel");
}

// ---- outgoing mail ----

fn leggi_uscita(a: &Rc<App>) {
    let api = a.api.clone();
    a.fai(async move { api.leggi("api/outbox").await }, |a, r| if let Ok(v) = r {
        let cambia = a.p.borrow().uscita != lista(&v);
        if cambia { a.p.borrow_mut().uscita = lista(&v); a.cartelle() }
        if qui("uscita") && !foglio::occupata() && dato("uscita").as_ref() != Some(&v) { foglio::metti("uscita", v); uscita(a) }
    });
}
/// Its state changes by itself: while one looks, it's kept up to date.
fn batti(_: &Rc<App>) { slint::Timer::single_shot(Duration::from_secs(5), || crate::app::poi(|a| if qui("uscita") { leggi_uscita(a); batti(a) })) }
fn detto(x: &Value) -> String {
    let t = tempo::istante(s(x, "sendAt")).map(tempo::torna).unwrap_or_default();
    match s(x, "state") {
        "failed" => x["error"].as_str().map_or_else(|| tr!("Non è partito"), Into::into), "sending" => tr!("Sta partendo…"), "saving" => tr!("Partito. Salvo la copia in Inviati…"), "sent" => tr!("Partito. Manca la copia in Inviati: riprovo {0}", t),
        _ => if n(x, "attempts") > 0 { tr!("Riprovo {0}", t) } else { tr!("Parte {0}", t) },
    }
}
fn uscita(a: &Rc<App>) {
    let l = lista(&dato("uscita").unwrap_or_default());
    let mut c = Carta::nuova(tr!("Posta in uscita"));
    if l.is_empty() { c.testo(tr!("Niente in attesa: tutto è partito.")); }
    for x in l {
        let (id, stato) = (crate::api::q(s(&x, "id")), s(&x, "state").to_string());
        let partito = stato == "sent" || stato == "saving";
        let chi = persone(&x["to"]).iter().map(|p| p.vista().to_string()).collect::<Vec<_>>().join(", ");
        let che = if s(&x, "subject").trim().is_empty() { tr!("(senza oggetto)") } else { s(&x, "subject").into() };
        let mut nota = vec![tr!("A {0}", if chi.is_empty() { tr!("(solo destinatari nascosti)") } else { chi }), nome_casella(a, s(&x, "accountId"))];
        if let Some(t) = x["assistant"].as_str() { nota.push(tr!("scritto da “{0}”", t)) }
        c.scheda();
        c.titolo(&che).testo(nota.join(" · "));
        if stato == "failed" { c.errore(detto(&x)); } else { c.testo(detto(&x)); if let Some(e) = x["error"].as_str() { c.errore(e); } }
        if stato == "sending" || stato == "saving" { continue }
        let dopo = |a: &Rc<App>, _: Value| leggi_uscita(a);
        { let id = id.clone(); c.tasto("tasto", "i_invia", if partito { tr!("Riprova la copia") } else if stato == "failed" { tr!("Riprova") } else { tr!("Invia ora") }, move |a| foglio::manda(a, "POST", format!("api/outbox/{id}/send-now"), Value::Null, uscita, dopo)); }
        if !partito { let id = id.clone(); c.tasto("tasto2", "i_scrivi", tr!("Ferma e modifica"), move |a| foglio::manda(a, "POST", format!("api/outbox/{id}/cancel"), Value::Null, uscita, |a, v| match serde_json::from_value(v["draft"].clone()) { Ok(r) => { chiudi(a); a.cartelle(); crate::scrivi::bozza(a, &r) } Err(_) => { a.di(&tr!("Invio annullato: il messaggio è in Bozze.")); leggi_uscita(a) } })); }
        let nome = if partito { tr!("Rinuncia alla copia") } else { tr!("Elimina") };
        c.tasto("rosso", "i_elimina", &nome.clone(), move |a| {
            let id = id.clone();
            a.chiedi(&nome, &if partito { tr!("“{0}” è già partito. Rinunciare alla copia in Inviati?", che) } else { tr!("Eliminare “{0}” senza inviarlo?", che) }, &nome, true, move |a| foglio::manda(a, "DELETE", format!("api/outbox/{id}"), Value::Null, uscita, dopo))
        });
    }
    c.mostra(a, "uscita");
}

/// For the pictures taken by the pipeline.
#[cfg(debug_assertions)]
pub fn prova(a: &Rc<App>, comando: &str, arg: &str) { match comando { "tocca" => foglio::tocco(a, arg.split(' ').next().unwrap_or(""), arg.split(' ').nth(1).unwrap_or(""), (300.0, 200.0)), x => eprintln!("passo sconosciuto: {x}") } }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn numeri() { assert_eq!((numero(7).as_str(), numero(1234).as_str(), numero(1234567).as_str()), ("7", "1.234", "1.234.567")) }
    #[test]
    fn chi_scrive() {
        let v = json!({"senders": [{"address": "a@example.com", "name": "Ada", "last": "2026-03-01T00:00:00Z"}, {"address": "b@example.org", "name": "Bottega", "last": "2026-03-05T00:00:00Z", "unsubscribedAt": "2026-03-01T00:00:00Z"}, {"address": "c@example.org", "name": "", "last": "2026-03-02T00:00:00Z", "unsubscribedAt": "2026-03-01T00:00:00Z"}]});
        let nomi = |l: Vec<Value>| l.iter().map(|x| s(x, "address")[..1].to_string()).collect::<String>();
        assert_eq!((nomi(mittenti(&v, "", false)), nomi(mittenti(&v, "", true)), nomi(mittenti(&v, " BOTT", false)), nomi(mittenti(&v, "example.org", false))), ("abc".into(), "bca".into(), "b".into(), "bc".into()));
        assert_eq!(mittenti(&v, "", false).iter().map(scrive_ancora).collect::<Vec<_>>(), [false, true, false]);
    }
    #[test]
    fn aperte_e_no() {
        let l = [json!({"reads": {"opens": 2}}), json!({"reads": {"opens": 0, "auto": true}}), json!({})];
        assert_eq!((scelte(&l, 0).len(), scelte(&l, 1).len(), scelte(&l, 2).len()), (3, 1, 2));
        let r = json!({"opens": 2, "first": "2026-03-01T08:00:00Z", "last": "2026-03-02T08:00:00Z"});
        assert!(aperture(&r, false).starts_with("Aperto: ") && aperture(&r, true).contains("almeno") && aperture(&r, false).contains("2 volte") && aperture(&l[1]["reads"], false).starts_with("Forse"));
    }
    #[test]
    fn in_uscita() {
        assert_eq!(detto(&json!({"state": "failed", "error": "Rifiutato"})), "Rifiutato");
        assert!(detto(&json!({"state": "queued", "attempts": 1, "sendAt": "2026-03-01T00:00:00Z"})).starts_with("Riprovo"));
    }
}
