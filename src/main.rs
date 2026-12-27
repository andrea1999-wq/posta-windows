#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
mod lingua;
mod aggiorna;
mod altro;
mod api;
mod app;
mod avvio;
mod avvisi;
mod blocco;
mod buio;
mod calendario;
mod carico;
mod caselle;
mod conversazioni;
mod dal_sito;
mod dati;
mod destinatari;
mod documento;
mod eventi;
mod file;
mod filtri;
mod foglio;
mod fornitori;
mod impostazioni;
mod notifiche;
mod pagina;
#[cfg(debug_assertions)]
mod prova;
mod rete;
mod scorta;
mod scrivi;
mod sicurezza;
mod stato;
mod temi;
mod tempo;
mod vassoio;
use slint::{CloseRequestResponse, Timer, TimerMode};
use std::{rc::Rc, sync::Arc, time::Duration};
slint::include_modules!();
/// XErrorEvent, as Xlib defines it. From 128 on the errors belong to extensions such as GLX; 3 and 9 are windows already gone.
#[cfg(target_os = "linux")]
#[allow(dead_code)]
#[repr(C)]
struct ErroreX { tipo: std::ffi::c_int, schermo: *mut std::ffi::c_void, cosa: std::ffi::c_ulong, numero: std::ffi::c_ulong, codice: u8, richiesta: u8, minore: u8 }

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The web view needs X11: under Wayland both go through XWayland.
    #[cfg(target_os = "linux")]
    { unsafe { std::env::set_var("GDK_BACKEND", "x11"); std::env::remove_var("WAYLAND_DISPLAY");
        // The page is only text and pictures: without the graphics card it's just as fast, and it never comes out blank.
        for v in ["WEBKIT_DISABLE_COMPOSITING_MODE", "WEBKIT_DISABLE_DMABUF_RENDERER"] { if std::env::var_os(v).is_none() { std::env::set_var(v, "1") } } }
      gtk::init()?;
      // GTK and WebKit have connections of their own, but Xlib tells errors to everyone: the window would take theirs for its own and stop.
      slint::winit_030::winit::platform::x11::register_xlib_error_hook(Box::new(|_, e| { let e = unsafe { &*(e as *const ErroreX) }; eprintln!("X11: errore {} alla richiesta {}", e.codice, e.richiesta); e.codice >= 128 || e.codice == 3 || e.codice == 9 })); }
    let nascosta = std::env::args().any(|a| a == avvio::NASCOSTA);
    // Elsewhere with POSTA_PC_DATI: to try it without touching the real one.
    let dir = std::env::var_os("POSTA_PC_DATI").map(Into::into).unwrap_or_else(|| dirs::data_local_dir().unwrap_or_default().join("it.posta.pc"));
    // The web view's own files stay with ours, not next to the program.
    #[cfg(windows)]
    unsafe { std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir.join("pagine")) }
    let dati = Arc::new(dati::Dati::apri(dir.clone()));
    if avvio::gia_aperta(&dir) { return Ok(()) }
    file::butta_vecchi();
    let ico = dir.join("posta.png");
    let _ = std::fs::write(&ico, include_bytes!("../icons/icon.png"));
    notifiche::prepara(&ico);
    let a = app::App::nuova(dati.clone())?;
    vassoio::prepara(&a);
    // Closed, it stays next to the clock; one leaves from the menu there.
    a.f.window().on_close_requested(|| { app::poi(|a| a.nascondi()); CloseRequestResponse::KeepWindowShown });
    // The keyboard comes back from the web views, and files can be dropped anywhere on the window.
    { use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::{ElementState, WindowEvent}};
      a.f.window().on_winit_window_event(|_, e| { match e {
          WindowEvent::MouseInput { state: ElementState::Pressed, .. } => { app::con(|a| a.pagina.premuta()); scrivi::premuta() }
          WindowEvent::DroppedFile(f) => { let f = f.clone(); app::poi(move |a| scrivi::aggiungi(a, vec![f])) }
          _ => {} } EventResult::Propagate }); }
    if blocco::chiuso(&a) { a.f.set_schermata("blocco".into()) } else { a.comincia() }
    if !nascosta { a.davanti() }
    avvisi::gira(&a);
    a.rt.spawn(aggiorna::gira(dati));
    #[cfg(debug_assertions)]
    prova::cammina(&a);
    let (giro, guardia) = (Timer::default(), Timer::default());
    let b = Rc::downgrade(&a);
    giro.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        #[cfg(target_os = "linux")]
        while gtk::events_pending() { gtk::main_iteration_do(false); }
        if let Some(a) = b.upgrade() { a.giro() }
    });
    let b = Rc::downgrade(&a);
    guardia.start(TimerMode::Repeated, Duration::from_secs(5), move || if let Some(a) = b.upgrade() { blocco::guarda(&a); aggiorna::OCCUPATA.store(a.occupata(), std::sync::atomic::Ordering::Relaxed) });
    slint::run_event_loop_until_quit()?;
    // Whatever is still going on must not keep the program open.
    std::process::exit(0)
}
