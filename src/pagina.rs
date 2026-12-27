//! The message itself: a web view placed inside our window, without scripts and without network.
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use wry::{NewWindowResponse, Rect, WebView, WebViewBuilder, dpi::{PhysicalPosition, PhysicalSize}};

/// In the pixels of the screen: GTK has a scale of its own, different from the window's.
pub type Posto = (f32, f32, f32, f32);
/// On Linux GTK lays the page out again on its own when it appears, a few turns later and at the wrong size: for a while it's told again.
pub const COLPI: u8 = if cfg!(target_os = "linux") { 12 } else { 0 };
#[derive(Default)]
pub struct Pagina { vista: RefCell<Option<WebView>>, dove: Cell<Posto>, si: Cell<bool>, colpi: Cell<u8>, html: RefCell<Option<String>> }
pub fn posto(p: Posto) -> Rect { Rect { position: PhysicalPosition::new(p.0.round() as i32, p.1.round() as i32).into(), size: PhysicalSize::new(p.2.round().max(1.0) as u32, p.3.round().max(1.0) as u32).into() } }
pub fn sposta(v: &WebView, p: Posto) {
    #[cfg(target_os = "linux")]
    {
        use {gtk::{glib::Cast, prelude::{GtkWindowExt, WidgetExt}}, wry::WebViewExtUnix};
        let w = v.webview(); let k = w.scale_factor() as f32;
        if let Some(f) = w.toplevel().and_then(|t| t.downcast::<gtk::Window>().ok()) { f.resize((p.2 / k).max(1.0) as i32, (p.3 / k).max(1.0) as i32) }
    }
    let _ = v.set_bounds(posto(p));
}

impl Pagina {
    pub fn mostra(&self, html: String) { *self.html.borrow_mut() = Some(html) }
    /// Called at every turn: it follows the space left for it in the window. Made only when the first message is opened.
    pub fn segui<C: ComponentHandle>(&self, f: &C, dove: Posto, visibile: bool, fuori: fn(String)) {
        let mut v = self.vista.borrow_mut();
        if v.is_none() {
            if !visibile || dove.2 < 10.0 || self.html.borrow().is_none() { return }
            let html = self.html.borrow_mut().take().unwrap_or_default();
            let fatta = WebViewBuilder::new().with_bounds(posto(dove)).with_javascript_disabled().with_incognito(true).with_focused(false).with_devtools(false).with_hotkeys_zoom(true).with_html(html)
                .with_navigation_handler(move |u| { let nostra = u.starts_with("about:") || u.starts_with("data:"); if !nostra { fuori(u) } nostra })
                .with_new_window_req_handler(move |u, _| { fuori(u); NewWindowResponse::Deny })
                .with_download_started_handler(|_, _| false)
                .build_as_child(&f.window().window_handle());
            match fatta { Ok(x) => { *v = Some(x); self.dove.set(dove); self.si.set(true); self.colpi.set(COLPI) } Err(e) => eprintln!("pagina: {e}") }
            return;
        }
        let Some(x) = v.as_ref() else { return };
        if let Some(h) = self.html.borrow_mut().take() { if let Err(e) = x.load_html(&h) { eprintln!("pagina: {e}") } }
        if visibile != self.si.get() { let _ = x.set_visible(visibile); self.si.set(visibile); self.colpi.set(COLPI) }
        let c = self.colpi.get();
        if visibile && (c > 0 || dove != self.dove.get()) { sposta(x, dove); self.dove.set(dove); self.colpi.set(c.saturating_sub(1)) }
    }
    pub fn premuta(&self) { if let Some(v) = self.vista.borrow().as_ref() { let _ = v.focus_parent(); } }
    pub fn stampa(&self) { if let Some(v) = self.vista.borrow().as_ref() { let _ = v.print(); } }
}
