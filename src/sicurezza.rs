//! Two-step verification, passkeys, devices, activity and password; the assistants; the sign-ins from Google's and Microsoft's
//! site. As SecuritySettings.tsx, AssistantSettings.tsx and ServerSignIns.tsx. Drawn inside the settings (`impostazioni.rs`).
use crate::{C, altro::nome_casella, app::App, dal_sito, foglio::{self, Carta, Voce, c_e, dato, lista, metti, n, s, scrivi, togli, v}, impostazioni::{accessi, assistenti, sicurezza}, tempo};
use serde_json::{Value, json};
use slint::ComponentHandle;
use std::rc::Rc;

fn breve(v: &Value) -> String { v.as_str().and_then(tempo::istante).map(|t| tempo::breve(t, chrono::Local::now())).unwrap_or_default() }

// ---- the user's own security ----

pub fn chiedi(a: &Rc<App>) { for (via, k) in [("api/2fa", "2fa"), ("api/passkeys", "passkey"), ("api/sessions", "sessioni"), ("api/security-events", "eventi")] { foglio::chiedi(a, via, k, sicurezza) } }
/// From the user agent to "Firefox su Windows".
fn dispositivo(ua: &str) -> String {
    let c = |l: &[&str]| l.iter().any(|x| ua.contains(x));
    let b = if c(&["PostaApp/"]) { "App" } else if c(&["Edg/"]) { "Edge" } else if c(&["OPR/"]) { "Opera" } else if c(&["Firefox/", "FxiOS"]) { "Firefox" } else if c(&["Chrome/", "CriOS"]) { "Chrome" } else if c(&["Safari/"]) { "Safari" } else { "" };
    let o = if c(&["Android"]) { "Android".into() } else if c(&["iPhone", "iPad"]) { tr!("iPhone o iPad") } else if c(&["Windows"]) { "Windows".into() } else if c(&["Mac OS X"]) { "Mac".into() } else if c(&["Linux"]) { "Linux".into() } else { String::new() };
    match (b.is_empty(), o.is_empty()) { (false, false) => tr!("{0} su {1}", b, o), (false, true) => b.into(), (true, false) => o, _ => tr!("Dispositivo sconosciuto") }
}
fn evento(k: &str) -> String {
    match k {
        "login" => tr!("Accesso con la password"), "passkey-login" => tr!("Accesso con passkey"), "app-login" => tr!("Accesso dell'app dal browser"), "recovery-login" => tr!("Accesso con un codice di recupero"), "registered" => tr!("Utente creato"), "wrong-password" => tr!("Password sbagliata"),
        "wrong-code-once" => tr!("Password giusta, codice sbagliato"), "wrong-code" => tr!("Password giusta, codice sbagliato più volte"), "login-blocked" => tr!("Troppi tentativi: accesso bloccato per un po'"), "password-changed" => tr!("Password cambiata"), "sessions-closed" => tr!("Altri dispositivi scollegati"),
        "2fa-on" => tr!("Verifica in due passaggi attivata"), "2fa-off" => tr!("Verifica in due passaggi disattivata"), "passkey-added" => tr!("Passkey aggiunta"), "passkey-removed" => tr!("Passkey tolta"), "assistant-added" => tr!("Assistente collegato"), "assistant-removed" => tr!("Assistente scollegato"), "reset" => tr!("Accesso reimpostato dal server"), k => k.into(),
    }
}
pub fn schede(a: &Rc<App>, c: &mut Carta) {
    let k = a.f.global::<C>();
    c.scheda(); c.titolo(tr!("Verifica in due passaggi"));
    c.errore(v("errore 2fa"));
    if let Some(j) = dato("2fa") {
        let si = j["enabled"] == true;
        let mut t = if si { tr!("Attiva. Codici di recupero rimasti: {0}.", n(&j, "recoveryCodes")) } else { tr!("Non attiva: chi scopre la password entra nella tua posta.") };
        if si && n(&j, "recoveryCodes") <= 2 { t += " "; t += &tr!("Sono quasi finiti: disattivala e riattivala per averne di nuovi.") }
        c.voce(Voce::di(t).icona(if si { "i_scudo" } else { "i_scudo_attento" }).tinta(if si { k.get_successo() } else { k.get_pericolo() }).con("", if si { tr!("Disattiva") } else { tr!("Attiva") }, move |a| { foglio::apri(a, "due"); if si { spegni(a) } else { accendi(a) } }));
    }
    if let Some(j) = dato("passkey").filter(|j| j["available"] == true) {
        c.scheda(); c.titolo(tr!("Impronta, volto o PIN (passkey)")).testo(tr!("Entri dal browser senza scrivere la password: con Face ID su iPhone, l'impronta sul telefono, Windows Hello sul PC. Vale anche al posto del codice di verifica."));
        for p in lista(&j["passkeys"]) {
            let (id, nome) = (s(&p, "id").to_string(), s(&p, "name").to_string());
            c.voce(Voce::di(&nome).icona("i_impronta").nota(format!("{} · {}", tr!("creata il {0}", breve(&p["createdAt"])), if p["lastUsed"].is_string() { tr!("usata il {0}", breve(&p["lastUsed"])) } else { tr!("mai usata") })).con("i_elimina", tr!("Togli"), move |a| { let id = id.clone(); a.chiedi(&tr!("Togli"), &tr!("Togliere la passkey “{0}”?", nome), &tr!("Togli"), true, move |a| foglio::manda(a, "DELETE", format!("api/passkeys/{}", crate::api::q(&id)), Value::Null, sicurezza, |a, _| chiedi(a))) }));
        }
        c.tasto("tasto2", "i_impronta", tr!("Aggiungi questo dispositivo"), |a| if let Some(u) = a.dati.leggi().url().and_then(|u| u.join("?settings=sicurezza").ok()) { crate::file::fuori(u.as_str()) });
    }
    c.scheda(); c.titolo(tr!("Dispositivi collegati")).errore(v("errore sessioni"));
    let l = lista(&dato("sessioni").unwrap_or_default());
    for x in &l {
        let qui = x["current"] == true;
        let mut r = Voce::di(dispositivo(s(x, "userAgent"))).icona(if s(x, "userAgent").contains("Android") || s(x, "userAgent").contains("iPhone") { "i_telefono" } else { "i_computer" }).nota(format!("{} · {}", s(x, "ip"), tr!("usato {0}", breve(&x["lastUsed"]))));
        if qui { r = r.valore(tr!("questo")) } else { let id = s(x, "id").to_string(); r = r.con("i_esci", tr!("Scollega"), move |a| foglio::manda(a, "DELETE", format!("api/sessions/{}", crate::api::q(&id)), Value::Null, sicurezza, |a, _| chiedi(a))) }
        c.voce(r);
    }
    if l.iter().filter(|x| x["current"] != true).count() > 1 { c.tasto("rosso", "", tr!("Scollega tutti gli altri"), |a| foglio::manda(a, "POST", "api/sessions/revoke-others".into(), Value::Null, sicurezza, |a, _| chiedi(a))); }
    c.scheda(); c.titolo(tr!("Attività recente")).testo(tr!("Accessi e modifiche alla sicurezza. Se una riga non ti torna, cambia la password: scollega tutti gli altri.")).errore(v("errore eventi"));
    let l = lista(&dato("eventi").unwrap_or_default());
    let tutti = c_e("tutti");
    if l.is_empty() && dato("eventi").is_some() { c.testo(tr!("Ancora niente.")); }
    for e in l.iter().take(if tutti { usize::MAX } else { 6 }) {
        let mut nota = vec![breve(&e["at"])];
        if !s(e, "userAgent").is_empty() { nota.push(dispositivo(s(e, "userAgent"))) }
        nota.push(s(e, "ip").into()); nota.retain(|t| !t.is_empty());
        let t = evento(s(e, "kind")) + &if s(e, "detail").is_empty() { String::new() } else { format!(" · {}", s(e, "detail")) };
        c.voce(Voce::di(t).nota(nota.join(" · ")).icona(if e["failed"] == true { "i_attento" } else { "i_fatto" }).tinta(if e["failed"] == true { k.get_pericolo() } else { k.get_tenue() }));
    }
    if !tutti && l.len() > 6 { c.tasto("tasto2", "", tr!("Mostra tutto"), |a| { scrivi("tutti", "1"); sicurezza(a) }); }
    c.scheda(); c.titolo(tr!("Cambia password"));
    c.segreto("ora", tr!("Password attuale"), "").segreto("nuova", tr!("Password nuova (almeno {0} caratteri)", 8), "").segreto("ancora", tr!("Ripeti la password nuova"), "");
    c.tasto("tasto2", "", tr!("Cambia password"), |a| {
        if v("nuova") != v("ancora") { return a.di(&tr!("Le due password nuove non coincidono")) }
        foglio::manda(a, "PUT", "api/password".into(), json!({"current": v("ora"), "next": v("nuova")}), sicurezza, |a, _| { for k in ["ora", "nuova", "ancora"] { togli(k) } a.di(&tr!("Password cambiata. Gli altri dispositivi devono rientrare.")); chiedi(a) });
    });
}
fn torna(a: &Rc<App>) { crate::impostazioni::apri(a, "sicurezza") }
fn accendi(a: &Rc<App>) {
    let mut c = Carta::nuova(tr!("Verifica in due passaggi")).indietro(torna);
    c.scheda();
    if let Some(l) = dato("recupero") {
        let l = lista(&l).iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>().join("\n");
        c.titolo(tr!("Verifica attiva.")).testo(tr!("Salva questi codici di recupero fuori da qui: ognuno vale una volta sola, se perdi il telefono. Non li rivedrai più.")).copia(l);
        c.sotto("tasto", "", tr!("Li ho salvati"), torna);
    } else if let Some(j) = dato("segreto") {
        c.testo(tr!("Inquadra il quadrato con l’app di verifica del telefono (per esempio Aegis), poi scrivi le sei cifre.")).quadretto(s(&j, "uri")).testo(tr!("Oppure copia lì questo codice:")).copia(s(&j, "secret")).campo_invio("codice", tr!("Codice a sei cifre"), "", "", conferma).sbagli();
        c.sotto("tasto", "", tr!("Attiva"), conferma);
    } else {
        let via = |a: &Rc<App>| foglio::manda(a, "POST", "api/2fa/setup".into(), json!({"password": v("password")}), accendi, |_, r| metti("segreto", r));
        c.segreto("password", tr!("La tua password"), "").sbagli(); c.sotto("tasto", "", tr!("Continua"), via);
    }
    c.mostra(a, "due");
}
fn conferma(a: &Rc<App>) { foglio::manda(a, "POST", "api/2fa/enable".into(), json!({"code": v("codice").trim()}), accendi, |a, r| { a.p.borrow_mut().io["twoFactor"] = true.into(); metti("recupero", r["recoveryCodes"].clone()) }) }
fn spegni(a: &Rc<App>) {
    let mut c = Carta::nuova(tr!("Verifica in due passaggi")).indietro(torna);
    c.scheda(); c.segreto("password", tr!("La tua password"), "").campo("codice", tr!("Codice di verifica o di recupero"), "", "").sbagli();
    c.sotto("rosso", "", tr!("Disattiva"), |a| foglio::manda(a, "POST", "api/2fa/disable".into(), json!({"password": v("password"), "code": v("codice").trim()}), spegni, |a, _| { a.p.borrow_mut().io["twoFactor"] = false.into(); torna(a) }));
    c.mostra(a, "due");
}

