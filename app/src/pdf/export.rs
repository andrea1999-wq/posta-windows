//! The open message as a PDF, saved among the attachments: drawn on white in a hidden web view of its own, so the one being read stays as it is.
use crate::{
    app::{App, then},
    document::{self, Way},
    file, themes,
};
use slint::ComponentHandle;
use std::{
    cell::{Cell, RefCell},
    path::{Path, PathBuf},
    rc::Rc,
};
use wry::{NewWindowResponse, PageLoadEvent, WebView, WebViewBuilder};

/// Out of the window. WebKit prints nothing from a view that was never shown: there it's shown, where nobody sees it.
const ASIDE: crate::page::Spot = (-4000.0, -4000.0, 900.0, 1200.0);
struct Work {
    v: WebView,
    to: PathBuf,
    gone: bool,
    round: u64,
}
thread_local! { static W: RefCell<Option<Work>> = const { RefCell::new(None) }; static ROUND: Cell<u64> = const { Cell::new(0) }; }

pub fn message(a: &Rc<App>) {
    let Some((html, css, drawn, header, name)) = a.for_paper() else { return };
    let (dir, folder_missing) = file::place(a.store.load().folder.as_deref());
    let to = match file::reserve(&dir, &format!("{}.pdf", file::folder_name(&name))) {
        Ok(f) => f,
        Err(e) => return a.mistake(&crate::app::on_disk(e)),
    };
    a.say(&tr!("Un momento…"));
    let round = ROUND.get() + 1;
    ROUND.set(round);
    let page = document::reading(&html, &css, Way::Light, drawn, &themes::theme("light", false).sheet(), 1.0, &header);
    let made = WebViewBuilder::new()
        .with_bounds(crate::page::spot(ASIDE))
        .with_visible(cfg!(target_os = "linux"))
        .with_incognito(true)
        .with_focused(false)
        .with_devtools(false)
        .with_html(page)
        .with_navigation_handler(|u| u.starts_with("about:") || u.starts_with("data:"))
        .with_new_window_req_handler(|_, _| NewWindowResponse::Deny)
        .with_download_started_handler(|_, _| false)
        .with_on_page_load_handler(move |e, _| {
            if matches!(e, PageLoadEvent::Finished) {
                then(move |a| write(a, round))
            }
        })
        .build_as_child(&a.f.window().window_handle());
    match made {
        Ok(v) => W.set(Some(Work { v, to, gone: folder_missing, round })),
        Err(e) => {
            eprintln!("esporta: {e}");
            let _ = std::fs::remove_file(&to);
            a.say(&tr!("Non riesco a creare il PDF."))
        }
    }
}
#[cfg(debug_assertions)]
thread_local!(static WRITTEN: Cell<bool> = const { Cell::new(false) });
/// For the guided try-outs.
#[cfg(debug_assertions)]
pub fn try_out() {
    if !WRITTEN.get() {
        eprintln!("il messaggio non è diventato un PDF");
        std::process::exit(1)
    }
}
fn write(a: &Rc<App>, round: u64) {
    let ok = W.with_borrow(|w| w.as_ref().filter(|w| w.round == round).is_none_or(|w| to_file(&w.v, &w.to, round)));
    if !ok {
        done(a, round, false)
    }
}
fn done(a: &Rc<App>, round: u64, ok: bool) {
    if W.with_borrow(|w| w.as_ref().is_none_or(|w| w.round != round)) {
        return;
    }
    let Some(w) = W.take() else { return };
    if !ok || std::fs::metadata(&w.to).map_or(0, |m| m.len()) == 0 {
        let _ = std::fs::remove_file(&w.to);
        return a.say(&tr!("Non riesco a creare il PDF."));
    }
    #[cfg(debug_assertions)]
    {
        println!("esportato: {} byte", std::fs::metadata(&w.to).map_or(0, |m| m.len()));
        if std::fs::read(&w.to).is_ok_and(|b| b.starts_with(b"%PDF")) {
            WRITTEN.set(true)
        }
    }
    let (d, label) = (
        w.to.parent().map(Path::to_path_buf).unwrap_or_default(),
        w.to.file_name().unwrap_or_default().to_string_lossy().to_string(),
    );
    a.notify(
        &if w.gone {
            tr!("La cartella scelta non c’è più: {0} è in Download", label)
        } else {
            tr!("Salvato: {0}", label)
        },
        Some((tr!("Apri la cartella"), Box::new(move |_| file::open(&d)))),
    );
}
#[cfg(windows)]
fn to_file(v: &WebView, to: &Path, round: u64) -> bool {
    use webview2_com::{
        Microsoft::Web::WebView2::Win32::{ICoreWebView2_7, ICoreWebView2PrintSettings},
        PrintToPdfCompletedHandler,
    };
    use windows::core::{HSTRING, Interface};
    use wry::WebViewExtWindows;
    let end = PrintToPdfCompletedHandler::create(Box::new(move |r, ok| {
        let ok = r.is_ok() && ok;
        then(move |a| done(a, round, ok));
        Ok(())
    }));
    v.webview()
        .cast::<ICoreWebView2_7>()
        .and_then(|p| unsafe {
            p.PrintToPdf(&HSTRING::from(to.as_os_str()), None::<&ICoreWebView2PrintSettings>, &end)
        })
        .inspect_err(|e| eprintln!("esporta: {e}"))
        .is_ok()
}
#[cfg(target_os = "linux")]
fn to_file(v: &WebView, to: &Path, round: u64) -> bool {
    use {
        gtk::glib,
        webkit2gtk::{PrintOperation, PrintOperationExt},
        wry::WebViewExtUnix,
    };
    let Ok(u) = glib::filename_to_uri(to, None) else { return false };
    let s = gtk::PrintSettings::new();
    // GTK finds its own "printer" by name, and the name is translated.
    s.set_printer(&glib::dgettext(Some("gtk30"), "Print to File"));
    s.set("output-uri", Some(&u));
    s.set("output-file-format", Some("pdf"));
    let p = PrintOperation::new(&v.webview());
    p.set_print_settings(&s);
    // After an error "finished" comes too: the first one counts.
    p.connect_failed(move |_, e| {
        eprintln!("esporta: {e}");
        then(move |a| done(a, round, false))
    });
    p.connect_finished(move |_| then(move |a| done(a, round, true)));
    p.print();
    true
}
