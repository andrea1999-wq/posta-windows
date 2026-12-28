#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
mod language;
mod header;
mod motion;
mod smart;
mod update;
mod more;
mod api;
mod app;
mod startup;
mod notices;
mod lock;
mod dark;
mod calendar;
mod uploads;
mod mailboxes;
mod conversations;
mod site_sign_in;
mod store;
mod recipients;
mod document;
mod events;
mod file;
mod filters;
mod sheet;
mod providers;
mod sections;
mod settings;
mod notifications;
mod page;
mod popups;
#[cfg(debug_assertions)]
mod walkthrough;
mod net;
mod stash;
mod composer;
mod panel;
mod security;
mod state;
mod themes;
mod dates;
mod tray;
mod users;
use slint::{CloseRequestResponse, Timer, TimerMode};
use std::{rc::Rc, sync::Arc, time::Duration};
slint::include_modules!();
/// XErrorEvent, as Xlib defines it. From 128 on the errors belong to extensions such as GLX; 3 and 9 are windows already gone.
#[cfg(target_os = "linux")]
#[allow(dead_code)]
#[repr(C)]
struct ErrorX { variant: std::ffi::c_int, display: *mut std::ffi::c_void, what_is: std::ffi::c_ulong, number: std::ffi::c_ulong, code: u8, request: u8, smaller: u8 }

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The web view needs X11: under Wayland both go through XWayland.
    #[cfg(target_os = "linux")]
    { unsafe { std::env::set_var("GDK_BACKEND", "x11"); std::env::remove_var("WAYLAND_DISPLAY");
        // The page is only text and pictures: without the graphics card it's just as fast, and it never comes out blank.
        for v in ["WEBKIT_DISABLE_COMPOSITING_MODE", "WEBKIT_DISABLE_DMABUF_RENDERER"] { if std::env::var_os(v).is_none() { std::env::set_var(v, "1") } } }
      gtk::init()?;
      // GTK and WebKit have connections of their own, but Xlib tells errors to everyone: the window would take theirs for its own and stop.
      slint::winit_030::winit::platform::x11::register_xlib_error_hook(Box::new(|_, e| { let e = unsafe { &*(e as *const ErrorX) }; eprintln!("X11: errore {} alla richiesta {}", e.code, e.request); e.code >= 128 || e.code == 3 || e.code == 9 })); }
    let hidden = std::env::args().any(|a| a == startup::HIDDEN || a == startup::HIDDEN_OLD);
    // Elsewhere with POSTA_PC_DATI: to try it without touching the real one.
    let dir = std::env::var_os("POSTA_PC_DATI").map(Into::into).unwrap_or_else(|| dirs::data_local_dir().unwrap_or_default().join("it.posta.pc"));
    // The web view's own files stay with ours, not next to the program.
    #[cfg(windows)]
    unsafe { std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir.join("pagine")) }
    let store = Arc::new(store::Store::open(dir.clone()));
    if startup::already_open(&dir) { return Ok(()) }
    file::discard_old();
    let ico = dir.join("posta.png");
    let _ = std::fs::write(&ico, include_bytes!("../icons/icon.png"));
    notifications::prepare(&ico);
    popups::prepare()?;
    let a = app::App::new(store.clone())?;
    tray::prepare(&a);
    // Closed, it stays next to the clock; one leaves from the menu there.
    a.f.window().on_close_requested(|| { app::then(|a| a.hide()); CloseRequestResponse::KeepWindowShown });
    // The keyboard comes back from the web views, and files can be dropped anywhere on the window.
    { use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::{ElementState, WindowEvent}};
      a.f.window().on_winit_window_event(|_, e| { match e {
          WindowEvent::MouseInput { state: ElementState::Pressed, .. } => { app::with(|a| a.page.pressed()); composer::pressed() }
          WindowEvent::DroppedFile(f) => { let f = f.clone(); app::then(move |a| composer::add(a, vec![f])) }
          _ => {} } EventResult::Propagate }); }
    if lock::closed(&a) { a.f.set_screen("blocco".into()) } else { a.begin() }
    // With the computer: as chosen for that. Opened by hand: as chosen for this.
    if std::env::args().any(|a| a == startup::LARGE) { a.front_as(true) } else if !hidden { a.front() }
    notices::spin(&a);
    a.rt.spawn(update::spin(store));
    #[cfg(debug_assertions)]
    walkthrough::walk(&a);
    let (round, guard) = (Timer::default(), Timer::default());
    let b = Rc::downgrade(&a);
    round.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        #[cfg(target_os = "linux")]
        while gtk::events_pending() { gtk::main_iteration_do(false); }
        if let Some(a) = b.upgrade() { a.round() }
    });
    let b = Rc::downgrade(&a);
    guard.start(TimerMode::Repeated, Duration::from_secs(5), move || if let Some(a) = b.upgrade() { lock::watch(&a); update::BUSY.store(a.busy(), std::sync::atomic::Ordering::Relaxed) });
    slint::run_event_loop_until_quit()?;
    // Whatever is still going on must not keep the program open.
    std::process::exit(0)
}
