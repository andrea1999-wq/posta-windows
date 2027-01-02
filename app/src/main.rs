#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
#[macro_use]
#[path = "core/language.rs"]
mod language;
#[path = "calendar/alerts.rs"]
mod alerts;
#[path = "core/api.rs"]
mod api;
#[path = "window/app/mod.rs"]
mod app;
#[path = "settings/assistants.rs"]
mod assistants;
#[path = "reading/attached.rs"]
mod attached;
#[path = "answers/away.rs"]
mod away;
#[path = "calendar/calendar.rs"]
mod calendar;
#[path = "signatures/choose.rs"]
mod choose;
#[path = "offline/collect.rs"]
mod collect;
#[path = "writing/composer/mod.rs"]
mod composer;
#[path = "calendar/connected.rs"]
mod connected;
#[path = "list/conversations.rs"]
mod conversations;
#[path = "reading/dark.rs"]
mod dark;
#[path = "core/dates.rs"]
mod dates;
#[path = "reading/document.rs"]
mod document;
#[path = "calendar/event.rs"]
mod event;
#[path = "calendar/event_file.rs"]
mod event_file;
#[path = "calendar/events.rs"]
mod events;
#[path = "pdf/export.rs"]
mod export;
#[path = "reading/file.rs"]
mod file;
#[path = "transfer/files.rs"]
mod files;
#[path = "list/filters.rs"]
mod filters;
#[path = "reading/header.rs"]
mod header;
#[path = "calendar/invites.rs"]
mod invites;
#[path = "offline/kept.rs"]
mod kept;
#[cfg(not(windows))]
#[path = "core/keyring.rs"]
mod keyring;
#[path = "window/lock.rs"]
mod lock;
#[path = "window/mail_links.rs"]
mod mail_links;
#[path = "settings/mail_settings.rs"]
mod mail_settings;
#[path = "mailboxes/mailboxes.rs"]
mod mailboxes;
#[path = "list/more.rs"]
mod more;
#[path = "appearance/motion.rs"]
mod motion;
#[path = "core/net.rs"]
mod net;
#[path = "settings/notice_settings.rs"]
mod notice_settings;
#[path = "notices/notices.rs"]
mod notices;
#[path = "notices/notifications.rs"]
mod notifications;
#[path = "offline/offline.rs"]
mod offline;
#[path = "transfer/options.rs"]
mod options;
#[path = "reading/page.rs"]
mod page;
#[path = "writing/panel.rs"]
mod panel;
#[path = "pdf/reader.rs"]
mod pdf;
#[path = "reading/pec.rs"]
mod pec;
#[path = "calendar/places.rs"]
mod places;
#[path = "notices/popup_queue.rs"]
mod popup_queue;
#[path = "notices/popups.rs"]
mod popups;
#[path = "mailboxes/private_window.rs"]
mod private_window;
#[path = "mailboxes/providers.rs"]
mod providers;
#[path = "writing/recipients.rs"]
mod recipients;
#[path = "calendar/reminders.rs"]
mod reminders;
#[path = "answers/replies.rs"]
mod replies;
#[path = "offline/search.rs"]
mod search;
#[path = "settings/sections.rs"]
mod sections;
#[path = "settings/security.rs"]
mod security;
#[path = "settings/server_sign_ins.rs"]
mod server_sign_ins;
#[path = "settings/settings.rs"]
mod settings;
#[path = "appearance/sheet.rs"]
mod sheet;
#[path = "signatures/settings.rs"]
mod signatures;
#[path = "mailboxes/site_sign_in.rs"]
mod site_sign_in;
#[path = "list/smart.rs"]
mod smart;
#[path = "notices/sounds.rs"]
mod sounds;
#[path = "window/startup.rs"]
mod startup;
#[path = "core/stash.rs"]
mod stash;
#[path = "list/state.rs"]
mod state;
#[path = "core/store.rs"]
mod store;
#[path = "reading/summary.rs"]
mod summary;
#[path = "appearance/themes.rs"]
mod themes;
#[path = "transfer/settings.rs"]
mod transfer;
#[path = "window/tray.rs"]
mod tray;
#[path = "updates/update.rs"]
mod update;
#[path = "writing/uploads.rs"]
mod uploads;
#[path = "settings/users.rs"]
mod users;
#[path = "writing/wait.rs"]
mod wait;
#[path = "answers/waiting.rs"]
mod waiting;
#[cfg(debug_assertions)]
#[path = "window/walkthrough.rs"]
mod walkthrough;
#[path = "core/tunnel.rs"]
mod tunnel;
#[path = "core/way.rs"]
mod way;
#[path = "settings/way_settings.rs"]
mod way_settings;
use slint::{CloseRequestResponse, Timer, TimerMode};
use std::{rc::Rc, sync::Arc, time::Duration};
slint::include_modules!();
/// XErrorEvent, as Xlib defines it. From 128 on the errors belong to extensions such as GLX; 3 and 9 are windows already gone.
#[cfg(target_os = "linux")]
#[allow(dead_code)]
#[repr(C)]
struct ErrorX {
    variant: std::ffi::c_int,
    display: *mut std::ffi::c_void,
    what_is: std::ffi::c_ulong,
    number: std::ffi::c_ulong,
    code: u8,
    request: u8,
    smaller: u8,
}

