//! Two-step verification, passkeys, devices, activity and password; the assistants; the sign-ins from Google's and Microsoft's
//! site. As SecuritySettings.tsx, AssistantSettings.tsx and ServerSignIns.tsx. Drawn inside the settings (`settings.rs`).
use crate::{C, more::mailbox_name, app::App, site_sign_in, sheet::{self, Card, Entry, c_e, datum, list, put, n, s, write_down, remove, v}, settings::{sign_ins, assistants, security}, dates};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

fn short(v: &Value) -> String { v.as_str().and_then(dates::instant).map(|t| dates::short(t, chrono::Local::now())).unwrap_or_default() }

// ---- the user's own security ----

pub fn ask(a: &Rc<App>) { for (via, k) in [("api/2fa", "2fa"), ("api/passkeys", "passkey"), ("api/sessions", "sessioni"), ("api/security-events", "eventi")] { sheet::ask(a, via, k, security) } }
/// From the user agent to "Firefox su Windows".
fn device(ua: &str) -> String {
    let c = |l: &[&str]| l.iter().any(|x| ua.contains(x));
    let b = if c(&["PostaApp/"]) { "App" } else if c(&["Edg/"]) { "Edge" } else if c(&["OPR/"]) { "Opera" } else if c(&["Firefox/", "FxiOS"]) { "Firefox" } else if c(&["Chrome/", "CriOS"]) { "Chrome" } else if c(&["Safari/"]) { "Safari" } else { "" };
    let o = if c(&["Android"]) { "Android".into() } else if c(&["iPhone", "iPad"]) { tr!("iPhone o iPad") } else if c(&["Windows"]) { "Windows".into() } else if c(&["Mac OS X"]) { "Mac".into() } else if c(&["Linux"]) { "Linux".into() } else { String::new() };
    match (b.is_empty(), o.is_empty()) { (false, false) => tr!("{0} su {1}", b, o), (false, true) => b.into(), (true, false) => o, _ => tr!("Dispositivo sconosciuto") }
}
fn event(k: &str) -> String {
    match k {
        "login" => tr!("Accesso con la password"), "passkey-login" => tr!("Accesso con passkey"), "app-login" => tr!("Accesso dell'app dal browser"), "recovery-login" => tr!("Accesso con un codice di recupero"), "registered" => tr!("Utente creato"), "wrong-password" => tr!("Password sbagliata"),
        "wrong-code-once" => tr!("Password giusta, codice sbagliato"), "wrong-code" => tr!("Password giusta, codice sbagliato più volte"), "login-blocked" => tr!("Troppi tentativi: accesso bloccato per un po'"), "password-changed" => tr!("Password cambiata"), "sessions-closed" => tr!("Altri dispositivi scollegati"),
        "2fa-on" => tr!("Verifica in due passaggi attivata"), "2fa-off" => tr!("Verifica in due passaggi disattivata"), "passkey-added" => tr!("Passkey aggiunta"), "passkey-removed" => tr!("Passkey tolta"), "assistant-added" => tr!("Assistente collegato"), "assistant-removed" => tr!("Assistente scollegato"), "reset" => tr!("Accesso reimpostato dal server"),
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
    c.tab(); c.heading(tr!("Verifica in due passaggi"));
    c.error(v("errore 2fa"));
    if let Some(j) = datum("2fa") {
        let yes = j["enabled"] == true;
        let mut t = if yes { tr!("Attiva. Codici di recupero rimasti: {0}.", n(&j, "recoveryCodes")) } else { tr!("Non attiva: chi scopre la password entra nella tua posta.") };
        if yes && n(&j, "recoveryCodes") <= 2 { t += " "; t += &tr!("Sono quasi finiti: disattivala e riattivala per averne di nuovi.") }
        c.entry(Entry::of(t).glyph(if yes { "i_shield" } else { "i_shield_warning" }).tint(if yes { k.get_successo() } else { k.get_danger() }).with("", if yes { tr!("Disattiva") } else { tr!("Attiva") }, move |a| { sheet::open(a, "due"); if yes { turn_off(a) } else { turn_on(a) } }));
    }
    if let Some(j) = datum("passkey").filter(|j| j["available"] == true) {
        c.tab(); c.heading(tr!("Impronta, volto o PIN (passkey)")).caption(tr!("Entri dal browser senza scrivere la password: con Face ID su iPhone, l'impronta sul telefono, Windows Hello sul PC. Vale anche al posto del codice di verifica."));
        for p in list(&j["passkeys"]) {
            let (id, label) = (s(&p, "id").to_string(), s(&p, "name").to_string());
            c.entry(Entry::of(&label).glyph("i_fingerprint").hint(format!("{} · {}", tr!("creata il {0}", short(&p["createdAt"])), if p["lastUsed"].is_string() { tr!("usata il {0}", short(&p["lastUsed"])) } else { tr!("mai usata") })).with("i_delete", tr!("Togli"), move |a| { let id = id.clone(); a.ask(&tr!("Togli"), &tr!("Togliere la passkey “{0}”?", label), &tr!("Togli"), true, move |a| sheet::submit(a, "DELETE", format!("api/passkeys/{}", crate::api::q(&id)), Value::Null, security, |a, _| ask(a))) }));
        }
        c.icon_button("tasto2", "i_fingerprint", tr!("Aggiungi questo dispositivo"), |a| if let Some(u) = a.store.load().url().and_then(|u| u.join("?settings=sicurezza").ok()) { crate::file::outside(u.as_str()) });
    }
    c.tab(); c.heading(tr!("Dispositivi collegati")).error(v("errore sessioni"));
    let l = list(&datum("sessioni").unwrap_or_default());
    for x in &l {
        let here = x["current"] == true;
        let mut r = Entry::of(device(s(x, "userAgent"))).glyph(if s(x, "userAgent").contains("Android") || s(x, "userAgent").contains("iPhone") { "i_phone" } else { "i_computer" }).hint(format!("{} · {}", s(x, "ip"), tr!("usato {0}", short(&x["lastUsed"]))));
        if here { r = r.value(tr!("questo")) } else { let id = s(x, "id").to_string(); r = r.with("i_leave", tr!("Scollega"), move |a| sheet::submit(a, "DELETE", format!("api/sessions/{}", crate::api::q(&id)), Value::Null, security, |a, _| ask(a))) }
        c.entry(r);
    }
    if l.iter().filter(|x| x["current"] != true).count() > 1 { c.icon_button("rosso", "", tr!("Scollega tutti gli altri"), |a| sheet::submit(a, "POST", "api/sessions/revoke-others".into(), Value::Null, security, |a, _| ask(a))); }
    c.tab(); c.heading(tr!("Attività recente")).caption(tr!("Accessi e modifiche alla sicurezza. Se una riga non ti torna, cambia la password: scollega tutti gli altri.")).error(v("errore eventi"));
    let l = list(&datum("eventi").unwrap_or_default());
    let all = c_e("tutti");
    if l.is_empty() && datum("eventi").is_some() { c.caption(tr!("Ancora niente.")); }
    for e in l.iter().take(if all { usize::MAX } else { 6 }) {
        let mut hint = vec![short(&e["at"])];
        if !s(e, "userAgent").is_empty() { hint.push(device(s(e, "userAgent"))) }
        hint.push(s(e, "ip").into()); hint.retain(|t| !t.is_empty());
        let t = event(s(e, "kind")) + &if s(e, "detail").is_empty() { String::new() } else { format!(" · {}", s(e, "detail")) };
        c.entry(Entry::of(t).hint(hint.join(" · ")).glyph(if e["failed"] == true { "i_warning" } else { "i_done" }).tint(if e["failed"] == true { k.get_danger() } else { k.get_muted() }));
    }
    if !all && l.len() > 6 { c.icon_button("tasto2", "", tr!("Mostra tutto"), |a| { write_down("tutti", "1"); security(a) }); }
    c.tab(); c.heading(tr!("Cambia password"));
    c.secret("ora", tr!("Password attuale"), "").secret("nuova", tr!("Password nuova (almeno {0} caratteri)", 8), "").secret("ancora", tr!("Ripeti la password nuova"), "");
    c.icon_button("tasto2", "", tr!("Cambia password"), |a| {
        if v("nuova") != v("ancora") { return a.of(&tr!("Le due password nuove non coincidono")) }
        sheet::submit(a, "PUT", "api/password".into(), json!({"current": v("ora"), "next": v("nuova")}), security, |a, _| { for k in ["ora", "nuova", "ancora"] { remove(k) } a.of(&tr!("Password cambiata. Gli altri dispositivi devono rientrare.")); ask(a) });
    });
}
fn come_back(a: &Rc<App>) { crate::settings::open(a, "sicurezza") }
fn turn_on(a: &Rc<App>) {
    let mut c = Card::new(tr!("Verifica in due passaggi")).back(come_back);
    c.tab();
    if let Some(l) = datum("recupero") {
        let l = list(&l).iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>().join("\n");
        c.heading(tr!("Verifica attiva.")).caption(tr!("Salva questi codici di recupero fuori da qui: ognuno vale una volta sola, se perdi il telefono. Non li rivedrai più.")).copy(l);
        c.below("tasto", "", tr!("Li ho salvati"), come_back);
    } else if let Some(j) = datum("segreto") {
        c.caption(tr!("Inquadra il quadrato con l’app di verifica del telefono (per esempio Aegis), poi scrivi le sei cifre.")).tile(s(&j, "uri")).caption(tr!("Oppure copia lì questo codice:")).copy(s(&j, "secret")).field_submit("codice", tr!("Codice a sei cifre"), "", "", confirm).mistakes();
        c.below("tasto", "", tr!("Attiva"), confirm);
    } else {
        let via = |a: &Rc<App>| sheet::submit(a, "POST", "api/2fa/setup".into(), json!({"password": v("password")}), turn_on, |_, r| put("segreto", r));
        c.secret("password", tr!("La tua password"), "").mistakes(); c.below("tasto", "", tr!("Continua"), via);
    }
    c.show(a, "due");
}
fn confirm(a: &Rc<App>) { sheet::submit(a, "POST", "api/2fa/enable".into(), json!({"code": v("codice").trim()}), turn_on, |a, r| { a.p.borrow_mut().io["twoFactor"] = true.into(); put("recupero", r["recoveryCodes"].clone()) }) }
fn turn_off(a: &Rc<App>) {
    let mut c = Card::new(tr!("Verifica in due passaggi")).back(come_back);
    c.tab(); c.secret("password", tr!("La tua password"), "").field("codice", tr!("Codice di verifica o di recupero"), "", "").mistakes();
    c.below("rosso", "", tr!("Disattiva"), |a| sheet::submit(a, "POST", "api/2fa/disable".into(), json!({"password": v("password"), "code": v("codice").trim()}), turn_off, |a, _| { a.p.borrow_mut().io["twoFactor"] = false.into(); come_back(a) }));
    c.show(a, "due");
}

// ---- assistants ----

fn grants() -> [(&'static str, String, String); 6] {
    [("mail:read", tr!("Leggere la posta"), String::new()), ("mail:organize", tr!("Riordinarla"), tr!("segna, archivia, sposta, cestina; mai elimina per sempre")), ("mail:draft", tr!("Preparare bozze"), tr!("le rileggi e le spedisci tu")),
        ("mail:send", tr!("Spedire da solo"), tr!("ricevi un avviso e hai un minuto per fermarlo")), ("calendar:read", tr!("Leggere i calendari"), String::new()), ("calendar:write", tr!("Creare e cambiare eventi"), String::new())]
}
pub fn ask_assistants(a: &Rc<App>) { sheet::ask(a, "api/assistants", "assistenti", assistants); sheet::ask(a, "api/assistants/activity", "registro", assistants) }
pub fn assistant_cards(a: &Rc<App>, c: &mut Card) {
    c.tab(); c.caption(tr!("Un assistente come Claude può leggere la tua posta e i calendari, solo con i permessi che scegli tu. Quello che legge arriva a chi lo gestisce: per Claude, ad Anthropic.")).error(v("errore assistenti"));
    let j = datum("assistenti").unwrap_or_default();
    for t in list(&j["tokens"]) {
        let p = grants();
        let can = list(&t["scopes"]).iter().filter_map(|k| p.iter().find(|x| k == x.0).map(|x| x.1.clone())).collect::<Vec<_>>().join(" · ");
        let mailboxes = t["accounts"].as_array().map_or_else(|| tr!("Tutte le caselle"), |l| l.iter().filter_map(|x| x.as_str()).map(|x| mailbox_name(a, x)).collect::<Vec<_>>().join(", "));
        let expires = match t["expiresAt"].as_str().and_then(dates::instant) { None => tr!("senza scadenza"), Some(x) if x < chrono::Local::now().timestamp_millis() => tr!("scaduta"), Some(_) => tr!("scade il {0}", short(&t["expiresAt"])) };
        let used_one = if t["lastUsed"].is_string() { tr!("usata {0} da {1}", short(&t["lastUsed"]), s(&t, "lastIp")) } else { tr!("mai usata") };
        let (id, label) = (s(&t, "id").to_string(), s(&t, "name").to_string());
        c.entry(Entry::of(&label).glyph("i_assistant").hint(format!("{can}\n{mailboxes} · {expires} · {used_one}")).with("", tr!("Scollega"), move |a| { let id = id.clone(); a.ask(&tr!("Scollega"), &tr!("Scollegare {0}?", label), &tr!("Scollega"), true, move |a| sheet::submit(a, "DELETE", format!("api/assistants/{}", crate::api::q(&id)), Value::Null, assistants, |a, _| ask_assistants(a))) }));
    }
    let url = s(&j, "url").to_string();
    c.icon_button("tasto2", "i_assistant", tr!("Collega un assistente"), move |a| { sheet::open(a, "assistente"); write_down("url", &url); for k in ["mail:read", "mail:draft", "calendar:read", "tutte"] { write_down(k, "1") } write_down("giorni", "90"); newer(a) });
    let direct = a.p.borrow().preference("assistantDirect").clone();
    if !direct.is_null() { c.tab(); c.yes(tr!("Risposta diretta"), tr!("Il testo che chiedi all'assistente finisce subito nel messaggio, senza ripassare dalla sua chat; con “Annulla” torna il tuo. Spenta, Posta te lo propone e decidi tu. Non parte mai niente da solo."), direct == true, |a, yes| a.set_preference("assistantDirect", yes.into(), assistants)); }
    let l = list(&datum("registro").unwrap_or_default());
    if !l.is_empty() { c.tab(); c.heading(tr!("Che cosa hanno fatto")); for e in l.iter().take(20) { let t = [s(e, "tool"), s(e, "detail")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "); c.entry(Entry::of(t).hint([s(e, "assistant").to_string(), s(e, "mailbox").to_string(), short(&e["at"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "))); } }
}
fn spin(k: &str, yes: bool) { if yes { write_down(k, "1") } else { remove(k) } }
fn newer(a: &Rc<App>) {
    let come_back = |a: &Rc<App>| crate::settings::open(a, "assistenti");
    let mut c = Card::new(tr!("Collega un assistente")).back(come_back);
    if let Some(t) = datum("gettone") {
        c.tab(); c.heading(tr!("Fatto. Copia la chiave adesso: non la rivedrai più.")).copy(s(&t, "token")).caption(tr!("Indirizzo")).copy(v("url"));
        c.caption(tr!("Su claude.ai: Connettori, «Aggiungi connettore personalizzato», incolla l'indirizzo e scegli «API key» con la chiave. Se non c'è, scegli «No sign-in» e fra le «Request headers» metti {0} con valore {1}, uno spazio e la chiave.", "Authorization", "Bearer"));
        c.below("tasto", "", tr!("L'ho copiata"), come_back);
        return c.show(a, "assistente");
    }
    c.tab(); c.field("nome", tr!("Nome"), "", "Claude");
    c.tab(); c.heading(tr!("Può"));
    for (k, t, hint) in grants() { c.yes(t, hint, c_e(k), move |a, yes| { spin(k, yes); newer(a) }); }
    if c_e("mail:send") { c.error(tr!("Attenzione: una mail scritta apposta può provare a dare ordini all'assistente. Con questo permesso potrebbe spedire a tuo nome. Le bozze sono più sicure.")); }
    let mailboxes: Vec<(String, String)> = a.p.borrow().mailboxes.iter().map(|c| (c.id.clone(), c.view().to_string())).collect();
    if mailboxes.len() > 1 {
        c.tab(); c.heading(tr!("Caselle")).yes(tr!("Tutte, anche quelle che aggiungerai"), "", c_e("tutte"), |a, yes| { spin("tutte", yes); newer(a) });
        if !c_e("tutte") { for (id, n) in &mailboxes { let k = format!("casella {id}"); c.yes(n, "", c_e(&k), move |a, yes| { spin(&k, yes); newer(a) }); } }
    }
    c.tab(); c.chosen(tr!("Vale per"), vec![("30".into(), tr!("30 giorni")), ("90".into(), tr!("3 mesi")), ("365".into(), tr!("Un anno")), ("".into(), tr!("Senza scadenza"))], &v("giorni"), |a, k| { write_down("giorni", k); newer(a) });
    c.secret("password", tr!("La tua password di Posta"), "").mistakes();
    c.below("tasto", "", tr!("Crea la chiave"), move |a| {
        let chosen_ones: Vec<&str> = grants().iter().map(|p| p.0).filter(|k| c_e(k)).collect();
        let its: Vec<&String> = mailboxes.iter().map(|c| &c.0).filter(|id| c_e(&format!("casella {id}"))).collect();
        if chosen_ones.is_empty() || !c_e("tutte") && its.is_empty() { return a.of(&tr!("Scegli almeno un permesso e una casella.")) }
        sheet::submit(a, "POST", "api/assistants".into(), json!({"name": v("nome").trim(), "scopes": chosen_ones, "accounts": if c_e("tutte") { Value::Null } else { json!(its) }, "days": v("giorni").parse::<u32>().ok(), "password": v("password")}), newer, |_, r| put("gettone", r));
    });
    c.show(a, "assistente");
}

