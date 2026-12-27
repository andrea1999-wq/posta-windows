//! Posta per PC: una finestra sul proprio server, l'icona vicino all'orologio e gli avvisi di posta nuova.
//! La finestra mostra pagine che arrivano dalla rete, quindi non può chiamare nulla di questo programma.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Per primo: gli altri usano la sua macro `tr!`.
#[macro_use]
mod lingua;
mod aggiorna;
mod avvisi;
mod blocco;
mod downloads;
mod notifiche;
mod rete;

use serde::{Deserialize, Serialize};
use std::{path::PathBuf, sync::{Arc, Mutex, atomic::{AtomicBool, Ordering}}};
use tauri::{AppHandle, Manager, State, Url, WebviewUrl, WebviewWindow, WebviewWindowBuilder, WindowEvent, image::Image, menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem}, tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent}, webview::{NewWindowResponse, PageLoadEvent}};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::Notify;

const NASCOSTA: &str = "--nascosta";

#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Impostazioni {
    pub indirizzo: String,
    /// Chiave del certificato confermato dall'utente, solo se è fatto in casa.
    pub chiave: Option<String>,
    pub avvisi: bool,
    /// Numero dell'ultimo avviso ricevuto.
    pub ultimo: i64,
    /// Chiede Windows Hello per aprire la posta.
    pub blocco: bool,
    /// Quella scelta in Posta; `None`: quella del PC.
    pub lingua: Option<String>,
    /// Dove finiscono i file scaricati; `None`: la cartella Download.
    pub cartella: Option<PathBuf>,
}
impl Default for Impostazioni { fn default() -> Self { Impostazioni { indirizzo: String::new(), chiave: None, avvisi: true, ultimo: 0, blocco: false, lingua: None, cartella: None } } }
impl Impostazioni { pub fn url(&self) -> Option<Url> { rete::indirizzo(&self.indirizzo).ok() } }

pub struct Stato { file: PathBuf, i: Mutex<Impostazioni>, pub sveglia: Notify, /** L'utente chiede di cercare aggiornamenti. */ pub cerca: Notify, /** Sta scrivendo un messaggio: lo dice il titolo della pagina. */ pub scrive: AtomicBool }
impl Stato {
    fn apri(dir: PathBuf) -> Self {
        riservata(&dir);
        let file = dir.join("impostazioni.json");
        let i = std::fs::read_to_string(&file).ok().and_then(|t| serde_json::from_str::<Impostazioni>(&t).ok()).unwrap_or_default();
        Stato { file, i: Mutex::new(Impostazioni { chiave: i.chiave.clone().filter(|k| rete::chiave_valida(k)), ..i }), sveglia: Notify::new(), cerca: Notify::new(), scrive: AtomicBool::new(false) }
    }
    pub fn leggi(&self) -> Impostazioni { self.i.lock().unwrap().clone() }
    pub fn cambia(&self, f: impl FnOnce(&mut Impostazioni)) {
        let mut i = self.i.lock().unwrap();
        f(&mut i);
        // Prima un file nuovo e poi lo scambio: un'interruzione non lascia impostazioni a metà.
        let nuovo = self.file.with_extension("nuovo");
        let r = serde_json::to_string_pretty(&*i).map_err(std::io::Error::other).and_then(|t| std::fs::write(&nuovo, t)).and_then(|_| std::fs::rename(&nuovo, &self.file));
        if let Err(e) = r { eprintln!("impostazioni non salvate: {e}") }
    }
}

/// Cartella solo per l'utente: qui stanno le impostazioni e l'accesso alla posta. Su Windows lo è già.
fn riservata(d: &std::path::Path) {
    let _ = std::fs::create_dir_all(d);
    #[cfg(unix)]
    { use std::os::unix::fs::PermissionsExt; let _ = std::fs::set_permissions(d, std::fs::Permissions::from_mode(0o700)); }
}

/// Come si presenta al server: compare nell'elenco dei dispositivi e dice alla pagina che gli avvisi li mostriamo noi.
pub fn agente() -> String {
    let v = env!("CARGO_PKG_VERSION");
    if cfg!(windows) {
        let m = tauri::webview_version().ok().and_then(|x| x.split('.').next().map(String::from)).unwrap_or("130".into());
        format!("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/{m}.0.0.0 Safari/537.36 Edg/{m}.0.0.0 PostaApp/{v}")
    } else { format!("Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Safari/605.1.15 PostaApp/{v}") }
}

