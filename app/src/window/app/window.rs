//! The window itself: in front, hidden, locked, and what is refreshed meanwhile.
use super::*;

pub fn scale_window(w: &slint::Window, k: f32) {
    use slint::platform::WindowEvent;
    if (w.scale_factor() - k).abs() < 0.001 {
        return;
    }
    let size = w.size();
    w.dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: k });
    w.dispatch_event(WindowEvent::Resized { size: size.to_logical(k) });
}

/// Where a window goes so that it stays on its screen; None: it doesn't fit. The bar at the bottom takes some room.
pub(super) fn right_spot(p: (i32, i32), g: (u32, u32), display: (i32, i32), measure: (u32, u32)) -> Option<(i32, i32)> {
    let (l, a) = (measure.0 as i32 - g.0 as i32, measure.1 as i32 - 60 - g.1 as i32);
    (l >= 0 && a >= 0).then(|| (p.0.clamp(display.0, display.0 + l), p.1.clamp(display.1, display.1 + a)))
}

impl App {
    /// The title bar follows the theme too.
    pub(super) fn bar(&self) {
        #[cfg(windows)]
        {
            use windows::Win32::{
                Foundation::HWND,
                Graphics::Dwm::{DWMWA_CAPTION_COLOR, DWMWA_USE_IMMERSIVE_DARK_MODE, DwmSetWindowAttribute},
            };
            let h = crate::lock::window(self);
            if h == 0 {
                return;
            }
            let t = self.theme();
            let (dark, f) = (t.dark as i32, t.tints[0]);
            // Windows wants the colour the other way round; before Windows 11 it ignores it.
            let bgr = (f & 0xff) << 16 | f & 0xff00 | f >> 16;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    HWND(h as *mut _),
                    DWMWA_USE_IMMERSIVE_DARK_MODE,
                    (&raw const dark).cast(),
                    4,
                );
                let _ = DwmSetWindowAttribute(HWND(h as *mut _), DWMWA_CAPTION_COLOR, (&raw const bgr).cast(), 4);
            }
        }
    }
    /// The first time it's shown: all of it on the screen, whole if the screen is small.
    pub(super) fn on_screen_area(&self) {
        use slint::winit_030::{WinitWindowAccessor, winit::dpi::PhysicalPosition};
        self.f.window().with_winit_window(|w| {
            let (Some(m), Ok(p)) = (w.current_monitor(), w.outer_position()) else { return };
            match right_spot((p.x, p.y), w.outer_size().into(), m.position().into(), m.size().into()) {
                None => w.set_maximized(true),
                Some((x, y)) if (x, y) != (p.x, p.y) => w.set_outer_position(PhysicalPosition::new(x, y)),
                _ => {}
            }
        });
    }
    pub fn front(self: &Rc<Self>) {
        self.front_as(self.store.load().open_large)
    }
    /// Large only counts when the window wasn't on the screen: one already open stays as it was left.
    pub fn front_as(self: &Rc<Self>, large: bool) {
        let large = large && !self.f.window().is_visible();
        thread_local!(static VIEW: Cell<bool> = const { Cell::new(false) });
        let before = !VIEW.replace(true);
        let _ = self.f.show();
        if self.missed.get() {
            self.refresh()
        }
        if self.page.gone() {
            self.draw_text()
        }
        // Windows may have changed its colour meanwhile.
        if self.pc_tint.get().is_some_and(|c| themes::pc_accent().is_some_and(|n| n != c)) {
            self.colors()
        } else {
            self.bar()
        }
        if large {
            self.f.window().set_maximized(true)
        }
        // Again a moment later: before the window is really there, not every system listens.
        if before || large {
            slint::Timer::single_shot(Duration::from_millis(60), move || {
                with(|a| {
                    a.bar();
                    if large {
                        use slint::winit_030::WinitWindowAccessor;
                        a.f.window().with_winit_window(|w| w.set_maximized(true));
                    } else {
                        a.on_screen_area()
                    }
                })
            })
        }
        self.f.window().set_minimized(false);
        #[cfg(windows)]
        {
            let h = crate::lock::window(self);
            if h != 0 {
                unsafe {
                    let _ = windows::Win32::UI::WindowsAndMessaging::SetForegroundWindow(
                        windows::Win32::Foundation::HWND(h as *mut _),
                    );
                }
            }
        }
        if crate::lock::closed(self) {
            self.lock_it();
            crate::lock::unlock(self)
        }
    }
    pub fn hide(&self) {
        let w = self.f.window();
        if !w.is_maximized() && !w.is_minimized() {
            let s = w.size().to_logical(w.scale_factor() / self.scale.get());
            self.store.change(|i| i.window = (s.width as u32, s.height as u32))
        }
        let _ = self.f.hide();
    }
    /// The mail goes off the screen, and out of the web view too.
    pub fn lock_it(&self) {
        self.f.set_error("".into());
        self.f.set_screen("blocco".into())
    }
    pub fn writes(&self) -> bool {
        crate::composer::is_open()
    }
    pub fn busy(&self) -> bool {
        self.writes() || self.f.window().is_visible() && !self.f.window().is_minimized()
    }
    /// Something may have changed on the server.
    pub fn refresh(self: &Rc<Self>) {
        if self.f.get_screen() == "posta" && self.store.sign_in().is_some() {
            self.missed.set(false);
            self.load(false, false);
            self.folders()
        }
    }
    /// From the server's line and from the check every two minutes. With the window away only the numbers of the folders are
    /// asked for, for the one next to the clock, and the rest when it comes back; a burst of news makes one refresh a second.
    pub fn refresh_later(self: &Rc<Self>) {
        if self.f.get_screen() != "posta" || self.store.sign_in().is_none() {
            return;
        }
        if !self.busy() {
            self.missed.set(true);
            return self.folder_numbers();
        }
        if self.refresh_timer.running() {
            return;
        }
        self.refresh_timer.start(TimerMode::SingleShot, Duration::from_secs(1), || {
            with(|a| if a.busy() { a.refresh() } else { a.refresh_later() })
        });
    }
    pub(super) fn folder_numbers(self: &Rc<Self>) {
        let (api, s) = (self.api.clone(), self.stash.clone());
        self.run(
            async move {
                let g = s.round();
                let f = api.load("api/folders").await?;
                s.write_down("cartelle", f.to_string().as_bytes(), g);
                Ok(f)
            },
            |a, r| {
                if let Ok(f) = r {
                    a.put_folders(&f)
                }
            },
        );
    }
    /// Every few seconds. Back on the screen: what was missed. The message out of sight, because the window is away or because one is
    /// writing or in the settings: its web view first keeps less in memory, then goes, and with it its processes; it's made again
    /// with the next look.
    pub fn watch_away(self: &Rc<Self>) {
        let here = self.busy();
        if here && self.missed.get() {
            self.refresh()
        }
        let seen = here && self.f.get_mail_visible();
        self.page.rest(!seen);
        if seen {
            self.away_since.set(None);
            if self.page.gone() {
                self.draw_text()
            }
            return;
        }
        let since = self.away_since.get().unwrap_or_else(Instant::now);
        self.away_since.set(Some(since));
        if since.elapsed() >= AWAY {
            self.page.let_go()
        }
    }
    /// A notification was touched: "/?open=account.validity.uid", in some folder.
    pub fn open_notice(self: &Rc<Self>, u: &str) {
        self.front();
        if self.f.get_screen() != "posta" {
            return;
        }
        if let Some(day) = u.strip_prefix("/calendar?day=") {
            crate::more::close(self);
            return crate::calendar::open_at(self, day);
        }
        if u == "/?awaited=1" {
            return crate::more::open(self, "attesa");
        }
        let Some(x) = state::from_notification(u) else { return };
        if x.settings {
            return crate::more::open(self, "impostazioni");
        }
        let Some((mailbox, validity, uid)) = x.which else { return };
        // A page left open would stay above the message.
        crate::more::close(self);
        self.go(Where::of(x.choice.then_some(mailbox.as_str()), &x.mail_folder));
        let mail_ref = MailRef { account_id: mailbox, folder: x.mail_folder, uid, uid_validity: validity };
        let api = self.api.clone();
        let r2 = mail_ref.clone();
        self.run(
            async move { api.load(&format!("api/message?{}", state::asked_for(&r2))).await },
            move |a, r| match r {
                Ok(v) => {
                    let m = state::from_read(&mail_ref, &v);
                    let r = Row::alone(m);
                    a.open_row(r, true)
                }
                Err(e) => a.mistake(&e),
            },
        );
    }
    /// Whether the window can go slowly: nobody sees it and nothing on it moves.
    pub fn still(&self) -> bool {
        !self.busy() && crate::popups::is_quiet()
    }
    /// At every turn of the window: the web view follows its place.
    pub fn round(self: &Rc<Self>) {
        self.follow_scale();
        let f = &self.f;
        if self.page.gone() && f.get_mail_visible() && self.read.borrow().is_some() {
            self.draw_text()
        }
        let k = f.window().scale_factor();
        self.page.follow(
            f,
            (f.get_mail_x() * k, f.get_mail_y() * k, f.get_mail_w() * k, f.get_mail_h() * k),
            f.get_mail_visible() && !crate::pdf::is_open(),
            file::outside_page,
        );
        crate::pdf::follow(self);
        crate::composer::follow(self);
        crate::popups::follow(self);
        crate::mail_links::follow(self);
        if crate::page::to_repaint() {
            f.set_repaint(!f.get_repaint())
        }
    }
}
