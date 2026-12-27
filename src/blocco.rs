//! The lock with Windows Hello: fingerprint, face or PIN at the start and after five minutes without using the window.
//! It protects from whoever sits at a computer left open; the files are protected by the Windows sign-in.
use crate::app::{App, poi};
use std::{cell::RefCell, rc::Rc, time::{Duration, Instant}};

const PAUSA: Duration = Duration::from_secs(5 * 60);
#[derive(Default)]
struct Dentro { aperto: bool, uso: Option<Instant>, chiede: bool }
impl Dentro {
    fn chiuso(&mut self, ora: Instant) -> bool {
        if self.uso.is_none_or(|t| ora.saturating_duration_since(t) > PAUSA) { self.aperto = false }
        !self.aperto
    }
}
thread_local!(static D: RefCell<Dentro> = Default::default());

pub fn attivo(a: &App) -> bool { cfg!(windows) && a.dati.leggi().blocco }
pub fn chiuso(a: &App) -> bool { attivo(a) && D.with_borrow_mut(|d| d.chiuso(Instant::now())) }
/// Every few seconds: as long as the window is the one in front it stays open. It holds after the computer sleeps, too.
pub fn guarda(a: &Rc<App>) {
    if !attivo(a) || a.f.get_schermata() != "posta" { return }
    if chiuso(a) { a.blocca() } else if davanti(a) { D.with_borrow_mut(|d| d.uso = Some(Instant::now())) }
}
#[cfg(windows)]
pub fn finestra(a: &App) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::ComponentHandle;
    match a.f.window().window_handle().window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(), _ => 0 }
}
#[cfg(windows)]
fn davanti(a: &App) -> bool { unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0 as isize == finestra(a) }
#[cfg(not(windows))]
fn davanti(_: &App) -> bool { true }

/// Asks for the check, then does what was wanted. One question at a time.
pub fn verifica(a: &Rc<App>, accende: bool, poi_fai: impl FnOnce(&Rc<App>, Result<(), String>) + Send + 'static) {
    if D.with_borrow_mut(|d| std::mem::replace(&mut d.chiede, true)) { return }
    #[cfg(windows)]
    let f = finestra(a);
    #[cfg(not(windows))]
    let f = 0;
    a.rt.spawn_blocking(move || {
        let r = hello(f, accende);
        poi(move |a| { D.with_borrow_mut(|d| { d.chiede = false; if r.is_ok() { (d.aperto, d.uso) = (true, Some(Instant::now())) } }); poi_fai(a, r) });
    });
}
pub fn sblocca(a: &Rc<App>) { a.f.set_errore("".into()); verifica(a, false, |a, r| match r { Ok(()) => a.comincia(), Err(e) => a.f.set_errore(e.into()) }) }
/// Turned on or off only after the check.
pub fn cambia(a: &Rc<App>, si: bool) { verifica(a, si, move |a, r| { match r { Ok(()) => a.dati.cambia(|i| i.blocco = si), Err(e) => a.di(&e) } crate::vassoio::aggiorna(a) }) }

#[cfg(windows)]
fn hello(finestra: isize, accende: bool) -> Result<(), String> {
    use windows::{Security::Credentials::UI::{UserConsentVerificationResult as R, UserConsentVerifier, UserConsentVerifierAvailability as D}, Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop}, core::{HSTRING, factory}};
    let guasto = |e: windows::core::Error| tr!("Windows Hello non risponde: {0}", e.message());
    let c = UserConsentVerifier::CheckAvailabilityAsync().and_then(|x| x.join()).map_err(guasto)?;
    // Taking the PIN away from Windows needs the PIN: with nothing left to check nobody stays locked out.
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
fn hello(_: isize, _: bool) -> Result<(), String> { Err(tr!("Disponibile solo su Windows")) }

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