// ---- assistants ----

fn permessi() -> [(&'static str, String, String); 6] {
    [("mail:read", tr!("Leggere la posta"), String::new()), ("mail:organize", tr!("Riordinarla"), tr!("segna, archivia, sposta, cestina; mai elimina per sempre")), ("mail:draft", tr!("Preparare bozze"), tr!("le rileggi e le spedisci tu")),
        ("mail:send", tr!("Spedire da solo"), tr!("ricevi un avviso e hai un minuto per fermarlo")), ("calendar:read", tr!("Leggere i calendari"), String::new()), ("calendar:write", tr!("Creare e cambiare eventi"), String::new())]
}
pub fn chiedi_assistenti(a: &Rc<App>) { foglio::chiedi(a, "api/assistants", "assistenti", assistenti); foglio::chiedi(a, "api/assistants/activity", "registro", assistenti) }
pub fn schede_assistenti(a: &Rc<App>, c: &mut Carta) {
    c.scheda(); c.testo(tr!("Un assistente come Claude può leggere la tua posta e i calendari, solo con i permessi che scegli tu. Quello che legge arriva a chi lo gestisce: per Claude, ad Anthropic.")).errore(v("errore assistenti"));
    let j = dato("assistenti").unwrap_or_default();
    for t in lista(&j["tokens"]) {
        let p = permessi();
        let puo = lista(&t["scopes"]).iter().filter_map(|k| p.iter().find(|x| k == x.0).map(|x| x.1.clone())).collect::<Vec<_>>().join(" · ");
        let caselle = t["accounts"].as_array().map_or_else(|| tr!("Tutte le caselle"), |l| l.iter().filter_map(|x| x.as_str()).map(|x| nome_casella(a, x)).collect::<Vec<_>>().join(", "));
        let scade = match t["expiresAt"].as_str().and_then(tempo::istante) { None => tr!("senza scadenza"), Some(x) if x < chrono::Local::now().timestamp_millis() => tr!("scaduta"), Some(_) => tr!("scade il {0}", breve(&t["expiresAt"])) };
        let usata = if t["lastUsed"].is_string() { tr!("usata {0} da {1}", breve(&t["lastUsed"]), s(&t, "lastIp")) } else { tr!("mai usata") };
        let (id, nome) = (s(&t, "id").to_string(), s(&t, "name").to_string());
        c.voce(Voce::di(&nome).icona("i_assistente").nota(format!("{puo}\n{caselle} · {scade} · {usata}")).con("", tr!("Scollega"), move |a| { let id = id.clone(); a.chiedi(&tr!("Scollega"), &tr!("Scollegare {0}?", nome), &tr!("Scollega"), true, move |a| foglio::manda(a, "DELETE", format!("api/assistants/{}", crate::api::q(&id)), Value::Null, assistenti, |a, _| chiedi_assistenti(a))) }));
    }
    let url = s(&j, "url").to_string();
    c.tasto("tasto2", "i_assistente", tr!("Collega un assistente"), move |a| { foglio::apri(a, "assistente"); scrivi("url", &url); for k in ["mail:read", "mail:draft", "calendar:read", "tutte"] { scrivi(k, "1") } scrivi("giorni", "90"); nuovo(a) });
    let l = lista(&dato("registro").unwrap_or_default());
    if !l.is_empty() { c.scheda(); c.titolo(tr!("Che cosa hanno fatto")); for e in l.iter().take(20) { let t = [s(e, "tool"), s(e, "detail")].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "); c.voce(Voce::di(t).nota([s(e, "assistant").to_string(), s(e, "mailbox").to_string(), breve(&e["at"])].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · "))); } }
}
fn gira(k: &str, si: bool) { if si { scrivi(k, "1") } else { togli(k) } }
fn nuovo(a: &Rc<App>) {
    let torna = |a: &Rc<App>| crate::impostazioni::apri(a, "assistenti");
    let mut c = Carta::nuova(tr!("Collega un assistente")).indietro(torna);
    if let Some(t) = dato("gettone") {
        c.scheda(); c.titolo(tr!("Fatto. Copia la chiave adesso: non la rivedrai più.")).copia(s(&t, "token")).testo(tr!("Indirizzo")).copia(v("url"));
        c.testo(tr!("Su claude.ai: Connettori, «Aggiungi connettore personalizzato», incolla l'indirizzo e scegli «API key» con la chiave. Se non c'è, scegli «No sign-in» e fra le «Request headers» metti {0} con valore {1}, uno spazio e la chiave.", "Authorization", "Bearer"));
        c.sotto("tasto", "", tr!("L'ho copiata"), torna);
        return c.mostra(a, "assistente");
    }
    c.scheda(); c.campo("nome", tr!("Nome"), "", "Claude");
    c.scheda(); c.titolo(tr!("Può"));
    for (k, t, nota) in permessi() { c.si(t, nota, c_e(k), move |a, si| { gira(k, si); nuovo(a) }); }
    if c_e("mail:send") { c.errore(tr!("Attenzione: una mail scritta apposta può provare a dare ordini all'assistente. Con questo permesso potrebbe spedire a tuo nome. Le bozze sono più sicure.")); }
    let caselle: Vec<(String, String)> = a.p.borrow().caselle.iter().map(|c| (c.id.clone(), c.vista().to_string())).collect();
    if caselle.len() > 1 {
        c.scheda(); c.titolo(tr!("Caselle")).si(tr!("Tutte, anche quelle che aggiungerai"), "", c_e("tutte"), |a, si| { gira("tutte", si); nuovo(a) });
        if !c_e("tutte") { for (id, n) in &caselle { let k = format!("casella {id}"); c.si(n, "", c_e(&k), move |a, si| { gira(&k, si); nuovo(a) }); } }
    }
    c.scheda(); c.scelta(tr!("Vale per"), vec![("30".into(), tr!("30 giorni")), ("90".into(), tr!("3 mesi")), ("365".into(), tr!("Un anno")), ("".into(), tr!("Senza scadenza"))], &v("giorni"), |a, k| { scrivi("giorni", k); nuovo(a) });
    c.segreto("password", tr!("La tua password di Posta"), "").sbagli();
    c.sotto("tasto", "", tr!("Crea la chiave"), move |a| {
        let scelti: Vec<&str> = permessi().iter().map(|p| p.0).filter(|k| c_e(k)).collect();
        let sue: Vec<&String> = caselle.iter().map(|c| &c.0).filter(|id| c_e(&format!("casella {id}"))).collect();
        if scelti.is_empty() || !c_e("tutte") && sue.is_empty() { return a.di(&tr!("Scegli almeno un permesso e una casella.")) }
        foglio::manda(a, "POST", "api/assistants".into(), json!({"name": v("nome").trim(), "scopes": scelti, "accounts": if c_e("tutte") { Value::Null } else { json!(sue) }, "days": v("giorni").parse::<u32>().ok(), "password": v("password")}), nuovo, |_, r| metti("gettone", r));
    });
    c.mostra(a, "assistente");
}