/// I collegamenti escono nel browser dell'utente; tutto il resto si ignora.
fn fuori(h: &AppHandle, u: &Url) { if ["http", "https", "mailto", "tel"].contains(&u.scheme()) { let _ = h.opener().open_url(u.as_str(), None::<&str>); } }

/// La barra del titolo di Windows 11 prende il colore di fondo della pagina, così la finestra è un pezzo solo.
/// Su Windows 10 il comando non esiste e resta com'è.
#[cfg(windows)]
pub fn barra(w: &WebviewWindow) {
    use windows::Win32::{Foundation::HWND, Graphics::Dwm::{DWMWA_CAPTION_COLOR, DwmSetWindowAttribute}};
    fn tinta(w: &WebviewWindow, t: tauri::Theme) {
        let c: u32 = if t == tauri::Theme::Dark { 0 } else { 0x00F7_F3F2 };
        if let Ok(f) = w.hwnd() { let _ = unsafe { DwmSetWindowAttribute(HWND(f.0 as _), DWMWA_CAPTION_COLOR, (&raw const c).cast(), 4) }; }
    }
    if let Ok(t) = w.theme() { tinta(w, t) }
    let w2 = w.clone();
    w.on_window_event(move |e| if let WindowEvent::ThemeChanged(t) = e { tinta(&w2, *t) });
}
#[cfg(not(windows))]
pub fn barra(_: &WebviewWindow) {}

