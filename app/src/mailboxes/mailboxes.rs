//! The connected mailboxes: adding, changing and removing them. The same steps as web/src/mailboxes/components/AccountsDialog.tsx.
use crate::{
    app::App,
    providers::{self, Provider},
    sheet::{self, Card, Entry, clear, fetched, has, list, put, set_typed, text_of, typed},
    site_sign_in, sounds, themes,
};
use serde_json::{Value, json};
use slint::Color;
use std::rc::Rc;

fn sign_ins(a: &App) -> Vec<String> {
    list(&a.p.borrow().io["oauth"]).iter().filter_map(|x| x.as_str().map(Into::into)).collect()
}
pub fn open(a: &Rc<App>) {
    sheet::open(a, "caselle");
    mail_list(a);
    sheet::ask(a, "api/accounts", "caselle", mail_list)
}
fn mail_list(a: &Rc<App>) {
    let l = fetched("caselle");
    let mut c = Card::new(tr!("Caselle")).waiting(l.is_none() && !has("errore caselle"));
    c.error(typed("errore caselle"));
    c.mistakes();
    let placeholder = l.as_ref().is_some_and(|l| list(l).is_empty());
    if placeholder {
        c.tab();
        c.caption(tr!("Ancora nessuna casella."));
    }
    c.tab();
    for x in list(&l.unwrap_or_default()) {
        let label =
            if text_of(&x, "name").trim().is_empty() { text_of(&x, "email") } else { text_of(&x, "name") }.to_string();
        let id = text_of(&x, "id").to_string();
        let mut hint = vec![text_of(&x, "email").to_string(), text_of(&x["imap"], "host").to_string()];
        hint.retain(|t| !t.is_empty());
        let r = Entry::of(&label).hint(hint.join(" · ")).tint(themes::from_text(text_of(&x, "color")));
        c.entry(r.with("i_write", tr!("Modifica"), move |a| change(a, x.clone())).with(
            "i_delete",
            tr!("Togli"),
            move |a| {
                let id = id.clone();
                // With mail still going out the server refuses, and says what to do.
                a.ask(
                    &tr!("Togli"),
                    &tr!("Togliere {0}? La posta sul server resta dov'è.", label),
                    &tr!("Togli"),
                    true,
                    move |a| {
                        sheet::submit(
                            a,
                            "DELETE",
                            format!("api/accounts/{}", crate::api::escape(&id)),
                            Value::Null,
                            mail_list,
                            |a, _| {
                                a.folders();
                                sheet::ask(a, "api/accounts", "caselle", mail_list)
                            },
                        )
                    },
                );
            },
        ));
    }
    c.tab();
    c.caption(tr!("Password e accessi restano cifrati sul server e non tornano mai al browser."));
    c.footer_button("tasto", "i_plus", tr!("Aggiungi casella"), new);
    c.show(a, "caselle");
}
/// The sound chosen here is kept once the mailbox has its name on the server (`casella nuova`).
fn finished(a: &Rc<App>, notice: Option<String>) {
    let id = typed("casella nuova");
    if has("suono") && !id.is_empty() {
        sounds::choose(a, &id, &typed("suono"), |_| {})
    }
    if let Some(t) = notice {
        a.say(&t)
    }
    a.folders();
    a.load(false, false);
    open(a)
}

// ---- the form ----
// "m" is what will be sent; what is typed joins it with `collect`. The rest says where one is.

