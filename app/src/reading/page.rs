//! The message itself: a web view placed inside our window, without network. The only script in it is ours, for the zoom (`pinch.js`): the message has none, the server takes them away and the page forbids them.
use slint::ComponentHandle;
use std::{
    cell::{Cell, RefCell},
    sync::{Arc, Mutex},
};
use wry::{
    NewWindowResponse, Rect, WebView, WebViewBuilder,
    dpi::{PhysicalPosition, PhysicalSize},
};

/// In the pixels of the screen: GTK has a scale of its own, different from the window's.
pub type Spot = (f32, f32, f32, f32);
/// On Linux GTK lays the page out again on its own when it appears, a few turns later and at the wrong size: for a while it's told again.
pub const HITS: u8 = if cfg!(target_os = "linux") { 12 } else { 0 };
thread_local!(static UNCOVERED: Cell<u8> = const { Cell::new(0) });
/// A web view went away or moved. Drawn by the processor only what changed is painted again, and what was behind the web view
/// hasn't changed: without this the old mail, or black, would stay there. For some turns, since the system takes it away in its own time.
pub fn uncovered() {
    UNCOVERED.set(15)
}
/// Whether the whole window is to be painted again at this turn.
pub fn to_repaint() -> bool {
    let n = UNCOVERED.get();
    UNCOVERED.set(n.saturating_sub(1));
    n > 0
}
/// The page a web view shows. WebView2 refuses as a string more than 2 MB, which a message with its pictures inside easily passes:
/// on Windows it asks us for it, at an address that exists only in that web view and never reaches the network.
#[derive(Default)]
#[cfg_attr(not(windows), allow(dead_code))]
pub struct Given {
    html: Arc<Mutex<String>>,
    turn: Cell<u32>,
}
#[cfg(windows)]
const OURS: &str = "https://posta-page.localhost/";
impl Given {
    /// A new address each time, or WebView2 would take it for the same page loaded again and keep its place.
    #[cfg(windows)]
    fn next(&self, html: String) -> String {
        *self.html.lock().unwrap() = html;
        self.turn.set(self.turn.get().wrapping_add(1));
        format!("{OURS}{}", self.turn.get())
    }
    #[cfg(windows)]
    pub fn begin<'a>(&self, b: WebViewBuilder<'a>, html: String) -> WebViewBuilder<'a> {
        use wry::{WebViewBuilderExtWindows, http::Response};
        let (page, u) = (self.html.clone(), self.next(html));
        b.with_https_scheme(true)
            .with_custom_protocol("posta-page".into(), move |_, r| {
                let ours = r.uri().path().trim_start_matches('/').parse::<u32>().is_ok();
                let body = if ours { page.lock().unwrap().clone().into_bytes() } else { vec![] };
                Response::builder()
                    .status(if ours { 200 } else { 404 })
                    .header("Content-Type", "text/html; charset=utf-8")
                    .header("Cache-Control", "no-store")
                    .body(body.into())
                    .expect("page")
            })
            .with_url(u)
    }
    #[cfg(windows)]
    pub fn load(&self, v: &WebView, html: String) -> wry::Result<()> {
        v.load_url(&self.next(html))
    }
    #[cfg(not(windows))]
    pub fn begin<'a>(&self, b: WebViewBuilder<'a>, html: String) -> WebViewBuilder<'a> {
        b.with_html(html)
    }
    #[cfg(not(windows))]
    pub fn load(&self, v: &WebView, html: String) -> wry::Result<()> {
        v.load_html(&html)
    }
}
/// Whether the web view is going to a page of ours, and not to a link.
pub fn is_ours(u: &str) -> bool {
    #[cfg(windows)]
    if u.strip_prefix(OURS).is_some_and(|n| n.parse::<u32>().is_ok()) {
        return true;
    }
    u.starts_with("about:") || u.starts_with("data:")
}
#[derive(Default)]
pub struct Page {
    given: Given,
    view: RefCell<Option<WebView>>,
    place: Cell<Spot>,
    yes: Cell<bool>,
    hits: Cell<u8>,
    html: RefCell<Option<String>>,
    /** Closed to free its memory: drawn again when seen. */
    gone: Cell<bool>,
    /** Out of sight, and told so. */
    resting: Cell<bool>,
}
pub fn spot(p: Spot) -> Rect {
    Rect {
        position: PhysicalPosition::new(p.0.round() as i32, p.1.round() as i32).into(),
        size: PhysicalSize::new(p.2.round().max(1.0) as u32, p.3.round().max(1.0) as u32).into(),
    }
}
pub fn move_to(v: &WebView, p: Spot) {
    #[cfg(target_os = "linux")]
    {
        use {
            gtk::prelude::{Cast, GtkWindowExt, WidgetExt},
            wry::WebViewExtUnix,
        };
        let w = v.webview();
        let k = w.scale_factor() as f32;
        if let Some(f) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) {
            f.resize((p.2 / k).max(1.0) as i32, (p.3 / k).max(1.0) as i32)
        }
    }
    let _ = v.set_bounds(spot(p));
}

