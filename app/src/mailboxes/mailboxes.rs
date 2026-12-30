//! The connected mailboxes: adding, changing and removing them. The same steps as web/src/mailboxes/components/AccountsDialog.tsx.
use crate::{app::App, site_sign_in, sounds, sheet::{self, Card, Entry, c_e, datum, list, put, s, write_down, remove, v}, providers::{self, Provider}, themes};
use serde_json::{Value, json};
use slint::Color;
use std::rc::Rc;

fn sign_ins(a: &App) -> Vec<String> { list(&a.p.borrow().io["oauth"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect() }
pub fn open(a: &Rc<App>) { sheet::open(a, "caselle"); mail_list(a); sheet::ask(a, "api/accounts", "caselle", mail_list) }
fn mail_list(a: &Rc<App>) {
    let l = datum("caselle");
    let mut c = Card::new(tr!("Caselle")).waiting(l.is_none() && !c_e("errore caselle"));
    c.error(v("errore caselle")); c.mistakes();
    let placeholder = l.as_ref().is_some_and(|l| list(l).is_empty());
    if placeholder { c.tab(); c.caption(tr!("Ancora nessuna casella.")); }
    c.tab();
    for x in list(&l.unwrap_or_default()) {
        let label = if s(&x, "name").trim().is_empty() { s(&x, "email") } else { s(&x, "name") }.to_string();
        let id = s(&x, "id").to_string();
        let mut hint = vec![s(&x, "email").to_string(), s(&x["imap"], "host").to_string()]; hint.retain(|t| !t.is_empty());
        let r = Entry::of(&label).hint(hint.join(" · ")).tint(themes::from_text(s(&x, "color")));
        c.entry(r.with("i_write", tr!("Modifica"), move |a| change(a, x.clone())).with("i_delete", tr!("Togli"), move |a| {
            let id = id.clone();
            // With mail still going out the server refuses, and says what to do.
            a.ask(&tr!("Togli"), &tr!("Togliere {0}? La posta sul server resta dov'è.", label), &tr!("Togli"), true, move |a| sheet::submit(a, "DELETE", format!("api/accounts/{}", crate::api::q(&id)), Value::Null, mail_list, |a, _| { a.folders(); sheet::ask(a, "api/accounts", "caselle", mail_list) }));
        }));
    }
    c.tab(); c.caption(tr!("Password e accessi restano cifrati sul server e non tornano mai al browser."));
    c.below("tasto", "i_plus", tr!("Aggiungi casella"), new);
    c.show(a, "caselle");
}
/// The sound chosen here is kept once the mailbox has its name on the server (`casella nuova`).
fn finished(a: &Rc<App>, notice: Option<String>) { let id = v("casella nuova"); if c_e("suono") && !id.is_empty() { sounds::choose(a, &id, &v("suono"), |_| {}) } if let Some(t) = notice { a.of(&t) } a.folders(); a.load(false, false); open(a) }

// ---- the form ----
// "m" is what will be sent; what is typed joins it with `raccogli`. The rest says where one is.

fn m() -> Value { datum("m").unwrap_or_default() }
fn old_one() -> bool { c_e("vecchia") }
fn service(a: &App) -> Option<Provider> { let id = v("servizio"); providers::all(&sign_ins(a)).into_iter().find(|f| f.id == id) }
fn empty_server(k: &str) -> Value { json!({"host": "", "port": if k == "imap" { 993 } else { 465 }, "tls": "tls", "user": "", "password": ""}) }
pub fn new(a: &Rc<App>) {
    let (d, used) = { let p = a.p.borrow(); (p.io["accountDefaults"].clone(), p.mailboxes.iter().map(|c| c.color.clone()).collect::<Vec<_>>()) };
    let tint = themes::TINTS.iter().map(|t| format!("#{:06x}", t.1)).find(|t| !used.contains(t)).unwrap_or_else(|| "#0a64f0".into());
    sheet::open(a, "casella");
    let server = |k: &str| { let mut x = if d[k].is_object() { d[k].clone() } else { empty_server(k) }; x["password"] = "".into(); x };
    put("m", json!({"name": s(&d, "name"), "displayName": s(&d, "displayName"), "email": s(&d, "email"), "color": tint, "appendSent": true, "imap": server("imap"), "smtp": server("smtp")}));
    addr(a);
}
fn change(a: &Rc<App>, mut x: Value) {
    sheet::open(a, "casella");
    for k in ["imap", "smtp"] { x[k]["password"] = "".into() }
    let f = providers::all(&sign_ins(a));
    let his = providers::del_server(&f, s(&x["imap"], "host"));
    if let Some(f) = his { write_down("servizio", f.id) }
    let site = x["oauth"].as_str().map(String::from);
    if site.is_none() && his.is_some_and(|f| f.imap.is_some()) { write_down("con password", "1") }
    if let Some(t) = &site { write_down("sito0", t) }
    write_down("vecchia", s(&x, "id")); write_down("dettagli", "1");
    if his.is_none() && site.is_none() { write_down("a mano", "1") }
    put("m", x);
    sign_in(a);
}
fn sound(a: &App, c: &mut Card, redraw: fn(&Rc<App>)) {
    if !sounds::kept(a) { return }
    let now = if c_e("suono") { v("suono") } else if old_one() { sounds::of(a, &v("vecchia")) } else { String::new() };
    c.tab(); sounds::picker(c, tr!("Suono della posta nuova"), &now, move |a, k| { write_down("suono", k); redraw(a) });
}
/// The new address takes the place of the old one where it was written by itself.
fn with_email(m: &mut Value, new: &str, old_one: bool, f: Option<&Provider>) {
    let before = s(m, "email").to_string();
    m["email"] = new.into();
    // In a mailbox already connected only the address shown changes, not the name one signs in with.
    if old_one || new == before { return }
    let own_one = |x: &Value| x.as_str().is_none_or(|t| t.is_empty() || t == before);
    if own_one(&m["name"]) { m["name"] = new.into() }
    for k in ["imap", "smtp"] { if own_one(&m[k]["user"]) { m[k]["user"] = new.into() } }
    if let Some(f) = f { providers::with_provider(m, f) }
}
/// What was typed goes into "m", and the fields start again from there.
fn collect(a: &App) -> Value {
    let mut x = m();
    let f = service(a).filter(|_| !c_e("a mano"));
    if c_e("email") { with_email(&mut x, v("email").trim(), old_one(), f.as_ref()); remove("email") }
    if c_e("parola") {
        // Google shows it in groups of four letters: the spaces aren't part of it.
        let p = if f.as_ref().is_some_and(|f| f.id == "gmail") { v("parola").split_whitespace().collect() } else { v("parola") };
        x["imap"]["password"] = p.clone().into(); x["smtp"]["password"] = p.into(); remove("parola");
    }
    for k in ["displayName", "name"] { if c_e(k) { x[k] = v(k).into(); remove(k) } }
    for k in ["imap", "smtp"] { for c in ["host", "port", "user", "password"] {
        let id = format!("{k} {c}");
        if c_e(&id) { let t = v(&id); x[k][c] = if c == "port" { t.trim().parse::<u16>().unwrap_or(0).into() } else if c == "password" { t.into() } else { t.trim().into() }; remove(&id) }
    } }
    put("m", x.clone());
    x
}
fn site_data(m: &Value) -> Value { json!({"email": s(m, "email").trim(), "displayName": m["displayName"], "color": m["color"]}) }
fn addr(a: &Rc<App>) {
    let mut c = Card::new(tr!("Nuova casella")).back(open).waiting(c_e("cerco"));
    let acc = sign_ins(a);
    if !acc.is_empty() { c.tab(); for who in ["google", "microsoft"] { if acc.iter().any(|x| x == who) && (!c_e("aspetto") || v("chi") == who) { let e = json!({"email": "", "displayName": m()["displayName"], "color": m()["color"]}); if !c_e("chi") { write_down("chi", who) } c.heading(site_sign_in::label(who)); site_sign_in::push(&mut c, who, site_sign_in::What::Mail, e, addr, finished); } } sound(a, &mut c, addr); }
    c.tab();
    c.field_submit("email", if acc.is_empty() { tr!("Scrivi il tuo indirizzo") } else { tr!("Oppure scrivi il tuo indirizzo") }, tr!("nome@example.com"), s(&m(), "email"), continua);
    c.caption(tr!("Il servizio lo riconosco io. Se il dominio è tuo cerco i server chiedendo solo del dominio, mai dell'indirizzo intero."));
    c.mistakes().icon_button("tasto", "", if c_e("cerco") { tr!("Cerco…") } else { tr!("Continua") }, continua);
    c.tab(); c.heading(tr!("O scegli il servizio"));
    let l = providers::all(&acc);
    for f in l.iter().filter(|f| f.first || c_e("tutti")) { let id = f.id; c.entry(Entry::of(&f.label).glyph(brand(id)).tap(move |a| uses(a, id))); }
    if !c_e("tutti") { c.entry(Entry::of(tr!("Altri…")).glyph("i_dots").tap(|a| { write_down("tutti", "1"); addr(a) })); }
    c.entry(Entry::of(tr!("Scrivo i server a mano")).glyph("i_write").tap(hand));
    c.show(a, "casella");
}
/// From the address, or from its server when the domain is the user's own. An envelope if the service is not a known one, as on the site.
pub fn logo(l: &[providers::Provider], c: &crate::state::Mailbox) -> &'static str {
    if let Some(f) = providers::of(l, &c.email).or_else(|| providers::del_server(l, c.imap["host"].as_str().unwrap_or(""))) { return brand(f.id) }
    match c.oauth.as_deref() { Some("google") => "m_gmail", Some("microsoft") => "m_microsoft", _ => "i_unread" }
}
fn brand(id: &str) -> &'static str { match id { "gmail" => "m_gmail", "outlook" => "m_outlook", "m365" => "m_microsoft", "icloud" => "m_icloud", "yahoo" => "m_yahoo", "libero" => "m_libero", "aruba" => "m_aruba", "infomaniak" => "m_infomaniak", "gmx" => "m_gmx", "webde" => "m_webde", "ovh" => "m_ovh", "aol" => "m_aol", "arubapec" => "m_arubapec", "fastmail" => "m_fastmail", "freenet" => "m_freenet", "ionos" | "ionosde" => "m_ionos", "mailbox" => "m_mailbox", "posteo" => "m_posteo", "strato" => "m_strato", "tonline" => "m_tonline", "tim" => "m_tim", "tiscali" => "m_tiscali", "virgilio" => "m_virgilio", "zoho" | "zohocom" => "m_zoho", _ => "i_unread" } }
fn uses(a: &Rc<App>, id: &'static str) {
    let mut x = collect(a);
    for k in ["con password", "a mano", "confermati", "aspetto", "errore"] { remove(k) }
    remove("trovati"); write_down("servizio", id);
    if let Some(f) = service(a) { providers::with_provider(&mut x, &f) }
    put("m", x);
    sign_in(a);
}
fn hand(a: &Rc<App>) { collect(a); remove("servizio"); remove("trovati"); remove("errore"); write_down("a mano", "1"); sign_in(a) }
/// From the address alone to the servers. The password isn't needed and isn't sent.
fn continua(a: &Rc<App>) {
    if c_e("cerco") { return }
    let x = collect(a);
    let email = s(&x, "email").to_string();
    if !providers::full_address(&email) { a.of(&tr!("Scrivi un indirizzo intero, come nome@example.com.")); return addr(a) }
    if let Some(f) = providers::of(&providers::all(&sign_ins(a)), &email) { return uses(a, f.id) }
    write_down("cerco", "1"); addr(a);
    let (api, e2) = (a.api.clone(), email.clone());
    a.run(async move { api.submit("POST", "api/accounts/discover", json!({"email": e2})).await }, move |a, r| {
        // Meanwhile one may have gone elsewhere: that answer no longer counts.
        if !c_e("cerco") || !sheet::here("casella") { return }
        remove("cerco");
        let r = match r { Ok(r) => r, Err(e) => { a.mistake(&e); return addr(a) } };
        if s(&collect(a), "email") != email { return addr(a) }
        let t = r["found"].clone();
        if t.is_null() { a.of(&tr!("Non ho trovato i server di questo indirizzo: di solito sono nella pagina di aiuto del tuo servizio.")); return hand(a) }
        let l = providers::all(&sign_ins(a));
        let f = providers::del_server(&l, s(&t["imap"], "host"));
        if let Some(f) = f.filter(|f| f.site.is_some() || !f.closed.is_empty()) { return uses(a, f.id) }
        let mut x = m();
        providers::with_server(&mut x, &t["imap"], &t["smtp"], f.is_none_or(|f| f.copy));
        put("m", x);
        match f { Some(f) => write_down("servizio", f.id), None => remove("servizio") }
        remove("a mano");
        if t["check"] != true { write_down("confermati", "1") }
        put("trovati", t);
        sign_in(a);
    });
}
/// Servers and password of that service must not stay for the next one.
fn back(a: &Rc<App>) {
    if old_one() { return open(a) }
    let mut x = collect(a);
    for k in ["imap", "smtp"] { x[k] = empty_server(k) }
    put("m", x);
    for k in ["servizio", "trovati", "a mano", "con password", "confermati", "aspetto", "errore", "chi"] { remove(k) }
    addr(a);
}
fn sign_in(a: &Rc<App>) {
    let (x, f, old_one, by_hand) = (m(), service(a), old_one(), c_e("a mano"));
    let domain = s(&x, "email").split('@').nth(1).unwrap_or("").to_string();
    let found = datum("trovati");
    let site: Option<&'static str> = match v("sito0").as_str() { "google" => Some("google"), "microsoft" => Some("microsoft"), _ if c_e("con password") => None, _ => f.as_ref().and_then(|f| f.site) };
    let mut c = Card::new(if old_one { tr!("Modifica casella") } else if let Some(f) = &f { f.label.clone() } else if found.is_some() { domain.clone() } else { tr!("Server a mano") }).back(back);
    c.tab();
    if let Some(f) = f.as_ref().filter(|f| !f.closed.is_empty()) {
        // The server's manager can turn on Google and Microsoft from here.
        let yes = a.p.borrow().io["manager"] == true && providers::all(&["google".into(), "microsoft".into()]).iter().any(|y| y.id == f.id && y.site.is_some());
        c.error(if yes { tr!("{0} fa entrare solo dal suo sito: prima va configurato su questo server.", f.label) } else { f.closed.clone() });
        if yes { c.icon_button("tasto", "", tr!("Configura"), |a| crate::settings::open(a, "accessi")); }
        return c.show(a, "casella");
    }
    c.field("email", tr!("Indirizzo email"), match site { Some(k) if !old_one => tr!("Facoltativo: lo dice {0}", site_sign_in::label(k)), _ => tr!("nome@example.com") }, s(&x, "email"));
    if let Some(t) = found.as_ref().filter(|t| t["check"] == true) && !c_e("confermati") {
        c.error(tr!("Il dominio {0} indica il server {1}, che è di qualcun altro: la password andrà lì. Continua solo se riconosci il tuo servizio di posta.", domain, s(&t["imap"], "host")));
        c.icon_button("tasto2", "", tr!("Lo riconosco"), |a| { collect(a); write_down("confermati", "1"); sign_in(a) });
    }
    if let Some(k) = site {
        site_sign_in::push(&mut c, k, site_sign_in::What::Mail, site_data(&x), sign_in, finished);
        if v("sito0").is_empty() && f.as_ref().is_some_and(|f| f.imap.is_some()) { c.icon_button("tasto2", "", if old_one { tr!("Resta con la password per le app") } else { tr!("Usa una password per le app") }, |a| { collect(a); write_down("con password", "1"); sign_in(a) }); }
    } else if !by_hand {
        c.secret("parola", if f.as_ref().is_some_and(|f| f.for_app) { tr!("Password per le app") } else { tr!("Password") }, if old_one { tr!("Non cambiata") } else { String::new() });
        match &f { Some(f) => { c.caption(&f.hint); } None if found.as_ref().is_some_and(|t| t["oauthOnly"] == true) => { c.caption(tr!("Questo servizio non accetta la password normale: creane una “per le app” sul suo sito.")); } _ => {} }
        if let Some(l) = f.as_ref().and_then(|f| f.link) { c.icon_button("tasto2", "i_link", tr!("Creala qui"), move |_| crate::file::outside(l)); }
        if let Some(k) = f.as_ref().and_then(|f| f.site) { c.icon_button("tasto2", "", tr!("Continua con {0}, senza password", site_sign_in::label(k)), |a| { collect(a); remove("con password"); sign_in(a) }); }
    } else { for k in ["imap", "smtp"] { server(&mut c, &x, k, old_one) } }
    if c_e("dettagli") || by_hand {
        c.tab();
        c.field("displayName", tr!("Il tuo nome (lo vede chi riceve)"), "", s(&x, "displayName")).field("name", tr!("Nome della casella"), tr!("Lavoro"), s(&x, "name"));
        c.heading(tr!("Colore"));
        let tints: Vec<Color> = themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect();
        let now = tints.iter().position(|t| *t == themes::from_text(s(&x, "color")));
        c.tints(tints, now, |a, n| { let mut x = collect(a); x["color"] = format!("#{:06x}", themes::TINTS[n].1).into(); put("m", x); sign_in(a) });
        if site.is_none() {
            c.yes(tr!("Salva una copia in Inviati"), tr!("(spegnila se lo fa già il servizio)"), x["appendSent"] == true, |a, yes| { let mut x = collect(a); x["appendSent"] = yes.into(); put("m", x); sign_in(a) });
            if !by_hand && !s(&x["imap"], "host").is_empty() { c.caption(format!("{}  {}:{}\n{}  {}:{}", tr!("In arrivo"), s(&x["imap"], "host"), x["imap"]["port"], tr!("In uscita"), s(&x["smtp"], "host"), x["smtp"]["port"])).icon_button("tasto2", "", tr!("Cambia"), |a| { collect(a); write_down("a mano", "1"); sign_in(a) }); }
        }
    } else { c.icon_button("tasto2", "", if site.is_some() { tr!("Nome, colore") } else { tr!("Nome, colore e server") }, |a| { collect(a); write_down("dettagli", "1"); sign_in(a) }); }
    sound(a, &mut c, |a| { collect(a); sign_in(a) });
    c.tab(); c.mistakes();
    if site.is_none() { c.below("tasto2", "", tr!("Prova"), |a| submit(a, true)); }
    if site.is_none() || old_one { c.below("tasto", "", if old_one { tr!("Salva") } else { tr!("Collega") }, |a| submit(a, false)); }
    c.show(a, "casella");
}
fn server(c: &mut Card, x: &Value, k: &'static str, old_one: bool) {
    let y = &x[k];
    c.tab(); c.heading(if k == "imap" { tr!("In arrivo (IMAP)") } else { tr!("In uscita (SMTP)") });
    c.field(&format!("{k} host"), tr!("Server"), format!("{k}.example.com"), s(y, "host"));
    c.chosen(tr!("Cifratura"), vec![("tls".into(), "SSL/TLS".into()), ("starttls".into(), "STARTTLS".into()), ("none".into(), tr!("Nessuna (non sicura)"))], s(y, "tls"), move |a, t| { let mut x = collect(a); x[k]["tls"] = t.into(); x[k]["port"] = providers::bring(k == "imap", t).into(); put("m", x); sign_in(a) });
    if y["tls"] == "none" { c.error(tr!("Senza cifratura password e posta viaggiano in chiaro.")); }
    c.field(&format!("{k} port"), tr!("Porta"), "", &y["port"].to_string()).field(&format!("{k} user"), tr!("Nome utente"), "", s(y, "user"));
    c.secret(&format!("{k} password"), tr!("Password"), if old_one { tr!("Non cambiata") } else if k == "smtp" { tr!("Come in arrivo") } else { String::new() });
}
fn to_send(m: &Value, old_one: bool) -> Value {
    let mut j = m.clone();
    if !old_one && s(&j["smtp"], "password").is_empty() { j["smtp"]["password"] = j["imap"]["password"].clone() }
    if let Some(o) = j.as_object_mut() { o.remove("id"); o.remove("oauth"); }
    j
}
fn submit(a: &Rc<App>, try_out: bool) {
    let x = collect(a);
    let no = if !providers::full_address(s(&x, "email")) { Some(tr!("Scrivi un indirizzo intero, come nome@example.com.")) } else if datum("trovati").is_some_and(|t| t["check"] == true) && !c_e("confermati") { Some(tr!("Prima conferma che riconosci il server.")) } else { None };
    if let Some(t) = no { a.of(&t); return sign_in(a) }
    let (id, j) = (v("vecchia"), to_send(&x, old_one()));
    let (method, via, body) = if try_out { let mut y = json!({"account": j}); if !id.is_empty() { y["id"] = id.into() } ("POST", "api/accounts/test".to_string(), y) } else if id.is_empty() { ("POST", "api/accounts".into(), j) } else { ("PUT", format!("api/accounts/{}", crate::api::q(&id)), j) };
    a.of(&if try_out { tr!("Provo…") } else { tr!("Mi collego…") });
    sheet::submit(a, method, via, body, sign_in, move |a, r| if try_out { a.of(&tr!("Collegamento riuscito, in arrivo e in uscita.")) } else { write_down("casella nuova", s(&r, "id")); finished(a, None) });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn x() -> Value { json!({"id": "1", "oauth": null, "name": "", "email": "", "imap": {"host": "", "user": "", "password": "p"}, "smtp": {"host": "", "user": "altro", "password": ""}}) }
    #[test]
    fn address_and_names() {
        let mut m = x();
        with_email(&mut m, "ada@example.com", false, None);
        assert_eq!((s(&m, "name"), s(&m["imap"], "user"), s(&m["smtp"], "user")), ("ada@example.com", "ada@example.com", "altro"));
        m["name"] = "Casa".into();
        with_email(&mut m, "ida@example.com", false, None);
        assert_eq!((s(&m, "name"), s(&m["imap"], "user")), ("Casa", "ida@example.com"));
        with_email(&mut m, "x@example.com", true, None);
        assert_eq!((s(&m, "email"), s(&m["imap"], "user")), ("x@example.com", "ida@example.com"));
    }
    #[test]
    fn what_is_sent() {
        let j = to_send(&x(), false); assert!(j.get("id").is_none() && j["smtp"]["password"] == "p");
        assert_eq!(to_send(&x(), true)["smtp"]["password"], "");
    }
    #[test]
    fn logos() {
        let l = providers::all(&[]);
        let of = |email: &str, host: &str, oauth: Option<&str>| logo(&l, &crate::state::Mailbox { email: email.into(), imap: json!({"host": host}), oauth: oauth.map(Into::into), ..Default::default() });
        assert_eq!((of("a@gmail.com", "", None), of("a@mio.example", "imap.gmail.com", None), of("a@mio.example", "", Some("microsoft")), of("a@mio.example", "imap.mio.example", None)), ("m_gmail", "m_gmail", "m_microsoft", "i_unread"));
    }
    #[test]
    fn every_brand_has_its_picture() { for f in providers::all(&[]) { let i = brand(f.id); assert!(themes::svg(i).is_some(), "{}", f.id) } }
}
