//! Blocco con Windows Hello: impronta, volto o PIN all'apertura e dopo cinque minuti che non si usa la finestra.
//! Protegge da chi si siede a un PC lasciato aperto; i file li protegge l'accesso di Windows.
use crate::{Stato, finestra_collega, mostra_posta};
use std::{sync::{Arc, Mutex}, time::{Duration, Instant}};
use tauri::{AppHandle, Manager, State, WebviewUrl, WebviewWindow, WebviewWindowBuilder, menu::CheckMenuItem, webview::NewWindowResponse};

const PAUSA: Duration = Duration::from_secs(5 * 60);

/// Cosa fare quando chi usa il PC ha dimostrato di essere il proprietario.
#[derive(Clone, Debug, PartialEq)]
pub enum Poi { Apri(Option<String>), Cambia(bool), Server }

#[derive(Default)]
struct Dentro { aperto: bool, uso: Option<Instant>, poi: Option<Poi>, chiede: bool }
impl Dentro {
    fn chiuso(&mut self, ora: Instant) -> bool {
        if self.uso.is_none_or(|t| ora.saturating_duration_since(t) > PAUSA) { self.aperto = false }
        !self.aperto
    }
}
#[derive(Default)]
pub struct Blocco(Mutex<Dentro>);
/// La voce del menu, da aggiornare solo dopo la verifica.
pub struct Voce(pub CheckMenuItem<tauri::Wry>);

pub fn attivo(h: &AppHandle) -> bool { cfg!(windows) && h.state::<Arc<Stato>>().leggi().blocco }
pub fn chiuso(h: &AppHandle) -> bool { attivo(h) && h.state::<Blocco>().0.lock().unwrap().chiuso(Instant::now()) }
/// Ogni pochi secondi guarda se la posta è davvero in primo piano: finché lo è resta aperta. Gli eventi del fuoco
/// non bastano, perché su Windows lo prende la pagina e non la finestra. Vale anche dopo una sospensione del PC.
pub async fn gira(h: AppHandle) {
    loop {
        tokio::time::sleep(Duration::from_secs(5)).await;
        if !attivo(&h) { continue }
        let Some(w) = h.get_webview_window("posta") else { continue };
        let davanti = in_primo_piano(&w);
        if !chiuso(&h) { if davanti { h.state::<Blocco>().0.lock().unwrap().uso = Some(Instant::now()) } }
        else if w.is_visible().unwrap_or(false) { let _ = w.hide(); if davanti { mostra(&h, Poi::Apri(None)) } }
    }
}
#[cfg(windows)]
fn in_primo_piano(w: &WebviewWindow) -> bool { w.hwnd().is_ok_and(|f| unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0 as isize == f.0 as isize) }
#[cfg(not(windows))]
fn in_primo_piano(w: &WebviewWindow) -> bool { w.is_focused().unwrap_or(false) }

pub fn mostra(h: &AppHandle, poi: Poi) {
    h.state::<Blocco>().0.lock().unwrap().poi = Some(poi);
    let h2 = h.clone();
    let _ = h.run_on_main_thread(move || {
        if let Some(w) = h2.get_webview_window("blocco") { let _ = w.unminimize(); let _ = w.show(); let _ = w.set_focus(); let _ = w.eval("prova()"); return }
        if let Err(e) = WebviewWindowBuilder::new(&h2, "blocco", WebviewUrl::App("blocco.html".into())).title("Posta").initialization_script(crate::lingua::per_pagine()).inner_size(420.0, 360.0).resizable(false).center().on_navigation(|u| u.scheme() == "tauri" || u.host_str() == Some("tauri.localhost")).on_new_window(|_, _| NewWindowResponse::Deny).build().map(|w| crate::barra(&w)) { eprintln!("finestra: {e}") }
    });
}