/// One movement of a pinch, as the wheel `pinch.js` listens to: how much to turn it and the scale reached with that, since a single
/// turn is never more than 25. `scale` counts from when the fingers came down.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn turned(reached: f64, scale: f64) -> (f64, f64) {
    if !scale.is_finite() || scale <= 0.0 {
        return (0.0, reached);
    }
    let by = (-100.0 * (scale / reached).ln()).clamp(-25.0, 25.0);
    (by, reached * (-by / 100.0).exp())
}
/// WebKit would enlarge everything it shows, our header and buttons too: the touchpad's pinch is taken before it sees it, and given to `pinch.js`.
/// One page at a time, and never back to the one before: WebKit needn't keep any aside.
#[cfg(target_os = "linux")]
pub fn keep_little(v: &WebView) {
    use {
        webkit2gtk::{CacheModel, WebContextExt, WebViewExt},
        wry::WebViewExtUnix,
    };
    if let Some(c) = v.webview().context() {
        c.set_cache_model(CacheModel::DocumentViewer)
    }
}
#[cfg(target_os = "linux")]
fn take_pinches(v: &WebView) {
    use {
        gtk::{gdk, glib::Propagation, prelude::*},
        wry::WebViewExtUnix,
    };
    let reached = Cell::new(1.0);
    v.webview().connect_event(move |_, e| {
        let Some(e) = e.downcast_ref::<gdk::EventTouchpadPinch>() else { return Propagation::Proceed };
        match e.as_ref().phase as i32 {
            gdk::ffi::GDK_TOUCHPAD_GESTURE_PHASE_BEGIN => reached.set(1.0),
            gdk::ffi::GDK_TOUCHPAD_GESTURE_PHASE_UPDATE => {
                let (by, now) = turned(reached.get(), e.scale());
                reached.set(now);
                let (x, y) = e.position();
                if by != 0.0 {
                    crate::app::with(|a| a.page.enlarge(by, x, y))
                }
            }
            _ => {}
        }
        Propagation::Stop
    });
}