// ---- Google's and Microsoft's sign-ins, set once by the server's manager ----

pub fn chiedi_accessi(a: &Rc<App>) { foglio::chiedi(a, "api/server/oauth", "accessi", accessi); foglio::chiedi(a, "api/calendars", "calendari", accessi); foglio::chiedi(a, "api/drives/check", "drive", accessi) }
pub fn id_microsoft(t: &str) -> bool { let p: Vec<&str> = t.trim().split('-').collect(); p.iter().map(|x| x.len()).eq([8, 4, 4, 4, 12]) && p.iter().all(|x| x.bytes().all(|b| b.is_ascii_hexdigit())) }
/// The JSON file of a "Web application" client, exactly as Google gives it.
pub fn leggi_google(testo: &str, ritorno: &str) -> Result<(String, String), String> {
    let w = serde_json::from_str::<Value>(testo).unwrap_or_default()["web"].clone();
    if s(&w, "client_id").is_empty() || s(&w, "client_secret").is_empty() { return Err(tr!("Non è il file giusto: serve il JSON di un client «Applicazione web», con il segreto.")) }
    if !lista(&w["redirect_uris"]).iter().any(|u| u == ritorno) { return Err(tr!("In questo client manca l'URI di reindirizzamento {0}: aggiungilo su Google e scarica di nuovo il file.", ritorno)) }
    Ok((s(&w, "client_id").into(), s(&w, "client_secret").into()))
}
/// Google's client IDs start with the project number: the links open the right project, not the last one used.
fn api_google(quale: &str, client: &str) -> String {
    let p = client.split('-').next().filter(|p| client.contains('-') && !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()));
    format!("https://console.cloud.google.com/apis/library/{quale}.googleapis.com{}", p.map(|p| format!("?project={p}")).unwrap_or_default())
}
fn cambiati(a: &Rc<App>, l: Value) { metti("accessi", l); for k in ["aperto", "client", "segreto"] { togli(k) } let api = a.api.clone(); a.fai(async move { api.leggi("api/me").await }, |a, r| { if let Ok(v) = r { a.p.borrow_mut().io = v } if foglio::qui("impostazioni/accessi") { accessi(a) } }); chiedi_accessi(a) }
pub fn schede_accessi(a: &Rc<App>, c: &mut Carta) {
    let k = a.f.global::<C>();
    c.errore(v("errore accessi")); c.sbagli();
    for x in lista(&dato("accessi").unwrap_or_default()) {
        let chi: &'static str = if x["provider"] == "google" { "google" } else { "microsoft" };
        let google = chi == "google";
        let client = s(&x, "clientId").to_string();
        let acceso = !client.is_empty();
        let manca_cal = google && acceso && dato("calendari").is_some_and(|l| !lista(&l).iter().any(|f| f["kind"] == "google"));
        let drive = dato("drive").map(|d| s(&d, "google").to_string()).unwrap_or_default();
        let manca_drive = google && acceso && (drive == "off" || drive == "missing");
        let (stato, tinta) = if manca_cal { (tr!("Acceso, manca il calendario"), k.get_notifica()) } else if manca_drive { (tr!("Acceso, manca Google Drive"), k.get_notifica()) } else if acceso { (tr!("Acceso"), k.get_successo()) } else { (tr!("Da configurare"), k.get_notifica()) };
        c.scheda(); c.voce(Voce::di(if google { tr!("Google (Gmail e calendari)") } else { tr!("Microsoft (Outlook, Hotmail, 365)") }).icona(if google { "i_google" } else { "i_microsoft" }).nota(stato).tinta(tinta));
        let apre = |c: &mut Carta, t: String, u: String| { c.voce(Voce::di(t).icona("i_collega").tocco(move |_| crate::file::fuori(&u))); };
        if manca_cal {
            c.testo(tr!("L’accesso per la posta è a posto, ma per vedere e modificare gli appuntamenti servono altri tre passi:"));
            for (q, n) in [("calendar-json", "Google Calendar API"), ("caldav", "CalDAV API")] { apre(c, tr!("Apri {0} e premi «Abilita».", n), api_google(q, &client)) }
            c.testo(tr!("Aspetta un paio di minuti, poi collega Google da Calendario, «Gestisci i calendari»: scegli il tuo account e lascia tutte le spunte."));
        }
        if manca_drive {
            c.testo(tr!("Serve per mandare con un link i file troppo grandi per una mail:"));
            apre(c, tr!("Apri {0} e premi «Abilita».", "Google Drive API"), api_google("drive", &client));
            if drive == "off" { c.testo(tr!("Aspetta un paio di minuti, poi premi «Ricontrolla».")).tasto("tasto2", "i_aggiorna", tr!("Ricontrolla"), |a| foglio::chiedi(a, "api/drives/check", "drive", accessi)); }
            else { dal_sito::pulsante(c, "google", dal_sito::Che::File, json!({"email": "", "displayName": "", "color": ""}), accessi, |a, t| { if let Some(t) = t { a.di(&t) } chiedi_accessi(a) }); }
        }
        if acceso {
            if x["fixed"] == true { c.testo(tr!("Deciso dalla configurazione del server.")); }
            else { c.tasto("rosso", "", tr!("Spegni"), move |a| a.chiedi(&tr!("Spegni"), &tr!("Spegnere l'accesso con {0}? Per riaccenderlo servono di nuovo i dati dell'app.", dal_sito::nome(chi)), &tr!("Spegni"), true, move |a| foglio::manda(a, "DELETE", format!("api/server/oauth/{chi}"), Value::Null, accessi, cambiati))); }
            continue;
        }
        c.testo(if google { tr!("Senza, le caselle Gmail si collegano solo con una password per le app, e i calendari di Google solo in lettura.") } else { tr!("Senza, le caselle Outlook, Hotmail e Microsoft 365 non si possono collegare: Microsoft non accetta più le password.") });
        if v("aperto") != chi { c.tasto("tasto2", "", tr!("Configura"), move |a| { for k in ["client", "segreto", "errore"] { togli(k) } scrivi("aperto", chi); accessi(a) }); continue }
        let ritorno = s(&x, "redirect").to_string();
        if google {
            apre(c, "1. ".to_string() + &tr!("Apri {0}, crea un progetto e premi «Inizia». Nome: Posta. Email: la tua. Pubblico: Esterno.", "Google Auth Platform"), "https://console.cloud.google.com/auth/overview".into());
            c.testo("2. ".to_string() + &tr!("In «Branding», senza logo, metti nell'ordine la pagina iniziale, la privacy e i termini qui sotto. Come dominio autorizzato va il tuo, senza la parte prima (example.com)."));
            let base = ritorno.split("/auth/").next().unwrap_or("").to_string();
            for p in ["informazioni", "privacy", "condizioni"] { c.copia(format!("{base}/{p}")); }
            c.testo("3. ".to_string() + &tr!("In «Pubblico» premi «Pubblica app»: finché resta in prova, Google scollega le caselle ogni 7 giorni."));
            c.testo("4. ".to_string() + &tr!("In «Client» crea un client di tipo «Applicazione web» con questo URI di reindirizzamento:")).copia(&ritorno);
            c.testo("5. ".to_string() + &tr!("Scarica subito il file JSON, perché Google mostra il segreto una volta sola, e caricalo qui sotto. Poi cancellalo dal dispositivo."));
            for (q, n) in [("calendar-json", "Google Calendar API"), ("caldav", "CalDAV API"), ("drive", "Google Drive API")] { apre(c, tr!("Apri {0} e premi «Abilita».", n), api_google(q, "")) }
            { let r = ritorno.clone(); c.tasto("tasto2", "i_testo", tr!("Carica il file JSON"), move |a| { let r = r.clone(); a.fai(async move { Ok(match rfd::AsyncFileDialog::new().add_filter("JSON", &["json"]).pick_file().await { Some(f) => Some(f.read().await), None => None }) }, move |a, b| if let Ok(Some(b)) = b { match leggi_google(&String::from_utf8_lossy(&b), &r) { Ok((i, t)) => { scrivi("client", i); scrivi("segreto", t); togli("errore") } Err(e) => scrivi("errore", e) } accessi(a) }) }); }
            c.campo("client", tr!("ID client"), "", "").segreto("segreto", tr!("Segreto del client"), "");
        } else {
            apre(c, "1. ".to_string() + &tr!("Apri {0} e premi «Nuova registrazione».", tr!("Entra, Registrazioni app")), "https://entra.microsoft.com/#view/Microsoft_AAD_RegisteredApps/ApplicationsListBlade".into());
            c.testo("2. ".to_string() + &tr!("Compila il modulo così, poi premi «Registra»:"));
            for (n, x) in [(tr!("Nome"), "Posta".into()), (tr!("Tipi di account supportati"), tr!("Qualsiasi tenant Entra ID + account Microsoft personali")), (tr!("URI di reindirizzamento, la tendina"), tr!("Client pubblico/nativo (per dispositivi mobili e desktop)"))] { c.testo(format!("{n}: {x}")); }
            c.testo(tr!("URI di reindirizzamento, l'indirizzo")).copia(&ritorno);
            c.testo("3. ".to_string() + &tr!("Nella pagina che si apre copia «ID applicazione (client)» e incollalo qui sotto. Non servono né un segreto né le «Autorizzazioni API»: Posta le chiede quando colleghi la casella."));
            c.campo("client", tr!("ID applicazione"), "00000000-0000-0000-0000-000000000000", "");
        }
        c.tasto("tasto", "", tr!("Accendi"), move |a| {
            let (i, t) = (v("client").trim().to_string(), v("segreto").trim().to_string());
            if if google { i.is_empty() || t.is_empty() } else { !id_microsoft(&i) } { return a.di(&tr!("Manca qualcosa: ricontrolla i campi.")) }
            foglio::manda(a, "PUT", format!("api/server/oauth/{chi}"), json!({"clientId": i, "secret": if google { t } else { String::new() }}), accessi, cambiati);
        });
        c.tasto("tasto2", "", tr!("Annulla"), |a| { togli("aperto"); accessi(a) });
    }
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn chi_e_collegato() {
        assert_eq!(dispositivo("Mozilla/5.0 (Windows NT 10.0) Chrome/120 Safari/537 Edg/120"), "Edge su Windows");
        assert_eq!((dispositivo(&crate::api::agente()).split(' ').next(), dispositivo("curl")), (Some("App"), "Dispositivo sconosciuto".into()));
    }
    #[test]
    fn accessi_del_server() {
        assert!(id_microsoft(" 12345678-1234-ABCD-1234-1234567890ab ") && !id_microsoft("12345678-1234-1234-1234-1234567890ag") && !id_microsoft(""));
        let r = "https://posta.example.com/auth/google/callback";
        let j = |u: &str| json!({"web": {"client_id": "12-x", "client_secret": "s", "redirect_uris": [u]}}).to_string();
        assert_eq!(leggi_google(&j(r), r), Ok(("12-x".into(), "s".into())));
        assert!(leggi_google(&j("https://altro.example"), r).is_err() && leggi_google("{\"installed\":{}}", r).is_err() && leggi_google("boh", r).is_err());
        assert!(api_google("drive", "12-x").ends_with("?project=12") && api_google("drive", "").ends_with(".com") && api_google("drive", "ab-c").ends_with(".com"));
    }
    #[test]
    fn ogni_permesso_ha_un_nome() { for (k, n, _) in permessi() { assert!(k.contains(':') && !n.is_empty()) } }
}