fn finestra_posta(h: &AppHandle, visibile: bool) -> tauri::Result<Option<WebviewWindow>> {
    if let Some(w) = h.get_webview_window("posta") { return Ok(Some(w)) }
    let c = h.state::<Arc<Stato>>().leggi();
    let Some(u) = c.url() else { return Ok(None) };
    let (h1, h2, casa, casa2) = (h.clone(), h.clone(), u.origin(), u.origin());
    // Una cartella per server: cambiandolo non restano in giro accesso e dati dell'altro.
    let nome: String = format!("{}{}", c.indirizzo, c.chiave.as_deref().unwrap_or("")).bytes().fold(0xcbf29ce484222325u64, |n, b| (n ^ b as u64).wrapping_mul(0x100000001b3)).to_be_bytes().iter().map(|b| format!("{b:02x}")).collect();
    riservata(&h.path().app_local_data_dir()?);
    let mut b = WebviewWindowBuilder::new(h, "posta", if cfg!(windows) || c.chiave.is_none() { WebviewUrl::External(u.clone()) } else { WebviewUrl::External("about:blank".parse().unwrap()) })
        .title("Posta").inner_size(1280.0, 820.0).min_inner_size(380.0, 480.0).center().visible(visibile).user_agent(&agente()).zoom_hotkeys_enabled(true).data_directory(h.path().app_local_data_dir()?.join(format!("web-{nome}")))
        .on_navigation(move |v| {
            // Il pulsante nelle impostazioni della pagina: cerca soltanto, e installa solo ciò che è firmato.
            if v.as_str() == "posta-app:aggiorna" { h1.state::<Arc<Stato>>().cerca.notify_one(); return false }
            // Come sopra: la pagina può solo chiedere che Posta parta o non parta con il PC.
            if let Some(si) = match v.as_str() { "posta-app:avvio-si" => Some(true), "posta-app:avvio-no" => Some(false), _ => None } { avvio(&h1, Some(si)); return false }
            // La pagina può chiedere la finestra per scegliere la cartella dei file scaricati, non quale.
            match v.as_str() { "posta-app:cartella-scegli" => { downloads::scegli(&h1); return false } "posta-app:cartella-download" => { downloads::predefinita(&h1); return false } _ => {} }
            let ok = v.origin() == casa || ["about", "blob"].contains(&v.scheme()); if !ok { fuori(&h1, v) }
            ok
        })
        .on_download(|w, e| downloads::evento(w.app_handle(), e))
        .on_document_title_changed(|w, t| w.state::<Arc<Stato>>().scrive.store(t.ends_with("scrivi"), Ordering::Relaxed))
        .on_page_load(|w, p| if p.event() == PageLoadEvent::Finished { avvio(w.app_handle(), None); downloads::racconta(w.app_handle()); tauri::async_runtime::spawn(segui_lingua(w.app_handle().clone())); })
        // Una scheda nuova di Posta (un indirizzo toccato in un messaggio) si apre in questa stessa finestra.
        .on_new_window(move |v, _| { if v.origin() == casa2 { apri(&h2, Some(&match v.query() { Some(q) => format!("{}?{q}", v.path()), None => v.path().into() })) } else { fuori(&h2, &v) } NewWindowResponse::Deny });
    if cfg!(windows) {
        let mut a = "--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection".to_string();
        // Vale per la sola chiave confermata: ogni altro certificato non valido resta rifiutato.
        if let Some(k) = &c.chiave { a.push_str(&format!(" --ignore-certificate-errors-spki-list={k}")) }
        b = b.additional_browser_args(&a);
    }
    let w = b.build()?;
    #[cfg(target_os = "linux")]
    if let Some(k) = c.chiave {
        w.with_webview(move |v| {
            use webkit2gtk::{WebContextExt, WebViewExt, gio::prelude::TlsCertificateExt};
            let v = v.inner();
            let da = u.to_string();
            v.connect_load_failed_with_tls_errors(move |v, pagina, cert, _| {
                let c = cert.certificate().map(|b| rustls::pki_types::CertificateDer::from(b.to_vec()));
                let Ok(p) = Url::parse(pagina) else { return true };
                if c.as_ref().and_then(rete::chiave_di).as_ref() == Some(&k) && let (Some(x), Some(h)) = (v.context(), p.host_str()) { x.allow_tls_certificate_for_host(cert, h); v.load_uri(pagina) }
                true
            });
            v.load_uri(&da);
        })?;
    }
    barra(&w);
    let h3 = h.clone();
    w.on_window_event(move |e| match e {
        WindowEvent::CloseRequested { api, .. } => { api.prevent_close(); if let Some(w) = h3.get_webview_window("posta") { let _ = w.hide(); } }
        // Nel frattempo può averlo cambiato Gestione attività.
        WindowEvent::Focused(true) => avvio(&h3, None),
        _ => {}
    });
    Ok(Some(w))
}
/// Se Posta parte insieme al PC: lo cambia, se richiesto, e mette d'accordo il menu e le impostazioni della pagina.
fn avvio(h: &AppHandle, nuovo: Option<bool>) {
    let a = h.autolaunch();
    if let Some(si) = nuovo && let Err(e) = if si { a.enable() } else { a.disable() } { eprintln!("avvio con il PC: {e}") }
    let ora = a.is_enabled().unwrap_or(false);
    if let Some(v) = h.try_state::<VoceAvvio>() { let _ = v.0.set_checked(ora); }
    if let Some(w) = h.get_webview_window("posta") { let _ = w.eval(format!("window.postaAvvio={ora};window.dispatchEvent(new Event('posta-avvio'))")); }
}
struct VoceAvvio(CheckMenuItem<tauri::Wry>);
pub fn finestra_collega(h: &AppHandle) {
    if let Some(w) = h.get_webview_window("collega") { let _ = w.show(); let _ = w.set_focus(); return }
    if let Err(e) = WebviewWindowBuilder::new(h, "collega", WebviewUrl::default()).title(tr!("Posta – collega il server")).initialization_script(lingua::per_pagine()).inner_size(560.0, 640.0).center().on_navigation(|u| u.scheme() == "tauri" || u.host_str() == Some("tauri.localhost")).on_new_window(|_, _| NewWindowResponse::Deny).build().map(|w| barra(&w)) { eprintln!("finestra: {e}") }
}
/// Mostra la posta e, se serve, il messaggio di un avviso. Si può chiamare da qualunque filo.
pub fn apri(h: &AppHandle, url: Option<&str>) { if blocco::chiuso(h) { blocco::mostra(h, blocco::Poi::Apri(url.map(String::from))) } else { mostra_posta(h, url) } }
/// Senza chiedere: solo dopo la verifica.
pub fn mostra_posta(h: &AppHandle, url: Option<&str>) {
    let (h2, url) = (h.clone(), url.map(String::from));
    let _ = h.run_on_main_thread(move || match finestra_posta(&h2, true) {
        Ok(Some(w)) => {
            let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus();
            // La pagina apre il messaggio senza ricaricarsi, così non si perde ciò che si sta scrivendo.
            if let Some(u) = url.filter(|u| u.starts_with('/') && !u.starts_with("//")) { let u = serde_json::to_string(&u).unwrap(); let _ = w.eval(format!("if(window.dispatchEvent(new CustomEvent('posta-apri',{{detail:{u},cancelable:true}})))location.assign({u})")); }
        }
        Ok(None) => finestra_collega(&h2),
        Err(e) => eprintln!("finestra: {e}"),
    });
}
fn icona(nuova: bool) -> Image<'static> { Image::from_bytes(if nuova { include_bytes!("../icons/vassoio-nuova.png") } else { include_bytes!("../icons/vassoio.png") }).expect("icona") }
/// Quanti messaggi da leggere: icona con il punto e numero nel suggerimento.
pub fn da_leggere(h: &AppHandle, n: u64) {
    let Some(t) = h.tray_by_id("posta") else { return };
    let _ = t.set_icon(Some(icona(n > 0)));
    let _ = t.set_tooltip(Some(match n { 0 => "Posta".into(), 1 => tr!("Posta: un messaggio da leggere"), n => tr!("Posta: {0} messaggi da leggere", n) }));
}