/// GTK_IM_MODULE without the input methods that only work under Wayland. None: nothing is left, GTK chooses by itself.
#[cfg(target_os = "linux")]
fn input_methods(m: &str) -> Option<String> {
    let l: Vec<_> = m.split(':').filter(|x| !x.is_empty() && !x.starts_with("wayland")).collect();
    (!l.is_empty()).then(|| l.join(":"))
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The web view needs X11: under Wayland both go through XWayland.
    #[cfg(target_os = "linux")]
    {
        unsafe {
            std::env::set_var("GDK_BACKEND", "x11");
            std::env::remove_var("WAYLAND_DISPLAY");
            // Chosen for the whole session, the Wayland input method would be loaded here too, and GTK on X11 crashes at the first web view.
            if let Ok(m) = std::env::var("GTK_IM_MODULE") {
                match input_methods(&m) {
                    Some(m) => std::env::set_var("GTK_IM_MODULE", m),
                    None => std::env::remove_var("GTK_IM_MODULE"),
                }
            }
            // The page is only text and pictures: without the graphics card it's just as fast, and it never comes out blank.
            for v in ["WEBKIT_DISABLE_COMPOSITING_MODE", "WEBKIT_DISABLE_DMABUF_RENDERER"] {
                if std::env::var_os(v).is_none() {
                    std::env::set_var(v, "1")
                }
            }
        }
        gtk::init()?;
        // GTK and WebKit have connections of their own, but Xlib tells errors to everyone: the window would take theirs for its own and stop.
        slint::winit_030::winit::platform::x11::register_xlib_error_hook(Box::new(|_, e| {
            let e = unsafe { &*(e as *const ErrorX) };
            eprintln!("X11: errore {} alla richiesta {}", e.code, e.request);
            e.code >= 128 || e.code == 3 || e.code == 9
        }));
    }
    // Not `args()`, which stops the program at a word that isn't proper text: a link comes from anywhere.
    let words: Vec<String> = std::env::args_os().map(|w| w.to_string_lossy().into_owned()).collect();
    let hidden = words.iter().any(|w| w == startup::HIDDEN || w == startup::HIDDEN_OLD);
    let link = mail_links::given(&words);
    // Elsewhere with POSTA_APP_DATA: to try it without touching the real one.
    let elsewhere = std::env::var_os("POSTA_APP_DATA").map(std::path::PathBuf::from);
    let older = if elsewhere.is_none() { dirs::config_dir().map(|d| d.join("it.posta.app")) } else { None };
    let dir = elsewhere.unwrap_or_else(|| dirs::data_local_dir().unwrap_or_default().join("it.posta.app"));
    // The web view's own files stay with ours, not next to the program.
    #[cfg(windows)]
    unsafe {
        std::env::set_var("WEBVIEW2_USER_DATA_FOLDER", dir.join("pagine"))
    }
    let store = Arc::new(store::Store::open_from(dir.clone(), older.as_deref()));
    tunnel::remember(store.clone());
    // Before any window: who draws it, as chosen in "Questo computer". SLINT_BACKEND, if given, wins, to try the other one.
    if std::env::var_os("SLINT_BACKEND").is_none() {
        unsafe { std::env::set_var("SLINT_BACKEND", store.load().backend()) }
    }
    // The letters of the site. Slint would take the plain "Segoe UI": on Windows 11 the browser uses the variable one, with every weight.
    // The plain one and the symbols stay behind it, for what it lacks. On Windows 10 it isn't there, and nothing changes.
    #[cfg(windows)]
    {
        let fonts = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or("C:\\Windows".into())).join("Fonts");
        let variable = fonts.join("SegUIVar.ttf");
        if variable.is_file()
            && std::env::var_os("SLINT_DEFAULT_FONT").is_none()
            && let Ok(others) = std::env::join_paths(["segoeui.ttf", "seguisym.ttf"].map(|f| fonts.join(f)))
        {
            unsafe {
                std::env::set_var("SLINT_DEFAULT_FONT", variable);
                std::env::set_var("SLINT_FONT_PATH", others)
            }
            themes::DENSER.store(true, std::sync::atomic::Ordering::Relaxed);
        }
    }
    if startup::already_open(&dir, link.as_deref()) {
        return Ok(());
    }
    store.leave_older();
    file::discard_old();
    let ico = dir.join("posta.png");
    let _ = std::fs::write(&ico, include_bytes!("../icons/icon.png"));
    notifications::prepare(&ico);
    popups::prepare()?;
    let a = app::App::new(store.clone())?;
    tray::prepare(&a);
    // Closed, it stays next to the clock; one leaves from the menu there.
    a.f.window().on_close_requested(|| {
        app::then(|a| a.hide());
        CloseRequestResponse::KeepWindowShown
    });
    // The keyboard comes back from the web views, and files can be dropped anywhere on the window.
    {
        use slint::winit_030::{
            EventResult, WinitWindowAccessor,
            winit::event::{ElementState, WindowEvent},
        };
        a.f.window().on_winit_window_event(|_, e| {
            match e {
                WindowEvent::MouseInput { state: ElementState::Pressed, .. } => {
                    app::with(|a| a.page.pressed());
                    composer::pressed()
                }
                WindowEvent::DroppedFile(f) => {
                    let f = f.clone();
                    app::then(move |a| composer::add(a, vec![f]))
                }
                // Back from the settings of the system, where the default program may have changed.
                WindowEvent::Focused(true) => app::then(mail_links::ask),
                _ => {}
            }
            EventResult::Propagate
        });
    }
    if lock::closed(&a) {
        a.f.set_screen("blocco".into())
    } else {
        a.begin()
    }
    // With the computer: as chosen for that. Opened by hand: as chosen for this.
    if words.iter().any(|w| w == startup::LARGE) {
        a.front_as(true)
    } else if !hidden {
        a.front()
    }
    if let Some(link) = link {
        mail_links::open_when_ready(link)
    }
    notices::run(&a);
    a.rt.spawn(update::run(store));
    #[cfg(debug_assertions)]
    walkthrough::walk(&a);
    let (round, guard) = (Rc::new(Timer::default()), Timer::default());
    let (b, r) = (Rc::downgrade(&a), Rc::downgrade(&round));
    // Every frame while the window is seen; with it away and nothing to show, four times a second, so the computer can rest.
    round.start(TimerMode::Repeated, FAST, move || {
        #[cfg(target_os = "linux")]
        while gtk::events_pending() {
            gtk::main_iteration_do(false);
        }
        let Some(a) = b.upgrade() else { return };
        a.round();
        if let Some(r) = r.upgrade() {
            let every = pace(a.still());
            if r.interval() != every {
                r.set_interval(every)
            }
        }
    });
    let b = Rc::downgrade(&a);
    guard.start(TimerMode::Repeated, Duration::from_secs(5), move || {
        if let Some(a) = b.upgrade() {
            lock::watch(&a);
            a.watch_away();
            collect::tick(&a);
            update::BUSY.store(a.busy(), std::sync::atomic::Ordering::Relaxed)
        }
    });
    slint::run_event_loop_until_quit()?;
    // Whatever is still going on must not keep the program open.
    std::process::exit(0)
}

const FAST: Duration = Duration::from_millis(16);
const SLOW: Duration = Duration::from_millis(250);
fn pace(still: bool) -> Duration {
    if still { SLOW } else { FAST }
}

#[cfg(test)]
mod pace_tests {
    #[test]
    fn slow_only_when_still() {
        assert_eq!((super::pace(true), super::pace(false)), (super::SLOW, super::FAST))
    }
}
#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn the_wayland_input_method_is_left_out() {
        for (m, left) in [
            ("wayland", None),
            ("", None),
            ("waylandgtk", None),
            ("wayland:ibus", Some("ibus")),
            ("fcitx:xim", Some("fcitx:xim")),
        ] {
            assert_eq!(super::input_methods(m).as_deref(), left, "{m}")
        }
    }
}
