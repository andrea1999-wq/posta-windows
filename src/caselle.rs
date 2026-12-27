//! The connected mailboxes: adding, changing and removing them. The same steps as web/src/components/AccountsDialog.tsx.
use crate::{app::App, dal_sito, foglio::{self, Carta, Voce, c_e, dato, lista, metti, s, scrivi, togli, v}, fornitori::{self, Fornitore}, temi};
use serde_json::{Value, json};
use slint::Color;
use std::rc::Rc;

fn accessi(a: &App) -> Vec<String> { lista(&a.p.borrow().io["oauth"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect() }
pub fn apri(a: &Rc<App>) { foglio::apri(a, "caselle"); elenco(a); foglio::chiedi(a, "api/accounts", "caselle", elenco) }
fn elenco(a: &Rc<App>) {
    let l = dato("caselle");
    let mut c = Carta::nuova(tr!("Caselle")).attesa(l.is_none() && !c_e("errore caselle"));
    c.errore(v("errore caselle")); c.sbagli();
    let vuoto = l.as_ref().is_some_and(|l| lista(l).is_empty());
    if vuoto { c.scheda(); c.testo(tr!("Ancora nessuna casella.")); }
    c.scheda();
    for x in lista(&l.unwrap_or_default()) {
        let nome = if s(&x, "name").trim().is_empty() { s(&x, "email") } else { s(&x, "name") }.to_string();
        let id = s(&x, "id").to_string();
        let mut nota = vec![s(&x, "email").to_string(), s(&x["imap"], "host").to_string()]; nota.retain(|t| !t.is_empty());
        let r = Voce::di(&nome).nota(nota.join(" · ")).tinta(temi::da_testo(s(&x, "color")));
        c.voce(r.con("i_scrivi", tr!("Modifica"), move |a| cambia(a, x.clone())).con("i_elimina", tr!("Togli"), move |a| {
            let id = id.clone();
            // With mail still going out the server refuses, and says what to do.
            a.chiedi(&tr!("Togli"), &tr!("Togliere {0}? La posta sul server resta dov'è.", nome), &tr!("Togli"), true, move |a| foglio::manda(a, "DELETE", format!("api/accounts/{}", crate::api::q(&id)), Value::Null, elenco, |a, _| { a.cartelle(); foglio::chiedi(a, "api/accounts", "caselle", elenco) }));
        }));
    }
    c.scheda(); c.testo(tr!("Password e accessi restano cifrati sul server e non tornano mai al browser."));
    c.sotto("tasto", "i_piu", tr!("Aggiungi casella"), nuova);
    c.mostra(a, "caselle");
}
fn finito(a: &Rc<App>, avviso: Option<String>) { if let Some(t) = avviso { a.di(&t) } a.cartelle(); a.leggi(false, false); apri(a) }

// ---- the form ----
// "m" is what will be sent; what is typed joins it with `raccogli`. The rest says where one is.

fn m() -> Value { dato("m").unwrap_or_default() }
fn vecchia() -> bool { c_e("vecchia") }
fn servizio(a: &App) -> Option<Fornitore> { let id = v("servizio"); fornitori::tutti(&accessi(a)).into_iter().find(|f| f.id == id) }
fn server_vuoto(k: &str) -> Value { json!({"host": "", "port": if k == "imap" { 993 } else { 465 }, "tls": "tls", "user": "", "password": ""}) }
pub fn nuova(a: &Rc<App>) {
    let (d, usati) = { let p = a.p.borrow(); (p.io["accountDefaults"].clone(), p.caselle.iter().map(|c| c.color.clone()).collect::<Vec<_>>()) };
    let tinta = temi::TINTE.iter().map(|t| format!("#{:06x}", t.1)).find(|t| !usati.contains(t)).unwrap_or_else(|| "#0a64f0".into());
    foglio::apri(a, "casella");
    let server = |k: &str| { let mut x = if d[k].is_object() { d[k].clone() } else { server_vuoto(k) }; x["password"] = "".into(); x };
    metti("m", json!({"name": s(&d, "name"), "displayName": s(&d, "displayName"), "email": s(&d, "email"), "color": tinta, "appendSent": true, "imap": server("imap"), "smtp": server("smtp")}));
    indirizzo(a);
}
fn cambia(a: &Rc<App>, mut x: Value) {
    foglio::apri(a, "casella");
    for k in ["imap", "smtp"] { x[k]["password"] = "".into() }
    let f = fornitori::tutti(&accessi(a));
    let suo = fornitori::del_server(&f, s(&x["imap"], "host"));
    if let Some(f) = suo { scrivi("servizio", f.id) }
    let sito = x["oauth"].as_str().map(String::from);
    if sito.is_none() && suo.is_some_and(|f| f.imap.is_some()) { scrivi("con password", "1") }
    if let Some(t) = &sito { scrivi("sito0", t) }
    scrivi("vecchia", s(&x, "id")); scrivi("dettagli", "1");
    if suo.is_none() && sito.is_none() { scrivi("a mano", "1") }
    metti("m", x);
    accesso(a);
}
/// The new address takes the place of the old one where it was written by itself.
fn con_email(m: &mut Value, nuova: &str, vecchia: bool, f: Option<&Fornitore>) {
    let prima = s(m, "email").to_string();
    m["email"] = nuova.into();
    // In a mailbox already connected only the address shown changes, not the name one signs in with.
    if vecchia || nuova == prima { return }
    let sua = |x: &Value| x.as_str().is_none_or(|t| t.is_empty() || t == prima);
    if sua(&m["name"]) { m["name"] = nuova.into() }
    for k in ["imap", "smtp"] { if sua(&m[k]["user"]) { m[k]["user"] = nuova.into() } }
    if let Some(f) = f { fornitori::con_fornitore(m, f) }
}
/// What was typed goes into "m", and the fields start again from there.
fn raccogli(a: &App) -> Value {
    let mut x = m();
    let f = servizio(a).filter(|_| !c_e("a mano"));
    if c_e("email") { con_email(&mut x, v("email").trim(), vecchia(), f.as_ref()); togli("email") }
    if c_e("parola") {
        // Google shows it in groups of four letters: the spaces aren't part of it.
        let p = if f.as_ref().is_some_and(|f| f.id == "gmail") { v("parola").split_whitespace().collect() } else { v("parola") };
        x["imap"]["password"] = p.clone().into(); x["smtp"]["password"] = p.into(); togli("parola");
    }
    for k in ["displayName", "name"] { if c_e(k) { x[k] = v(k).into(); togli(k) } }
    for k in ["imap", "smtp"] { for c in ["host", "port", "user", "password"] {
        let id = format!("{k} {c}");
        if c_e(&id) { let t = v(&id); x[k][c] = if c == "port" { t.trim().parse::<u16>().unwrap_or(0).into() } else if c == "password" { t.into() } else { t.trim().into() }; togli(&id) }
    } }
    metti("m", x.clone());
    x
}
fn dati_sito(m: &Value) -> Value { json!({"email": s(m, "email").trim(), "displayName": m["displayName"], "color": m["color"]}) }
fn indirizzo(a: &Rc<App>) {
    let mut c = Carta::nuova(tr!("Nuova casella")).indietro(apri).attesa(c_e("cerco"));
    let acc = accessi(a);
    if !acc.is_empty() { c.scheda(); for chi in ["google", "microsoft"] { if acc.iter().any(|x| x == chi) && (!c_e("aspetto") || v("chi") == chi) { let e = json!({"email": "", "displayName": m()["displayName"], "color": m()["color"]}); if !c_e("chi") { scrivi("chi", chi) } c.titolo(dal_sito::nome(chi)); dal_sito::pulsante(&mut c, chi, dal_sito::Che::Posta, e, indirizzo, finito); } } }
    c.scheda();
    c.campo_invio("email", if acc.is_empty() { tr!("Scrivi il tuo indirizzo") } else { tr!("Oppure scrivi il tuo indirizzo") }, tr!("nome@example.com"), s(&m(), "email"), continua);
    c.testo(tr!("Il servizio lo riconosco io. Se il dominio è tuo cerco i server chiedendo solo del dominio, mai dell'indirizzo intero."));
    c.sbagli().tasto("tasto", "", if c_e("cerco") { tr!("Cerco…") } else { tr!("Continua") }, continua);
    c.scheda(); c.titolo(tr!("O scegli il servizio"));
    let l = fornitori::tutti(&acc);
    for f in l.iter().filter(|f| f.primo || c_e("tutti")) { let id = f.id; c.voce(Voce::di(&f.nome).icona(marca(id)).tocco(move |a| usa(a, id))); }
    if !c_e("tutti") { c.voce(Voce::di(tr!("Altri…")).icona("i_puntini").tocco(|a| { scrivi("tutti", "1"); indirizzo(a) })); }
    c.voce(Voce::di(tr!("Scrivo i server a mano")).icona("i_scrivi").tocco(mano));
    c.mostra(a, "casella");
}
fn marca(id: &str) -> &'static str { match id { "gmail" => "m_gmail", "outlook" => "m_outlook", "m365" => "m_microsoft", "icloud" => "m_icloud", "yahoo" => "m_yahoo", "libero" => "m_libero", "aruba" => "m_aruba", "infomaniak" => "m_infomaniak", "gmx" => "m_gmx", "webde" => "m_webde", "ovh" => "m_ovh", "aol" => "m_aol", "arubapec" => "m_arubapec", "fastmail" => "m_fastmail", "freenet" => "m_freenet", "ionos" | "ionosde" => "m_ionos", "mailbox" => "m_mailbox", "posteo" => "m_posteo", "proton" => "m_proton", "strato" => "m_strato", "tonline" => "m_tonline", "tim" => "m_tim", "tiscali" => "m_tiscali", "virgilio" => "m_virgilio", "zoho" | "zohocom" => "m_zoho", _ => "i_caselle" } }
fn usa(a: &Rc<App>, id: &'static str) {
    let mut x = raccogli(a);
    for k in ["con password", "a mano", "confermati", "aspetto", "errore"] { togli(k) }
    togli("trovati"); scrivi("servizio", id);
    if let Some(f) = servizio(a) { fornitori::con_fornitore(&mut x, &f) }
    metti("m", x);
    accesso(a);
}
fn mano(a: &Rc<App>) { raccogli(a); togli("servizio"); togli("trovati"); togli("errore"); scrivi("a mano", "1"); accesso(a) }
/// From the address alone to the servers. The password isn't needed and isn't sent.
fn continua(a: &Rc<App>) {
    if c_e("cerco") { return }
    let x = raccogli(a);
    let email = s(&x, "email").to_string();
    if !fornitori::indirizzo_intero(&email) { a.di(&tr!("Scrivi un indirizzo intero, come nome@example.com.")); return indirizzo(a) }
    if let Some(f) = fornitori::di(&fornitori::tutti(&accessi(a)), &email) { return usa(a, f.id) }
    scrivi("cerco", "1"); indirizzo(a);
    let (api, e2) = (a.api.clone(), email.clone());
    a.fai(async move { api.manda("POST", "api/accounts/discover", json!({"email": e2})).await }, move |a, r| {
        // Meanwhile one may have gone elsewhere: that answer no longer counts.
        if !c_e("cerco") || !foglio::qui("casella") { return }
        togli("cerco");
        let r = match r { Ok(r) => r, Err(e) => { a.sbaglio(&e); return indirizzo(a) } };
        if s(&raccogli(a), "email") != email { return indirizzo(a) }
        let t = r["found"].clone();
        if t.is_null() { a.di(&tr!("Non ho trovato i server di questo indirizzo: di solito sono nella pagina di aiuto del tuo servizio.")); return mano(a) }
        let l = fornitori::tutti(&accessi(a));
        let f = fornitori::del_server(&l, s(&t["imap"], "host"));
        if let Some(f) = f.filter(|f| f.sito.is_some() || !f.chiuso.is_empty()) { return usa(a, f.id) }
        let mut x = m();
        fornitori::con_server(&mut x, &t["imap"], &t["smtp"], f.is_none_or(|f| f.copia));
        metti("m", x);
        match f { Some(f) => scrivi("servizio", f.id), None => togli("servizio") }
        togli("a mano");
        if t["check"] != true { scrivi("confermati", "1") }
        metti("trovati", t);
        accesso(a);
    });
}
/// Servers and password of that service must not stay for the next one.
fn indietro(a: &Rc<App>) {
    if vecchia() { return apri(a) }
    let mut x = raccogli(a);
    for k in ["imap", "smtp"] { x[k] = server_vuoto(k) }
    metti("m", x);
    for k in ["servizio", "trovati", "a mano", "con password", "confermati", "aspetto", "errore", "chi"] { togli(k) }
    indirizzo(a);
}
fn accesso(a: &Rc<App>) {
    let (x, f, vecchia, a_mano) = (m(), servizio(a), vecchia(), c_e("a mano"));
    let dominio = s(&x, "email").split('@').nth(1).unwrap_or("").to_string();
    let trovati = dato("trovati");
    let sito: Option<&'static str> = match v("sito0").as_str() { "google" => Some("google"), "microsoft" => Some("microsoft"), _ if c_e("con password") => None, _ => f.as_ref().and_then(|f| f.sito) };
    let mut c = Carta::nuova(if vecchia { tr!("Modifica casella") } else if let Some(f) = &f { f.nome.clone() } else if trovati.is_some() { dominio.clone() } else { tr!("Server a mano") }).indietro(indietro);
    c.scheda();
    if let Some(f) = f.as_ref().filter(|f| !f.chiuso.is_empty()) {
        // The server's manager can turn on Google and Microsoft from here.
        let si = a.p.borrow().io["manager"] == true && fornitori::tutti(&["google".into(), "microsoft".into()]).iter().any(|y| y.id == f.id && y.sito.is_some());
        c.errore(if si { tr!("{0} fa entrare solo dal suo sito: prima va configurato su questo server.", f.nome) } else { f.chiuso.clone() });
        if si { c.tasto("tasto", "", tr!("Configura"), |a| crate::impostazioni::apri(a, "accessi")); }
        return c.mostra(a, "casella");
    }
    c.campo("email", tr!("Indirizzo email"), match sito { Some(k) if !vecchia => tr!("Facoltativo: lo dice {0}", dal_sito::nome(k)), _ => tr!("nome@example.com") }, s(&x, "email"));
    if let Some(t) = trovati.as_ref().filter(|t| t["check"] == true) && !c_e("confermati") {
        c.errore(tr!("Il dominio {0} indica il server {1}, che è di qualcun altro: la password andrà lì. Continua solo se riconosci il tuo servizio di posta.", dominio, s(&t["imap"], "host")));
        c.tasto("tasto2", "", tr!("Lo riconosco"), |a| { raccogli(a); scrivi("confermati", "1"); accesso(a) });
    }
    if let Some(k) = sito {
        dal_sito::pulsante(&mut c, k, dal_sito::Che::Posta, dati_sito(&x), accesso, finito);
        if v("sito0").is_empty() && f.as_ref().is_some_and(|f| f.imap.is_some()) { c.tasto("tasto2", "", if vecchia { tr!("Resta con la password per le app") } else { tr!("Usa una password per le app") }, |a| { raccogli(a); scrivi("con password", "1"); accesso(a) }); }
    } else if !a_mano {
        c.segreto("parola", if f.as_ref().is_some_and(|f| f.per_app) { tr!("Password per le app") } else { tr!("Password") }, if vecchia { tr!("Non cambiata") } else { String::new() });
        match &f { Some(f) => { c.testo(&f.nota); } None if trovati.as_ref().is_some_and(|t| t["oauthOnly"] == true) => { c.testo(tr!("Questo servizio non accetta la password normale: creane una “per le app” sul suo sito.")); } _ => {} }
        if let Some(l) = f.as_ref().and_then(|f| f.link) { c.tasto("tasto2", "i_collega", tr!("Creala qui"), move |_| crate::file::fuori(l)); }
        if let Some(k) = f.as_ref().and_then(|f| f.sito) { c.tasto("tasto2", "", tr!("Continua con {0}, senza password", dal_sito::nome(k)), |a| { raccogli(a); togli("con password"); accesso(a) }); }
    } else { for k in ["imap", "smtp"] { server(&mut c, &x, k, vecchia) } }
    if c_e("dettagli") || a_mano {
        c.scheda();
        c.campo("displayName", tr!("Il tuo nome (lo vede chi riceve)"), "", s(&x, "displayName")).campo("name", tr!("Nome della casella"), tr!("Lavoro"), s(&x, "name"));
        c.titolo(tr!("Colore"));
        let tinte: Vec<Color> = temi::TINTE.iter().map(|t| temi::rgb(t.1)).collect();
        let ora = tinte.iter().position(|t| *t == temi::da_testo(s(&x, "color")));
        c.tinte(tinte, ora, |a, n| { let mut x = raccogli(a); x["color"] = format!("#{:06x}", temi::TINTE[n].1).into(); metti("m", x); accesso(a) });
        if sito.is_none() {
            c.si(tr!("Salva una copia in Inviati"), tr!("(spegnila se lo fa già il servizio)"), x["appendSent"] == true, |a, si| { let mut x = raccogli(a); x["appendSent"] = si.into(); metti("m", x); accesso(a) });
            if !a_mano && !s(&x["imap"], "host").is_empty() { c.testo(format!("{}  {}:{}\n{}  {}:{}", tr!("In arrivo"), s(&x["imap"], "host"), x["imap"]["port"], tr!("In uscita"), s(&x["smtp"], "host"), x["smtp"]["port"])).tasto("tasto2", "", tr!("Cambia"), |a| { raccogli(a); scrivi("a mano", "1"); accesso(a) }); }
        }
    } else { c.tasto("tasto2", "", if sito.is_some() { tr!("Nome, colore") } else { tr!("Nome, colore e server") }, |a| { raccogli(a); scrivi("dettagli", "1"); accesso(a) }); }
    c.scheda(); c.sbagli();
    if sito.is_none() { c.sotto("tasto2", "", tr!("Prova"), |a| manda(a, true)); }
    if sito.is_none() || vecchia { c.sotto("tasto", "", if vecchia { tr!("Salva") } else { tr!("Collega") }, |a| manda(a, false)); }
    c.mostra(a, "casella");
}
fn server(c: &mut Carta, x: &Value, k: &'static str, vecchia: bool) {
    let y = &x[k];
    c.scheda(); c.titolo(if k == "imap" { tr!("In arrivo (IMAP)") } else { tr!("In uscita (SMTP)") });
    c.campo(&format!("{k} host"), tr!("Server"), format!("{k}.example.com"), s(y, "host"));
    c.scelta(tr!("Cifratura"), vec![("tls".into(), "SSL/TLS".into()), ("starttls".into(), "STARTTLS".into()), ("none".into(), tr!("Nessuna (non sicura)"))], s(y, "tls"), move |a, t| { let mut x = raccogli(a); x[k]["tls"] = t.into(); x[k]["port"] = fornitori::porta(k == "imap", t).into(); metti("m", x); accesso(a) });
    if y["tls"] == "none" { c.errore(tr!("Senza cifratura password e posta viaggiano in chiaro.")); }
    c.campo(&format!("{k} port"), tr!("Porta"), "", &y["port"].to_string()).campo(&format!("{k} user"), tr!("Nome utente"), "", s(y, "user"));
    c.segreto(&format!("{k} password"), tr!("Password"), if vecchia { tr!("Non cambiata") } else if k == "smtp" { tr!("Come in arrivo") } else { String::new() });
}
fn da_mandare(m: &Value, vecchia: bool) -> Value {
    let mut j = m.clone();
    if !vecchia && s(&j["smtp"], "password").is_empty() { j["smtp"]["password"] = j["imap"]["password"].clone() }
    if let Some(o) = j.as_object_mut() { o.remove("id"); o.remove("oauth"); }
    j
}
fn manda(a: &Rc<App>, prova: bool) {
    let x = raccogli(a);
    let no = if !fornitori::indirizzo_intero(s(&x, "email")) { Some(tr!("Scrivi un indirizzo intero, come nome@example.com.")) } else if dato("trovati").is_some_and(|t| t["check"] == true) && !c_e("confermati") { Some(tr!("Prima conferma che riconosci il server.")) } else { None };
    if let Some(t) = no { a.di(&t); return accesso(a) }
    let (id, j) = (v("vecchia"), da_mandare(&x, vecchia()));
    let (metodo, via, corpo) = if prova { let mut y = json!({"account": j}); if !id.is_empty() { y["id"] = id.into() } ("POST", "api/accounts/test".to_string(), y) } else if id.is_empty() { ("POST", "api/accounts".into(), j) } else { ("PUT", format!("api/accounts/{}", crate::api::q(&id)), j) };
    a.di(&if prova { tr!("Provo…") } else { tr!("Mi collego…") });
    foglio::manda(a, metodo, via, corpo, accesso, move |a, _| if prova { a.di(&tr!("Collegamento riuscito, in arrivo e in uscita.")) } else { finito(a, None) });
}

#[cfg(test)]
mod prove {
    use super::*;
    fn x() -> Value { json!({"id": "1", "oauth": null, "name": "", "email": "", "imap": {"host": "", "user": "", "password": "p"}, "smtp": {"host": "", "user": "altro", "password": ""}}) }
    #[test]
    fn indirizzo_e_nomi() {
        let mut m = x();
        con_email(&mut m, "ada@example.com", false, None);
        assert_eq!((s(&m, "name"), s(&m["imap"], "user"), s(&m["smtp"], "user")), ("ada@example.com", "ada@example.com", "altro"));
        m["name"] = "Casa".into();
        con_email(&mut m, "ida@example.com", false, None);
        assert_eq!((s(&m, "name"), s(&m["imap"], "user")), ("Casa", "ida@example.com"));
        con_email(&mut m, "x@example.com", true, None);
        assert_eq!((s(&m, "email"), s(&m["imap"], "user")), ("x@example.com", "ida@example.com"));
    }
    #[test]
    fn quel_che_parte() {
        let j = da_mandare(&x(), false); assert!(j.get("id").is_none() && j["smtp"]["password"] == "p");
        assert_eq!(da_mandare(&x(), true)["smtp"]["password"], "");
    }
    #[test]
    fn ogni_marca_ha_la_figura() { for f in fornitori::tutti(&[]) { let i = marca(f.id); assert!(temi::svg(i).is_some(), "{}", f.id) } }
}
