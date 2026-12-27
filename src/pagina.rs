//! The message itself: a web view placed inside our window, without scripts and without network.
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use wry::{NewWindowResponse, Rect, WebView, WebViewBuilder, dpi::{LogicalPosition, LogicalSize}};

type Posto = (f32, f32, f32, f32);
#[derive(Default)]
pub struct Pagina { vista: RefCell<Option<WebView>>, dove: Cell<Posto>, si: Cell<bool>, html: RefCell<Option<String>> }
fn posto(p: Posto) -> Rect { Rect { position: LogicalPosition::new(p.0, p.1).into(), size: LogicalSize::new(p.2.max(1.0), p.3.max(1.0)).into() } }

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
            match fatta { Ok(x) => { *v = Some(x); self.dove.set(dove); self.si.set(true) } Err(e) => eprintln!("pagina: {e}") }
            return;
        }
        let Some(x) = v.as_ref() else { return };
        if let Some(h) = self.html.borrow_mut().take() { if let Err(e) = x.load_html(&h) { eprintln!("pagina: {e}") } }
        if visibile && dove != self.dove.get() { let _ = x.set_bounds(posto(dove)); self.dove.set(dove) }
        if visibile != self.si.get() { let _ = x.set_visible(visibile); self.si.set(visibile) }
    }
    pub fn premuta(&self) { if let Some(v) = self.vista.borrow().as_ref() { let _ = v.focus_parent(); } }
    pub fn stampa(&self) { if let Some(v) = self.vista.borrow().as_ref() { let _ = v.print(); } }
}