#[tauri::command]
fn indirizzo_attuale(w: WebviewWindow, s: State<'_, Arc<Stato>>) -> String { if w.label() == "collega" { s.leggi().indirizzo } else { String::new() } }
#[tauri::command]
async fn collega(w: WebviewWindow, h: AppHandle, s: State<'_, Arc<Stato>>, indirizzo: String, chiave: Option<String>) -> Result<Option<rete::Certificato>, String> {
    // Doppia protezione: i permessi di Tauri escludono già la finestra della posta.
    if w.label() != "collega" { return Err(tr!("Non permesso")) }
    let u = rete::indirizzo(&indirizzo)?;
    if chiave.as_ref().is_some_and(|k| !rete::chiave_valida(k)) { return Err(tr!("Impronta non valida")) }
    if let Some(c) = rete::prova(&u, chiave.as_deref()).await? { return Ok(Some(c)) }
    s.cambia(|i| if i.indirizzo != u.as_str() || i.chiave != chiave { *i = Impostazioni { indirizzo: u.to_string(), chiave, avvisi: i.avvisi, ultimo: 0, blocco: i.blocco, lingua: i.lingua.take(), cartella: i.cartella.take() } });
    if let Some(p) = h.get_webview_window("posta") { let _ = p.destroy(); }
    // La finestra nuova si apre quando la vecchia è davvero sparita.
    let h2 = h.clone();
    tauri::async_runtime::spawn(async move { for _ in 0..50 { if h2.get_webview_window("posta").is_none() { break } tokio::time::sleep(std::time::Duration::from_millis(100)).await } apri(&h2, None); h2.state::<Arc<Stato>>().sveglia.notify_one(); let _ = w.close(); });
    Ok(None)
}

/// La lingua si sceglie nelle impostazioni di Posta: quando la pagina si ricarica, l'app la segue.
async fn segui_lingua(h: AppHandle) {
    let s = h.state::<Arc<Stato>>().inner().clone();
    let Some(u) = s.leggi().url() else { return };
    let Some(l) = avvisi::biscotti(&h, &u).await else { return };
    let scelta = l.into_iter().find(|(n, v)| n == "posta_lingua" && lingua::nota(v)).map(|(_, v)| v);
    if s.leggi().lingua != scelta { s.cambia(|i| i.lingua = scelta.clone()) }
    if lingua::usa(scelta.as_deref()) && let Some(x) = h.try_state::<Scritte>() { x.0() }
}
/// Riscrive le voci del menu nella lingua di adesso.
struct Scritte(Box<dyn Fn() + Send + Sync>);

fn vassoio(h: &AppHandle) -> tauri::Result<()> {
    let s = h.state::<Arc<Stato>>().inner().clone();
    let voce = |id: &str| MenuItem::with_id(h, id, "", true, None::<&str>);
    let (apri_, server, aggiorna, esci) = (voce("apri")?, voce("server")?, voce("aggiorna")?, voce("esci")?);
    let avvisi = CheckMenuItem::with_id(h, "avvisi", "", true, s.leggi().avvisi, None::<&str>)?;
    let avvio_ = CheckMenuItem::with_id(h, "avvio", "", true, h.autolaunch().is_enabled().unwrap_or(false), None::<&str>)?;
    let hello = CheckMenuItem::with_id(h, "blocco", "", cfg!(windows), s.leggi().blocco && cfg!(windows), None::<&str>)?;
    h.manage(blocco::Voce(hello.clone()));
    h.manage(VoceAvvio(avvio_.clone()));
    let menu = Menu::with_items(h, &[&apri_, &PredefinedMenuItem::separator(h)?, &avvisi, &avvio_, &hello, &server, &aggiorna, &PredefinedMenuItem::separator(h)?, &esci])?;
    let (avvisi2, avvio2, hello2) = (avvisi.clone(), avvio_.clone(), hello.clone());
    let scritte = Scritte(Box::new(move || {
        for (v, t) in [(&apri_, tr!("Apri Posta")), (&server, tr!("Cambia server…")), (&aggiorna, tr!("Cerca aggiornamenti ({0})", env!("CARGO_PKG_VERSION"))), (&esci, tr!("Esci"))] { let _ = v.set_text(t); }
        for (v, t) in [(&avvisi2, tr!("Avvisi di posta nuova")), (&avvio2, tr!("Avvia insieme al PC")), (&hello2, tr!("Chiedi Windows Hello per aprire"))] { let _ = v.set_text(t); }
    }));
    scritte.0();
    h.manage(scritte);
    TrayIconBuilder::with_id("posta").icon(icona(false)).tooltip("Posta").menu(&menu).show_menu_on_left_click(false)
        .on_tray_icon_event(|t, e| if let TrayIconEvent::Click { button: MouseButton::Left, button_state: MouseButtonState::Up, .. } = e { apri(t.app_handle(), None) })
        .on_menu_event(move |h, e| match e.id().as_ref() {
            "apri" => apri(h, None),
            "avvisi" => { let v = avvisi.is_checked().unwrap_or(true); s.cambia(|i| i.avvisi = v); s.sveglia.notify_one() }
            "avvio" => avvio(h, Some(avvio_.is_checked().unwrap_or(false))),
            // La spunta cambia solo dopo la verifica, sia per accenderlo sia per spegnerlo.
            "blocco" => { let ora = s.leggi().blocco; let _ = hello.set_checked(ora); blocco::mostra(h, blocco::Poi::Cambia(!ora)) }
            "server" => if blocco::chiuso(h) { blocco::mostra(h, blocco::Poi::Server) } else { finestra_collega(h) },
            "aggiorna" => s.cerca.notify_one(),
            "esci" => h.exit(0),
            _ => {}
        }).build(h)?;
    Ok(())
}

fn main() {
    let nascosta = std::env::args().any(|a| a == NASCOSTA);
    tauri::Builder::default()
        // Un secondo avvio mostra la finestra già aperta.
        .plugin(tauri_plugin_single_instance::init(|h, _, _| apri(h, None)))
        // Il suo aiuto per i collegamenti passerebbe da un permesso che la pagina non ha: ci pensa `on_new_window`.
        .plugin(tauri_plugin_opener::Builder::new().open_js_links_on_click(false).build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, Some(vec![NASCOSTA])))
        .invoke_handler(tauri::generate_handler![collega, indirizzo_attuale, blocco::sblocca])
        .setup(move |app| {
            let h = app.handle().clone();
            let dir = app.path().app_config_dir()?;
            let s = Arc::new(Stato::apri(dir.clone()));
            lingua::usa(s.leggi().lingua.as_deref());
            app.manage(s.clone());
            app.manage(blocco::Blocco::default());
            app.manage(downloads::InCorso::default());
            downloads::pulisci(&h);
            let ico = dir.join("posta.png");
            let _ = std::fs::write(&ico, include_bytes!("../icons/icon.png"));
            notifiche::prepara(&ico);
            if let Err(e) = vassoio(&h) { eprintln!("icona vicino all'orologio: {e}") }
            if s.leggi().url().is_none() { finestra_collega(&h) } else { let chiuso = blocco::chiuso(&h); finestra_posta(&h, !nascosta && !chiuso)?; if chiuso && !nascosta { blocco::mostra(&h, blocco::Poi::Apri(None)) } }
            if cfg!(windows) { tauri::async_runtime::spawn(blocco::gira(h.clone())); }
            tauri::async_runtime::spawn(aggiorna::gira(h.clone(), s.clone(), dir));
            tauri::async_runtime::spawn(avvisi::gira(h, s));
            Ok(())
        })
        .build(tauri::generate_context!()).expect("avvio di Posta")
        // Chiuse le finestre si resta vicino all'orologio; si esce solo dal menu.
        .run(|_, e| if let tauri::RunEvent::ExitRequested { api, code: None, .. } = e { api.prevent_exit() });
}