/// On an attachment the right button offers where to put it, in place of the page's own menu.
#[cfg(windows)]
fn right_click(v: &WebView) -> windows::core::Result<()> {
    use webview2_com::{
        ContextMenuRequestedEventHandler, CustomItemSelectedEventHandler,
        Microsoft::Web::WebView2::Win32::{
            COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND, ICoreWebView2_11, ICoreWebView2Environment9,
        },
        take_pwstr,
    };
    use windows::{
        Win32::System::Com::IStream,
        core::{BOOL, HSTRING, Interface, PWSTR},
    };
    use wry::WebViewExtWindows;
    let page: ICoreWebView2_11 = v.webview().cast()?;
    let maker: ICoreWebView2Environment9 = v.environment().cast()?;
    let asked = ContextMenuRequestedEventHandler::create(Box::new(move |_, args| {
        let Some(args) = args else { return Ok(()) };
        unsafe {
            let (target, mut linked) = (args.ContextMenuTarget()?, BOOL::default());
            target.HasLinkUri(&mut linked)?;
            if !linked.as_bool() {
                return Ok(());
            }
            let mut u = PWSTR::null();
            target.LinkUri(&mut u)?;
            let Some(base) = attachment_link(&take_pwstr(u)) else { return Ok(()) };
            let l = args.MenuItems()?;
            let mut count = 0;
            l.Count(&mut count)?;
            for _ in 0..count {
                l.RemoveValueAtIndex(0)?
            }
            for (n, (label, what_is)) in
                [(tr!("Scarica"), "salva"), (tr!("Scarica in una cartella…"), "dove")].into_iter().enumerate()
            {
                let i = maker.CreateContextMenuItem(
                    &HSTRING::from(label),
                    None::<&IStream>,
                    COREWEBVIEW2_CONTEXT_MENU_ITEM_KIND_COMMAND,
                )?;
                let u = format!("{base}{what_is}");
                let chosen = CustomItemSelectedEventHandler::create(Box::new(move |_, _| {
                    let u = u.clone();
                    crate::app::then(move |a| a.header_command(&u));
                    Ok(())
                }));
                let mut token = 0;
                i.add_CustomItemSelected(&chosen, &mut token)?;
                l.InsertValueAtIndex(n as u32, &i)?;
            }
        }
        Ok(())
    }));
    let mut token = 0;
    unsafe { page.add_ContextMenuRequested(&asked, &mut token) }
}
/// "posta:word/file/3/apri" → "posta:word/file/3/". None: it isn't an attachment. The word is checked when it's used.
#[cfg_attr(not(windows), allow(dead_code))]
fn attachment_link(u: &str) -> Option<String> {
    let mut p = u.strip_prefix("posta:")?.split('/');
    match (p.next(), p.next(), p.next(), p.next(), p.next()) {
        (Some(w), Some("file"), Some(n), Some(how), None) if how != "tutti" && n.parse::<usize>().is_ok() => {
            Some(format!("posta:{w}/file/{n}/"))
        }
        _ => None,
    }
}

/// In the builds for trying things out it stops there: the message would stay blank, and nobody would notice.
fn failed(e: &wry::Error) {
    eprintln!("pagina: {e}");
    if cfg!(debug_assertions) {
        std::process::exit(1)
    }
}