/// Vuoto se è andata; altrimenti cosa dire. La finestra si chiude da qui.
#[tauri::command]
pub async fn sblocca(w: WebviewWindow, h: AppHandle, s: State<'_, Arc<Stato>>) -> Result<String, String> {
    // Doppia protezione: i permessi di Tauri escludono già la finestra della posta.
    if w.label() != "blocco" { return Err(tr!("Non permesso")) }
    let b = h.state::<Blocco>();
    let poi = { let mut d = b.0.lock().unwrap(); if d.chiede { return Ok(String::new()) } d.chiede = true; d.poi.clone() };
    let esito = chiedi(&w, matches!(poi, Some(Poi::Cambia(true)))).await;
    b.0.lock().unwrap().chiede = false;
    if let Err(m) = esito { return Ok(m) }
    // Se nel frattempo è arrivata un'altra richiesta (un avviso toccato) vale quella.
    let poi = { let mut d = b.0.lock().unwrap(); (d.aperto, d.uso) = (true, Some(Instant::now())); d.poi.take() };
    match poi {
        Some(Poi::Apri(u)) => mostra_posta(&h, u.as_deref()),
        Some(Poi::Cambia(v)) => { s.cambia(|i| i.blocco = v); if let Some(x) = h.try_state::<Voce>() { let _ = x.0.set_checked(v); } }
        Some(Poi::Server) => { let h2 = h.clone(); let _ = h.run_on_main_thread(move || finestra_collega(&h2)); }
        None => {}
    }
    let _ = w.close();
    Ok(String::new())
}

#[cfg(windows)]
async fn chiedi(w: &WebviewWindow, accende: bool) -> Result<(), String> {
    let f = w.hwnd().map_err(|e| e.to_string())?.0 as isize;
    tauri::async_runtime::spawn_blocking(move || hello(f, accende)).await.map_err(|e| e.to_string())?
}
#[cfg(windows)]
fn hello(finestra: isize, accende: bool) -> Result<(), String> {
    use windows::{Security::Credentials::UI::{UserConsentVerificationResult as R, UserConsentVerifier, UserConsentVerifierAvailability as D}, Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop}, core::{HSTRING, factory}};
    let guasto = |e: windows::core::Error| tr!("Windows Hello non risponde: {0}", e.message());
    let c = UserConsentVerifier::CheckAvailabilityAsync().and_then(|x| x.join()).map_err(guasto)?;
    // Per togliere il PIN da Windows serve il PIN: senza più nulla da verificare non si resta chiusi fuori.
    if c == D::NotConfiguredForUser { return if accende { Err(tr!("Prima imposta Windows Hello: Impostazioni di Windows → Account → Opzioni di accesso.")) } else { Ok(()) } }
    if c == D::DisabledByPolicy { return Err(tr!("Windows Hello è disattivato dai criteri di questo PC. Puoi aprire Posta nel browser.")) }
    if c == D::DeviceNotPresent { return Err(tr!("Qui Windows Hello non è disponibile (succede col desktop remoto). Puoi aprire Posta nel browser.")) }
    let testo = HSTRING::from(if accende { tr!("Attiva il blocco di Posta") } else { tr!("Conferma che sei tu per aprire Posta") });
    let r = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
        .and_then(|i| unsafe { i.RequestVerificationForWindowAsync::<windows_future::IAsyncOperation<R>>(HWND(finestra as *mut _), &testo) }).and_then(|x| x.join()).map_err(guasto)?;
    match r {
        R::Verified => Ok(()),
        R::RetriesExhausted => Err(tr!("Troppi tentativi: riprova fra poco.")),
        R::DeviceBusy => Err(tr!("Il lettore è occupato: riprova.")),
        _ => Err(tr!("Non sbloccata.")),
    }
}
#[cfg(not(windows))]
async fn chiedi(_: &WebviewWindow, _: bool) -> Result<(), String> { Err(tr!("Disponibile solo su Windows")) }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn quando_si_chiude() {
        let (t, s) = (Instant::now(), Duration::from_secs);
        let mut d = Dentro::default();
        assert!(d.chiuso(t), "all'avvio è chiusa");
        (d.aperto, d.uso) = (true, Some(t));
        assert!(!d.chiuso(t + s(299)));
        assert!(d.chiuso(t + s(301)));
        assert!(d.chiuso(t), "una volta chiusa serve la verifica");
    }
}