// ---- Google's and Microsoft's sign-ins, set once by the server's manager ----

pub fn ask_sign_ins(a: &Rc<App>) { sheet::ask(a, "api/server/oauth", "accessi", sign_ins); sheet::ask(a, "api/calendars", "calendari", sign_ins); sheet::ask(a, "api/drives/check", "drive", sign_ins) }
pub fn id_microsoft(t: &str) -> bool { let p: Vec<&str> = t.trim().split('-').collect(); p.iter().map(|x| x.len()).eq([8, 4, 4, 4, 12]) && p.iter().all(|x| x.bytes().all(|b| b.is_ascii_hexdigit())) }
/// The JSON file of a "Web application" client, exactly as Google gives it.
pub fn read_google(caption: &str, way_back: &str) -> Result<(String, String), String> {
    let w = serde_json::from_str::<Value>(caption).unwrap_or_default()["web"].clone();
    if s(&w, "client_id").is_empty() || s(&w, "client_secret").is_empty() { return Err(tr!("Non è il file giusto: serve il JSON di un client «Applicazione web», con il segreto.")) }
    if !list(&w["redirect_uris"]).iter().any(|u| u == way_back) { return Err(tr!("In questo client manca l'URI di reindirizzamento {0}: aggiungilo su Google e scarica di nuovo il file.", way_back)) }
    Ok((s(&w, "client_id").into(), s(&w, "client_secret").into()))
}
/// Google's client IDs start with the project number: the links open the right project, not the last one used.
fn api_google(which: &str, client: &str) -> String {
    let p = client.split('-').next().filter(|p| client.contains('-') && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    format!("https://console.cloud.google.com/apis/library/{which}.googleapis.com{}", p.map(|p| format!("?project={p}")).unwrap_or_default())
}
fn changed(a: &Rc<App>, l: Value) { put("accessi", l); for k in ["aperto", "client", "segreto"] { remove(k) } let api = a.api.clone(); a.run(async move { api.load("api/me").await }, |a, r| { if let Ok(v) = r { a.p.borrow_mut().io = v } if sheet::here("impostazioni/accessi") { sign_ins(a) } }); ask_sign_ins(a) }
pub fn sign_in_cards(a: &Rc<App>, c: &mut Card) {
    let k = a.f.global::<C>();
    c.error(v("errore accessi")); c.mistakes();
    for x in list(&datum("accessi").unwrap_or_default()) {
        let who: &'static str = if x["provider"] == "google" { "google" } else { "microsoft" };
        let google = who == "google";
        let client = s(&x, "clientId").to_string();
        let lit = !client.is_empty();
        let calendar_missing = google && lit && datum("calendari").is_some_and(|l| !list(&l).iter().any(|f| f["kind"] == "google"));
        let drive = datum("drive").map(|d| s(&d, "google").to_string()).unwrap_or_default();
        let drive_missing = google && lit && (drive == "off" || drive == "missing");
        let (status, tint) = if calendar_missing { (tr!("Acceso, manca il calendario"), k.get_notification()) } else if drive_missing { (tr!("Acceso, manca Google Drive"), k.get_notification()) } else if lit { (tr!("Acceso"), k.get_successo()) } else { (tr!("Da configurare"), k.get_notification()) };
        c.tab(); c.entry(Entry::of(if google { tr!("Google (Gmail e calendari)") } else { tr!("Microsoft (Outlook, Hotmail, 365)") }).glyph(if google { "i_google" } else { "i_microsoft" }).hint(status).tint(tint));
        let opens = |c: &mut Card, t: String, u: String| { c.entry(Entry::of(t).glyph("i_link").tap(move |_| crate::file::outside(&u))); };
        if calendar_missing {
            c.caption(tr!("L’accesso per la posta è a posto, ma per vedere e modificare gli appuntamenti servono altri tre passi:"));
            for (q, n) in [("calendar-json", "Google Calendar API"), ("caldav", "CalDAV API")] { opens(c, tr!("Apri {0} e premi «Abilita».", n), api_google(q, &client)) }
            c.caption(tr!("Aspetta un paio di minuti, poi collega Google da Calendario, «Gestisci i calendari»: scegli il tuo account e lascia tutte le spunte."));
        }
        if drive_missing {
            c.caption(tr!("Serve per mandare con un link i file troppo grandi per una mail:"));
            opens(c, tr!("Apri {0} e premi «Abilita».", "Google Drive API"), api_google("drive", &client));
            if drive == "off" { c.caption(tr!("Aspetta un paio di minuti, poi premi «Ricontrolla».")).icon_button("tasto2", "i_refresh", tr!("Ricontrolla"), |a| sheet::ask(a, "api/drives/check", "drive", sign_ins)); }
            else { site_sign_in::push(c, "google", site_sign_in::What::File, json!({"email": "", "displayName": "", "color": ""}), sign_ins, |a, t| { if let Some(t) = t { a.of(&t) } ask_sign_ins(a) }); }
        }
        if lit {
            if x["fixed"] == true { c.caption(tr!("Deciso dalla configurazione del server.")); }
            else { c.icon_button("rosso", "", tr!("Spegni"), move |a| a.ask(&tr!("Spegni"), &tr!("Spegnere l'accesso con {0}? Per riaccenderlo servono di nuovo i dati dell'app.", site_sign_in::label(who)), &tr!("Spegni"), true, move |a| sheet::submit(a, "DELETE", format!("api/server/oauth/{who}"), Value::Null, sign_ins, changed))); }
            continue;
        }
        c.caption(if google { tr!("Senza, le caselle Gmail si collegano solo con una password per le app, e i calendari di Google solo in lettura.") } else { tr!("Senza, le caselle Outlook, Hotmail e Microsoft 365 non si possono collegare: Microsoft non accetta più le password.") });
        if v("aperto") != who { c.icon_button("tasto2", "", tr!("Configura"), move |a| { for k in ["client", "segreto", "errore"] { remove(k) } write_down("aperto", who); sign_ins(a) }); continue }
        let way_back = s(&x, "redirect").to_string();
        if google {
            opens(c, "1. ".to_string() + &tr!("Apri {0}, crea un progetto e premi «Inizia». Nome: Posta. Email: la tua. Pubblico: Esterno.", "Google Auth Platform"), "https://console.cloud.google.com/auth/overview".into());
            c.caption("2. ".to_string() + &tr!("In «Branding», senza logo, metti nell'ordine la pagina iniziale, la privacy e i termini qui sotto. Come dominio autorizzato va il tuo, senza la parte prima (example.com)."));
            let base = way_back.split("/auth/").next().unwrap_or("").to_string();
            for p in ["informazioni", "privacy", "condizioni"] { c.copy(format!("{base}/{p}")); }
            c.caption("3. ".to_string() + &tr!("In «Pubblico» premi «Pubblica app»: finché resta in prova, Google scollega le caselle ogni 7 giorni."));
            c.caption("4. ".to_string() + &tr!("In «Client» crea un client di tipo «Applicazione web» con questo URI di reindirizzamento:")).copy(&way_back);
            c.caption("5. ".to_string() + &tr!("Scarica subito il file JSON, perché Google mostra il segreto una volta sola, e caricalo qui sotto. Poi cancellalo dal dispositivo."));
            for (q, n) in [("calendar-json", "Google Calendar API"), ("caldav", "CalDAV API"), ("drive", "Google Drive API")] { opens(c, tr!("Apri {0} e premi «Abilita».", n), api_google(q, "")) }
            { let r = way_back.clone(); c.icon_button("tasto2", "i_text", tr!("Carica il file JSON"), move |a| { let r = r.clone(); a.run(async move { Ok(match rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]).pick_file().await { Some(f) => Some(f.read().await), None => None }) }, move |a, b| if let Ok(Some(b)) = b { match read_google(&String::from_utf8_lossy(&b), &r) { Ok((i, t)) => { write_down("client", i); write_down("segreto", t); remove("errore") } Err(e) => write_down("errore", e) } sign_ins(a) }) }); }
            c.field("client", tr!("ID client"), "", "").secret("segreto", tr!("Segreto del client"), "");
        } else {
            opens(c, "1. ".to_string() + &tr!("Apri {0} e premi «Nuova registrazione».", tr!("Entra, Registrazioni app")), "https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade".into());
            c.caption("2. ".to_string() + &tr!("Compila il modulo così, poi premi «Registra»:"));
            for (n, x) in [(tr!("Nome"), "Posta".into()), (tr!("Tipi di account supportati"), tr!("Qualsiasi tenant Entra ID + account Microsoft personali")), (tr!("URI di reindirizzamento, la tendina"), tr!("Client pubblico/nativo (per dispositivi mobili e desktop)"))] { c.caption(format!("{n}: {x}")); }
            c.caption(tr!("URI di reindirizzamento, l'indirizzo")).copy(&way_back);
            c.caption("3. ".to_string() + &tr!("Nella pagina che si apre copia «ID applicazione (client)» e incollalo qui sotto. Non servono né un segreto né le «Autorizzazioni API»: Posta le chiede quando colleghi la casella."));
            c.field("client", tr!("ID applicazione"), "00000000-0000-0000-0000-000000000000", "");
        }
        c.icon_button("tasto", "", tr!("Accendi"), move |a| {
            let (i, t) = (v("client").trim().to_string(), v("segreto").trim().to_string());
            if if google { i.is_empty() || t.is_empty() } else { !id_microsoft(&i) } { return a.of(&tr!("Manca qualcosa: ricontrolla i campi.")) }
            sheet::submit(a, "PUT", format!("api/server/oauth/{who}"), json!({"clientId": i, "secret": if google { t } else { String::new() }}), sign_ins, changed);
        });
        c.icon_button("tasto2", "", tr!("Annulla"), |a| { remove("aperto"); sign_ins(a) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn who_is_linked() {
        assert_eq!(device("Mozilla/5.0 (Windows NT 10.0) Chrome/120 Safari/537 Edg/120"), "Edge su Windows");
        assert_eq!((device(&crate::api::agent()).split(' ').next(), device("curl")), (Some("App"), "Dispositivo sconosciuto".into()));
    }
    #[test]
    fn server_sign_ins() {
        assert!(id_microsoft(" 12345678-1234-ABCD-1234-1234567890ab ") && !id_microsoft("12345678-1234-1234-1234-1234567890ag") && !id_microsoft(""));
        let r = "https://posta.example.com/auth/google/callback";
        let j = |u: &str| json!({"web": {"client_id": "12-x", "client_secret": "s", "redirect_uris": [u]}}).to_string();
        assert_eq!(read_google(&j(r), r), Ok(("12-x".into(), "s".into())));
        assert!(read_google(&j("https://altro.example"), r).is_err() && read_google("{\"installed\":{}}", r).is_err() && read_google("boh", r).is_err());
        assert!(api_google("drive", "12-x").ends_with("?project=12") && api_google("drive", "").ends_with(".com") && api_google("drive", "ab-c").ends_with(".com"));
    }
    #[test]
    fn every_grant_has_a_name() { for (k, n, _) in grants() { assert!(k.contains(':') && !n.is_empty()) } }
}