impl Page {
    pub fn show(&self, html: String) {
        self.gone.set(false);
        *self.html.borrow_mut() = Some(html)
    }
    /// The web view goes, with its processes: WebView2 alone takes some hundreds of MB. The next message makes it again.
    pub fn let_go(&self) {
        let Ok(mut v) = self.view.try_borrow_mut() else { return };
        if v.take().is_some() {
            uncovered();
            self.gone.set(true);
            *self.html.borrow_mut() = None;
            *self.given.html.lock().unwrap() = String::new()
        }
    }
    pub fn gone(&self) -> bool {
        self.gone.get()
    }
    /// Out of sight for now: WebView2 gives back what it can of its memory, and takes it again when seen.
    pub fn rest(&self, yes: bool) {
        if self.resting.get() == yes {
            return;
        }
        let Ok(v) = self.view.try_borrow() else { return };
        #[cfg(windows)]
        if let Some(v) = v.as_ref() {
            use wry::{MemoryUsageLevel, WebViewExtWindows};
            let _ = v.set_memory_usage_level(if yes { MemoryUsageLevel::Low } else { MemoryUsageLevel::Normal });
        }
        self.resting.set(yes && v.is_some());
    }
    /// Called at every turn: it follows the space left for it in the window. Made only when the first message is opened.
    pub fn follow<C: ComponentHandle>(&self, f: &C, place: Spot, is_visible: bool, outside: fn(String)) {
        let mut v = self.view.borrow_mut();
        if v.is_none() {
            if !is_visible || place.2 < 10.0 || self.html.borrow().is_none() {
                return;
            }
            let html = self.html.borrow_mut().take().unwrap_or_default();
            let built = self
                .given
                .begin(WebViewBuilder::new(), html)
                .with_bounds(spot(place))
                .with_initialization_script(include_str!("pinch.js"))
                .with_incognito(true)
                .with_focused(false)
                .with_devtools(false)
                // On: turned off, WebView2 throws the pinch of the touchpad away before the page sees it. `pinch.js` stops the zoom of the whole page.
                .with_hotkeys_zoom(true)
                .with_navigation_handler(move |u| {
                    let our = is_ours(&u);
                    if !our {
                        outside(u)
                    }
                    our
                })
                .with_new_window_req_handler(move |u, _| {
                    outside(u);
                    NewWindowResponse::Deny
                })
                .with_download_started_handler(|_, _| false)
                .build_as_child(&f.window().window_handle());
            match built {
                Ok(x) => {
                    #[cfg(windows)]
                    if let Err(e) = right_click(&x) {
                        eprintln!("tasto destro: {e}")
                    }
                    #[cfg(target_os = "linux")]
                    {
                        take_pinches(&x);
                        keep_little(&x)
                    }
                    *v = Some(x);
                    self.resting.set(false);
                    self.place.set(place);
                    self.yes.set(true);
                    self.hits.set(HITS)
                }
                Err(e) => failed(&e),
            }
            return;
        }
        let Some(x) = v.as_ref() else { return };
        if let Some(h) = self.html.borrow_mut().take() {
            if let Err(e) = self.given.load(x, h) {
                failed(&e)
            }
        }
        if is_visible != self.yes.get() {
            let _ = x.set_visible(is_visible);
            self.yes.set(is_visible);
            self.hits.set(HITS);
            uncovered()
        }
        let c = self.hits.get();
        if is_visible && (c > 0 || place != self.place.get()) {
            if place != self.place.get() {
                uncovered()
            }
            move_to(x, place);
            self.place.set(place);
            self.hits.set(c.saturating_sub(1))
        }
    }
    /// The header drawn again without moving the message. The addresses stay open if they were; with `keep` the menus too.
    /// False: there is no page yet, it has to be shown whole.
    pub fn renew(&self, header: &str, keep: bool) -> bool {
        let v = self.view.borrow();
        let Some(v) = v.as_ref() else { return false };
        let which = if keep { "details" } else { ".z" };
        v.evaluate_script(&format!("(()=>{{const r=document.querySelector('posta-header')?.shadowRoot;if(!r)return;const l=()=>[...r.querySelectorAll('{which}')],o=l().map(d=>d.open);r.innerHTML={};l().forEach((d,n)=>{{d.open=!!o[n]}})}})()", serde_json::Value::from(header)))
            .is_ok()
    }
    #[cfg(target_os = "linux")]
    fn enlarge(&self, by: f64, x: f64, y: f64) {
        let Ok(v) = self.view.try_borrow() else { return };
        if let Some(v) = v.as_ref() {
            let _ = v.evaluate_script(&format!("dispatchEvent(new WheelEvent('wheel',{{ctrlKey:true,cancelable:true,deltaY:{by},clientX:{x},clientY:{y}}}))"));
        }
    }
    /// For the tests: a pinch as the touchpad sends it, then whether only the message grew.
    #[cfg(all(target_os = "linux", debug_assertions))]
    pub fn try_pinch(&self) {
        use {
            gtk::{
                gdk::{self, ffi},
                glib::translate::{ToGlibPtr, from_glib_full},
                prelude::*,
            },
            wry::WebViewExtUnix,
        };
        let v = self.view.borrow();
        let Some(v) = v.as_ref() else {
            eprintln!("nessuna mail da ingrandire");
            std::process::exit(1)
        };
        let w = v.webview();
        let (Some(window), Some(pointer)) =
            (w.window(), gdk::Display::default().and_then(|d| d.default_seat()).and_then(|s| s.pointer()))
        else {
            eprintln!("niente finestra o puntatore");
            std::process::exit(1)
        };
        for (phase, scale) in [(0, 1.0), (1, 1.1), (1, 1.25), (1, 1.4), (2, 1.4)] {
            let e: gdk::Event = unsafe {
                let e = ffi::gdk_event_new(ffi::GDK_TOUCHPAD_PINCH);
                let p = e as *mut ffi::GdkEventTouchpadPinch;
                (*p).window = ToGlibPtr::<*mut ffi::GdkWindow>::to_glib_full(&window);
                (*p).phase = phase;
                (*p).n_fingers = 2;
                (*p).x = 200.0;
                (*p).y = 300.0;
                (*p).scale = scale;
                ffi::gdk_event_set_device(e, pointer.to_glib_none().0);
                from_glib_full(e)
            };
            w.event(&e);
        }
        let ask = "(()=>{const h=document.querySelector('posta-header'),m=h.nextElementSibling.firstElementChild;return [visualViewport.scale,Number(m.style.zoom||1)/(Number(m.dataset.zoom)||1)]})()";
        gtk::glib::timeout_add_local_once(std::time::Duration::from_millis(700), move || {
            crate::app::with(|a| {
                if let Some(v) = a.page.view.borrow().as_ref() {
                    let _ = v.evaluate_script_with_callback(ask, |r| {
                        let l: Vec<f64> = serde_json::from_str(&r).unwrap_or_default();
                        println!("pizzico: finestra {:?}, mail {:?}", l.first(), l.get(1));
                        if l.len() != 2 || (l[0] - 1.0).abs() > 0.01 || l[1] < 1.3 {
                            eprintln!("il pizzico non ingrandisce solo la mail: {r}");
                            std::process::exit(1)
                        }
                    });
                }
            })
        });
    }
    #[cfg(all(not(target_os = "linux"), debug_assertions))]
    pub fn try_pinch(&self) {}
    pub fn pressed(&self) {
        if let Some(v) = self.view.borrow().as_ref() {
            let _ = v.focus_parent();
        }
    }
    pub fn print_out(&self) {
        if let Some(v) = self.view.borrow().as_ref() {
            let _ = v.print();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_pinch_turns_the_wheel() {
        assert_eq!(turned(1.0, 1.0).0, 0.0);
        let (by, now) = turned(1.0, 1.1);
        assert!(by < 0.0 && (now - 1.1).abs() < 1e-9, "apart: larger");
        assert!(turned(1.0, 0.9).0 > 0.0, "together: smaller");
        // A quick one is more than a turn: what is left goes with the next.
        let (by, now) = turned(1.0, 2.0);
        assert!(by == -25.0 && now < 2.0 && turned(now, 2.0).0 < 0.0);
        for bad in [0.0, -1.0, f64::NAN, f64::INFINITY] {
            assert_eq!(turned(1.2, bad), (0.0, 1.2))
        }
    }
    #[test]
    fn only_our_pages_stay_in() {
        assert!(is_ours("about:blank") && !is_ours("https://example.com/1"));
        assert_eq!(is_ours("https://posta-page.localhost/7"), cfg!(windows));
        for u in [
            "https://posta-page.localhost/",
            "https://posta-page.localhost/x",
            "https://posta-page.localhost.example.com/1",
            "posta:w/archivia",
        ] {
            assert!(!is_ours(u), "{u}")
        }
    }
    #[test]
    fn the_right_button_knows_attachments() {
        assert_eq!(attachment_link("posta:w/file/3/apri").as_deref(), Some("posta:w/file/3/"));
        for u in [
            "posta:w/file/0/tutti",
            "posta:w/file/x/apri",
            "posta:w/archivia",
            "https://example.com/file/3/apri",
            "posta:w/file/3/apri/x",
        ] {
            assert_eq!(attachment_link(u), None, "{u}")
        }
    }
}