fn form_data() -> Value {
    fetched("m").unwrap_or_default()
}
fn is_existing() -> bool {
    has("vecchia")
}
fn service(a: &App) -> Option<Provider> {
    let id = typed("servizio");
    providers::all(&sign_ins(a)).into_iter().find(|f| f.id == id)
}
fn empty_server(k: &str) -> Value {
    json!({"host": "", "port": if k == "imap" { 993 } else { 465 }, "tls": "tls", "user": "", "password": ""})
}
pub fn new(a: &Rc<App>) {
    let (d, used) = {
        let p = a.p.borrow();
        (p.io["accountDefaults"].clone(), p.mailboxes.iter().map(|c| c.color.clone()).collect::<Vec<_>>())
    };
    let tint = themes::TINTS
        .iter()
        .map(|t| format!("#{:06x}", t.1))
        .find(|t| !used.contains(t))
        .unwrap_or_else(|| "#0a64f0".into());
    sheet::open(a, "casella");
    let server = |k: &str| {
        let mut x = if d[k].is_object() { d[k].clone() } else { empty_server(k) };
        x["password"] = "".into();
        x
    };
    put(
        "m",
        json!({
            "name": text_of(&d, "name"),
            "displayName": text_of(&d, "displayName"),
            "email": text_of(&d, "email"),
            "color": tint,
            "appendSent": true,
            "imap": server("imap"),
            "smtp": server("smtp"),
        }),
    );
    address_step(a);
}
fn change(a: &Rc<App>, mut x: Value) {
    sheet::open(a, "casella");
    for k in ["imap", "smtp"] {
        x[k]["password"] = "".into()
    }
    let f = providers::all(&sign_ins(a));
    let his = providers::of_server(&f, text_of(&x["imap"], "host"));
    if let Some(f) = his {
        set_typed("servizio", f.id)
    }
    let site = x["oauth"].as_str().map(String::from);
    if site.is_none() && his.is_some_and(|f| f.imap.is_some()) {
        set_typed("con password", "1")
    }
    if let Some(t) = &site {
        set_typed("sito0", t)
    }
    set_typed("vecchia", text_of(&x, "id"));
    set_typed("dettagli", "1");
    if his.is_none() && site.is_none() {
        set_typed("a mano", "1")
    }
    put("m", x);
    sign_in(a);
}
fn sound(a: &App, c: &mut Card, redraw: fn(&Rc<App>)) {
    if !sounds::kept(a) {
        return;
    }
    let now = if has("suono") {
        typed("suono")
    } else if is_existing() {
        sounds::of(a, &typed("vecchia"))
    } else {
        String::new()
    };
    c.tab();
    sounds::picker(c, tr!("Suono della posta nuova"), &now, move |a, k| {
        set_typed("suono", k);
        redraw(a)
    });
}
/// The new address takes the place of the old one where it was written by itself.
fn with_email(m: &mut Value, new: &str, is_existing: bool, f: Option<&Provider>) {
    let before = text_of(m, "email").to_string();
    m["email"] = new.into();
    // In a mailbox already connected only the address shown changes, not the name one signs in with.
    if is_existing || new == before {
        return;
    }
    let follows_address = |x: &Value| x.as_str().is_none_or(|t| t.is_empty() || t == before);
    if follows_address(&m["name"]) {
        m["name"] = new.into()
    }
    for k in ["imap", "smtp"] {
        if follows_address(&m[k]["user"]) {
            m[k]["user"] = new.into()
        }
    }
    if let Some(f) = f {
        providers::with_provider(m, f)
    }
}
/// What was typed goes into "m", and the fields start again from there.
fn collect(a: &App) -> Value {
    let mut x = form_data();
    let f = service(a).filter(|_| !has("a mano"));
    if has("email") {
        with_email(&mut x, typed("email").trim(), is_existing(), f.as_ref());
        clear("email")
    }
    if has("parola") {
        // Google shows it in groups of four letters: the spaces aren't part of it.
        let p = if f.as_ref().is_some_and(|f| f.id == "gmail") {
            typed("parola").split_whitespace().collect()
        } else {
            typed("parola")
        };
        x["imap"]["password"] = p.clone().into();
        x["smtp"]["password"] = p.into();
        clear("parola");
    }
    for k in ["displayName", "name"] {
        if has(k) {
            x[k] = typed(k).into();
            clear(k)
        }
    }
    for k in ["imap", "smtp"] {
        for c in ["host", "port", "user", "password"] {
            let id = format!("{k} {c}");
            if has(&id) {
                let t = typed(&id);
                x[k][c] = if c == "port" {
                    t.trim().parse::<u16>().unwrap_or(0).into()
                } else if c == "password" {
                    t.into()
                } else {
                    t.trim().into()
                };
                clear(&id)
            }
        }
    }
    put("m", x.clone());
    x
}
fn site_data(m: &Value) -> Value {
    json!({"email": text_of(m, "email").trim(), "displayName": m["displayName"], "color": m["color"]})
}
fn address_step(a: &Rc<App>) {
    let mut c = Card::new(tr!("Nuova casella")).back(open).waiting(has("cerco"));
    let acc = sign_ins(a);
    if !acc.is_empty() {
        c.tab();
        for who in ["google", "microsoft"] {
            if acc.iter().any(|x| x == who) && (!has("aspetto") || typed("chi") == who) {
                let e = json!({"email": "", "displayName": form_data()["displayName"], "color": form_data()["color"]});
                if !has("chi") {
                    set_typed("chi", who)
                }
                c.heading(site_sign_in::label(who));
                site_sign_in::push(&mut c, who, site_sign_in::What::Mail, e, address_step, finished);
            }
        }
        sound(a, &mut c, address_step);
    }
    c.tab();
    c.field_submit(
        "email",
        if acc.is_empty() { tr!("Scrivi il tuo indirizzo") } else { tr!("Oppure scrivi il tuo indirizzo") },
        tr!("nome@example.com"),
        text_of(&form_data(), "email"),
        next_step,
    );
    c.caption(tr!("Il servizio lo riconosco io. Se il dominio è tuo cerco i server chiedendo solo del dominio, mai dell'indirizzo intero."));
    c.mistakes().icon_button("tasto", "", if has("cerco") { tr!("Cerco…") } else { tr!("Continua") }, next_step);
    c.tab();
    c.heading(tr!("O scegli il servizio"));
    let l = providers::all(&acc);
    for f in l.iter().filter(|f| f.first || has("tutti")) {
        let id = f.id;
        c.entry(Entry::of(&f.label).glyph(brand(id)).tap(move |a| use_provider(a, id)));
    }
    if !has("tutti") {
        c.entry(Entry::of(tr!("Altri…")).glyph("i_dots").tap(|a| {
            set_typed("tutti", "1");
            address_step(a)
        }));
    }
    c.entry(Entry::of(tr!("Scrivo i server a mano")).glyph("i_write").tap(fill_by_hand));
    c.show(a, "casella");
}
/// From the address, or from its server when the domain is the user's own. An envelope if the service is not a known one, as on the site.
pub fn logo(l: &[providers::Provider], c: &crate::state::Mailbox) -> &'static str {
    if let Some(f) =
        providers::of_address(l, &c.email).or_else(|| providers::of_server(l, c.imap["host"].as_str().unwrap_or("")))
    {
        return brand(f.id);
    }
    match c.oauth.as_deref() {
        Some("google") => "m_gmail",
        Some("microsoft") => "m_microsoft",
        _ => "i_unread",
    }
}
fn brand(id: &str) -> &'static str {
    match id {
        "gmail" => "m_gmail",
        "outlook" => "m_outlook",
        "m365" => "m_microsoft",
        "icloud" => "m_icloud",
        "yahoo" => "m_yahoo",
        "libero" => "m_libero",
        "aruba" => "m_aruba",
        "infomaniak" => "m_infomaniak",
        "gmx" => "m_gmx",
        "webde" => "m_webde",
        "ovh" => "m_ovh",
        "aol" => "m_aol",
        "arubapec" => "m_arubapec",
        "fastmail" => "m_fastmail",
        "freenet" => "m_freenet",
        "ionos" | "ionosde" => "m_ionos",
        "mailbox" => "m_mailbox",
        "postecert" | "postecertifica" => "m_postecert",
        "posteo" => "m_posteo",
        "strato" => "m_strato",
        "tonline" => "m_tonline",
        "tim" => "m_tim",
        "tiscali" => "m_tiscali",
        "virgilio" => "m_virgilio",
        "zoho" | "zohocom" => "m_zoho",
        _ => "i_unread",
    }
}
fn use_provider(a: &Rc<App>, id: &'static str) {
    let mut x = collect(a);
    for k in ["con password", "a mano", "confermati", "aspetto", "errore"] {
        clear(k)
    }
    clear("trovati");
    set_typed("servizio", id);
    if let Some(f) = service(a) {
        providers::with_provider(&mut x, &f)
    }
    put("m", x);
    sign_in(a);
}
fn fill_by_hand(a: &Rc<App>) {
    collect(a);
    clear("servizio");
    clear("trovati");
    clear("errore");
    set_typed("a mano", "1");
    sign_in(a)
}
/// From the address alone to the servers. The password isn't needed and isn't sent.
fn next_step(a: &Rc<App>) {
    if has("cerco") {
        return;
    }
    let x = collect(a);
    let email = text_of(&x, "email").to_string();
    if !providers::full_address(&email) {
        a.say(&tr!("Scrivi un indirizzo intero, come nome@example.com."));
        return address_step(a);
    }
    if let Some(f) = providers::of_address(&providers::all(&sign_ins(a)), &email) {
        return use_provider(a, f.id);
    }
    set_typed("cerco", "1");
    address_step(a);
    let (api, e2) = (a.api.clone(), email.clone());
    a.run(async move { api.submit("POST", "api/accounts/discover", json!({"email": e2})).await }, move |a, r| {
        // Meanwhile one may have gone elsewhere: that answer no longer counts.
        if !has("cerco") || !sheet::is_open("casella") {
            return;
        }
        clear("cerco");
        let r = match r {
            Ok(r) => r,
            Err(e) => {
                a.mistake(&e);
                return address_step(a);
            }
        };
        if text_of(&collect(a), "email") != email {
            return address_step(a);
        }
        let t = r["found"].clone();
        if t.is_null() {
            a.say(&tr!(
                "Non ho trovato i server di questo indirizzo: di solito sono nella pagina di aiuto del tuo servizio."
            ));
            return fill_by_hand(a);
        }
        let l = providers::all(&sign_ins(a));
        let f = providers::of_server(&l, text_of(&t["imap"], "host"));
        if let Some(f) = f.filter(|f| f.site.is_some() || !f.closed.is_empty()) {
            return use_provider(a, f.id);
        }
        let mut x = form_data();
        providers::with_server(&mut x, &t["imap"], &t["smtp"], f.is_none_or(|f| f.copy));
        put("m", x);
        match f {
            Some(f) => set_typed("servizio", f.id),
            None => clear("servizio"),
        }
        clear("a mano");
        if t["check"] != true {
            set_typed("confermati", "1")
        }
        put("trovati", t);
        sign_in(a);
    });
}
/// Servers and password of that service must not stay for the next one.
fn back(a: &Rc<App>) {
    if is_existing() {
        return open(a);
    }
    let mut x = collect(a);
    for k in ["imap", "smtp"] {
        x[k] = empty_server(k)
    }
    put("m", x);
    for k in ["servizio", "trovati", "a mano", "con password", "confermati", "aspetto", "errore", "chi"] {
        clear(k)
    }
    address_step(a);
}
fn sign_in(a: &Rc<App>) {
    let (x, f, is_existing, by_hand) = (form_data(), service(a), is_existing(), has("a mano"));
    let domain = text_of(&x, "email").split('@').nth(1).unwrap_or("").to_string();
    let found = fetched("trovati");
    let site: Option<&'static str> = match typed("sito0").as_str() {
        "google" => Some("google"),
        "microsoft" => Some("microsoft"),
        _ if has("con password") => None,
        _ => f.as_ref().and_then(|f| f.site),
    };
    let mut c = Card::new(if is_existing {
        tr!("Modifica casella")
    } else if let Some(f) = &f {
        f.label.clone()
    } else if found.is_some() {
        domain.clone()
    } else {
        tr!("Server a mano")
    })
    .back(back);
    c.tab();
    if let Some(f) = f.as_ref().filter(|f| !f.closed.is_empty()) {
        // The server's manager can turn on Google and Microsoft from here.
        let yes = a.p.borrow().io["manager"] == true
            && providers::all(&["google".into(), "microsoft".into()]).iter().any(|y| y.id == f.id && y.site.is_some());
        c.error(if yes {
            tr!("{0} fa entrare solo dal suo sito: prima va configurato su questo server.", f.label)
        } else {
            f.closed.clone()
        });
        if yes {
            c.icon_button("tasto", "", tr!("Configura"), |a| crate::settings::open(a, "accessi"));
        }
        return c.show(a, "casella");
    }
    c.field(
        "email",
        tr!("Indirizzo email"),
        match site {
            Some(k) if !is_existing => tr!("Facoltativo: lo dice {0}", site_sign_in::label(k)),
            _ => tr!("nome@example.com"),
        },
        text_of(&x, "email"),
    );
    if let Some(t) = found.as_ref().filter(|t| t["check"] == true)
        && !has("confermati")
    {
        c.error(tr!("Il dominio {0} indica il server {1}, che è di qualcun altro: la password andrà lì. Continua solo se riconosci il tuo servizio di posta.", domain, text_of(&t["imap"], "host")));
        c.icon_button("tasto2", "", tr!("Lo riconosco"), |a| {
            collect(a);
            set_typed("confermati", "1");
            sign_in(a)
        });
    }
    if let Some(k) = site {
        site_sign_in::push(&mut c, k, site_sign_in::What::Mail, site_data(&x), sign_in, finished);
        if typed("sito0").is_empty() && f.as_ref().is_some_and(|f| f.imap.is_some()) {
            c.icon_button(
                "tasto2",
                "",
                if is_existing { tr!("Resta con la password per le app") } else { tr!("Usa una password per le app") },
                |a| {
                    collect(a);
                    set_typed("con password", "1");
                    sign_in(a)
                },
            );
        }
    } else if !by_hand {
        c.secret(
            "parola",
            if f.as_ref().is_some_and(|f| f.for_app) { tr!("Password per le app") } else { tr!("Password") },
            if is_existing { tr!("Non cambiata") } else { String::new() },
        );
        match &f {
            Some(f) => {
                c.caption(&f.hint);
            }
            None if found.as_ref().is_some_and(|t| t["oauthOnly"] == true) => {
                c.caption(tr!(
                    "Questo servizio non accetta la password normale: creane una “per le app” sul suo sito."
                ));
            }
            _ => {}
        }
        if let Some(l) = f.as_ref().and_then(|f| f.link) {
            c.icon_button("tasto2", "i_link", tr!("Creala qui"), move |_| crate::file::outside(l));
        }
        if let Some(k) = f.as_ref().and_then(|f| f.site) {
            c.icon_button("tasto2", "", tr!("Continua con {0}, senza password", site_sign_in::label(k)), |a| {
                collect(a);
                clear("con password");
                sign_in(a)
            });
        }
    } else {
        for k in ["imap", "smtp"] {
            server(&mut c, &x, k, is_existing)
        }
    }
    if has("dettagli") || by_hand {
        c.tab();
        c.field("displayName", tr!("Il tuo nome (lo vede chi riceve)"), "", text_of(&x, "displayName")).field(
            "name",
            tr!("Nome della casella"),
            tr!("Lavoro"),
            text_of(&x, "name"),
        );
        c.heading(tr!("Colore"));
        let tints: Vec<Color> = themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect();
        let now = tints.iter().position(|t| *t == themes::from_text(text_of(&x, "color")));
        c.tints(tints, now, |a, n| {
            let mut x = collect(a);
            x["color"] = format!("#{:06x}", themes::TINTS[n].1).into();
            put("m", x);
            sign_in(a)
        });
        if site.is_none() {
            c.switch(
                tr!("Salva una copia in Inviati"),
                tr!("(spegnila se lo fa già il servizio)"),
                x["appendSent"] == true,
                |a, yes| {
                    let mut x = collect(a);
                    x["appendSent"] = yes.into();
                    put("m", x);
                    sign_in(a)
                },
            );
            if !by_hand && !text_of(&x["imap"], "host").is_empty() {
                c.caption(format!(
                    "{}  {}:{}\n{}  {}:{}",
                    tr!("In arrivo"),
                    text_of(&x["imap"], "host"),
                    x["imap"]["port"],
                    tr!("In uscita"),
                    text_of(&x["smtp"], "host"),
                    x["smtp"]["port"]
                ))
                .icon_button("tasto2", "", tr!("Cambia"), |a| {
                    collect(a);
                    set_typed("a mano", "1");
                    sign_in(a)
                });
            }
        }
    } else {
        c.icon_button(
            "tasto2",
            "",
            if site.is_some() { tr!("Nome, colore") } else { tr!("Nome, colore e server") },
            |a| {
                collect(a);
                set_typed("dettagli", "1");
                sign_in(a)
            },
        );
    }
    sound(a, &mut c, |a| {
        collect(a);
        sign_in(a)
    });
    c.tab();
    c.mistakes();
    if site.is_none() {
        c.footer_button("tasto2", "", tr!("Prova"), |a| submit(a, true));
    }
    if site.is_none() || is_existing {
        c.footer_button("tasto", "", if is_existing { tr!("Salva") } else { tr!("Collega") }, |a| submit(a, false));
    }
    c.show(a, "casella");
}
fn server(c: &mut Card, x: &Value, k: &'static str, is_existing: bool) {
    let y = &x[k];
    c.tab();
    c.heading(if k == "imap" { tr!("In arrivo (IMAP)") } else { tr!("In uscita (SMTP)") });
    c.field(&format!("{k} host"), tr!("Server"), format!("{k}.example.com"), text_of(y, "host"));
    c.chosen(
        tr!("Cifratura"),
        vec![
            ("tls".into(), "SSL/TLS".into()),
            ("starttls".into(), "STARTTLS".into()),
            ("none".into(), tr!("Nessuna (non sicura)")),
        ],
        text_of(y, "tls"),
        move |a, t| {
            let mut x = collect(a);
            x[k]["tls"] = t.into();
            x[k]["port"] = providers::port(k == "imap", t).into();
            put("m", x);
            sign_in(a)
        },
    );
    if y["tls"] == "none" {
        c.error(tr!("Senza cifratura password e posta viaggiano in chiaro."));
    }
    c.field(&format!("{k} port"), tr!("Porta"), "", &y["port"].to_string()).field(
        &format!("{k} user"),
        tr!("Nome utente"),
        "",
        text_of(y, "user"),
    );
    c.secret(
        &format!("{k} password"),
        tr!("Password"),
        if is_existing {
            tr!("Non cambiata")
        } else if k == "smtp" {
            tr!("Come in arrivo")
        } else {
            String::new()
        },
    );
}
fn to_send(m: &Value, is_existing: bool) -> Value {
    let mut j = m.clone();
    if !is_existing && text_of(&j["smtp"], "password").is_empty() {
        j["smtp"]["password"] = j["imap"]["password"].clone()
    }
    if let Some(o) = j.as_object_mut() {
        o.remove("id");
        o.remove("oauth");
    }
    j
}
fn submit(a: &Rc<App>, try_out: bool) {
    let x = collect(a);
    let no = if !providers::full_address(text_of(&x, "email")) {
        Some(tr!("Scrivi un indirizzo intero, come nome@example.com."))
    } else if fetched("trovati").is_some_and(|t| t["check"] == true) && !has("confermati") {
        Some(tr!("Prima conferma che riconosci il server."))
    } else {
        None
    };
    if let Some(t) = no {
        a.say(&t);
        return sign_in(a);
    }
    let (id, j) = (typed("vecchia"), to_send(&x, is_existing()));
    let (method, route, body) = if try_out {
        let mut y = json!({"account": j});
        if !id.is_empty() {
            y["id"] = id.into()
        }
        ("POST", "api/accounts/test".to_string(), y)
    } else if id.is_empty() {
        ("POST", "api/accounts".into(), j)
    } else {
        ("PUT", format!("api/accounts/{}", crate::api::escape(&id)), j)
    };
    a.say(&if try_out { tr!("Provo…") } else { tr!("Mi collego…") });
    sheet::submit(a, method, route, body, sign_in, move |a, r| {
        if try_out {
            a.say(&tr!("Collegamento riuscito, in arrivo e in uscita."))
        } else {
            set_typed("casella nuova", text_of(&r, "id"));
            finished(a, None)
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    fn x() -> Value {
        json!({
            "id": "1",
            "oauth": null,
            "name": "",
            "email": "",
            "imap": {"host": "", "user": "", "password": "p"},
            "smtp": {"host": "", "user": "altro", "password": ""},
        })
    }
    #[test]
    fn address_and_names() {
        let mut m = x();
        with_email(&mut m, "ada@example.com", false, None);
        assert_eq!(
            (text_of(&m, "name"), text_of(&m["imap"], "user"), text_of(&m["smtp"], "user")),
            ("ada@example.com", "ada@example.com", "altro")
        );
        m["name"] = "Casa".into();
        with_email(&mut m, "ida@example.com", false, None);
        assert_eq!((text_of(&m, "name"), text_of(&m["imap"], "user")), ("Casa", "ida@example.com"));
        with_email(&mut m, "x@example.com", true, None);
        assert_eq!((text_of(&m, "email"), text_of(&m["imap"], "user")), ("x@example.com", "ida@example.com"));
    }
    #[test]
    fn what_is_sent() {
        let j = to_send(&x(), false);
        assert!(j.get("id").is_none() && j["smtp"]["password"] == "p");
        assert_eq!(to_send(&x(), true)["smtp"]["password"], "");
    }
    #[test]
    fn logos() {
        let l = providers::all(&[]);
        let of = |email: &str, host: &str, oauth: Option<&str>| {
            logo(
                &l,
                &crate::state::Mailbox {
                    email: email.into(),
                    imap: json!({"host": host}),
                    oauth: oauth.map(Into::into),
                    ..Default::default()
                },
            )
        };
        assert_eq!(
            (
                of("a@gmail.com", "", None),
                of("a@mio.example", "imap.gmail.com", None),
                of("a@mio.example", "", Some("microsoft")),
                of("a@mio.example", "imap.mio.example", None)
            ),
            ("m_gmail", "m_gmail", "m_microsoft", "i_unread")
        );
    }
    #[test]
    fn every_brand_has_its_picture() {
        for f in providers::all(&[]) {
            let i = brand(f.id);
            assert!(themes::svg(i).is_some(), "{}", f.id)
        }
    }
}
