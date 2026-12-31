//! The lock with Windows Hello: fingerprint, face or PIN at the start and after five minutes without using the window.
//! It protects from whoever sits at a computer left open; the files are protected by the Windows sign-in.
use crate::app::{App, then};
use std::{
    cell::RefCell,
    rc::Rc,
    time::{Duration, Instant},
};

const PAUSE: Duration = Duration::from_secs(5 * 60);
#[derive(Default)]
struct Inner {
    is_open: bool,
    usage: Option<Instant>,
    asks: bool,
}
impl Inner {
    fn closed(&mut self, now: Instant) -> bool {
        if self.usage.is_none_or(|t| now.saturating_duration_since(t) > PAUSE) {
            self.is_open = false
        }
        !self.is_open
    }
}
thread_local!(static D: RefCell<Inner> = Default::default());

pub fn active(a: &App) -> bool {
    cfg!(windows) && a.store.load().lock
}
pub fn closed(a: &App) -> bool {
    active(a) && D.with_borrow_mut(|d| d.closed(Instant::now()))
}
/// Every few seconds: as long as the window is the one in front it stays open. It holds after the computer sleeps, too.
pub fn watch(a: &Rc<App>) {
    if !active(a) || a.f.get_screen() != "posta" {
        return;
    }
    if closed(a) {
        a.lock_it()
    } else if front(a) {
        D.with_borrow_mut(|d| d.usage = Some(Instant::now()))
    }
}
#[cfg(windows)]
pub fn window(a: &App) -> isize {
    use slint::ComponentHandle;
    handle(a.f.window())
}
#[cfg(windows)]
pub fn handle(w: &slint::Window) -> isize {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match w.window_handle().window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}
#[cfg(windows)]
fn front(a: &App) -> bool {
    unsafe { windows::Win32::UI::WindowsAndMessaging::GetForegroundWindow() }.0 as isize == window(a)
}
#[cfg(not(windows))]
fn front(_: &App) -> bool {
    true
}

/// Asks for the check, then does what was wanted. One question at a time.
pub fn verify(a: &Rc<App>, turns_on: bool, then_do: impl FnOnce(&Rc<App>, Result<(), String>) + Send + 'static) {
    if D.with_borrow_mut(|d| std::mem::replace(&mut d.asks, true)) {
        return;
    }
    #[cfg(windows)]
    let f = window(a);
    #[cfg(not(windows))]
    let f = 0;
    a.rt.spawn_blocking(move || {
        let r = hello(f, turns_on);
        then(move |a| {
            D.with_borrow_mut(|d| {
                d.asks = false;
                if r.is_ok() {
                    (d.is_open, d.usage) = (true, Some(Instant::now()))
                }
            });
            then_do(a, r)
        });
    });
}
pub fn unlock(a: &Rc<App>) {
    a.f.set_error("".into());
    verify(a, false, |a, r| match r {
        Ok(()) => a.begin(),
        Err(e) => a.f.set_error(e.into()),
    })
}
/// Turned on or off only after the check.
pub fn change(a: &Rc<App>, yes: bool) {
    verify(a, yes, move |a, r| {
        match r {
            Ok(()) => a.store.change(|i| i.lock = yes),
            Err(e) => a.say(&e),
        }
        crate::tray::update(a)
    })
}

#[cfg(windows)]
fn hello(window: isize, turns_on: bool) -> Result<(), String> {
    use windows::{
        Security::Credentials::UI::{
            UserConsentVerificationResult as R, UserConsentVerifier, UserConsentVerifierAvailability as D,
        },
        Win32::{Foundation::HWND, System::WinRT::IUserConsentVerifierInterop},
        core::{HSTRING, factory},
    };
    let fault = |e: windows::core::Error| tr!("Windows Hello non risponde: {0}", e.message());
    let c = UserConsentVerifier::CheckAvailabilityAsync().and_then(|x| x.join()).map_err(fault)?;
    // Taking the PIN away from Windows needs the PIN: with nothing left to check nobody stays locked out.
    if c == D::NotConfiguredForUser {
        return if turns_on {
            Err(tr!("Prima imposta Windows Hello: Impostazioni di Windows → Account → Opzioni di accesso."))
        } else {
            Ok(())
        };
    }
    if c == D::DisabledByPolicy {
        return Err(tr!("Windows Hello è disattivato dai criteri di questo PC. Puoi aprire Posta nel browser."));
    }
    if c == D::DeviceNotPresent {
        return Err(tr!(
            "Qui Windows Hello non è disponibile (succede col desktop remoto). Puoi aprire Posta nel browser."
        ));
    }
    let caption = HSTRING::from(if turns_on {
        tr!("Attiva il blocco di Posta")
    } else {
        tr!("Conferma che sei tu per aprire Posta")
    });
    let r = factory::<UserConsentVerifier, IUserConsentVerifierInterop>()
        .and_then(|i| unsafe {
            i.RequestVerificationForWindowAsync::<windows_future::IAsyncOperation<R>>(HWND(window as *mut _), &caption)
        })
        .and_then(|x| x.join())
        .map_err(fault)?;
    match r {
        R::Verified => Ok(()),
        R::RetriesExhausted => Err(tr!("Troppi tentativi: riprova fra poco.")),
        R::DeviceBusy => Err(tr!("Il lettore è occupato: riprova.")),
        _ => Err(tr!("Non sbloccata.")),
    }
}
#[cfg(not(windows))]
fn hello(_: isize, _: bool) -> Result<(), String> {
    Err(tr!("Disponibile solo su Windows"))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn when_it_closes() {
        let (t, s) = (Instant::now(), Duration::from_secs);
        let mut d = Inner::default();
        assert!(d.closed(t), "all'avvio è chiusa");
        (d.is_open, d.usage) = (true, Some(t));
        assert!(!d.closed(t + s(299)));
        assert!(d.closed(t + s(301)));
        assert!(d.closed(t), "una volta chiusa serve la verifica");
    }
}
