//! Colours, theme and size of the interface.
use super::*;

impl App {
    /// For what is drawn inside a page: bottom, caption, muted, border, accent, full, danger, veil.
    pub fn tints(&self) -> [slint::Color; 8] {
        let c = self.f.global::<C>();
        [
            c.get_surface(),
            c.get_caption(),
            c.get_muted(),
            c.get_border(),
            c.get_accent(),
            c.get_full(),
            c.get_danger(),
            c.get_veil(),
        ]
    }
    pub fn theme(&self) -> &'static themes::Theme {
        let s = self.f.get_pc_dark();
        themes::theme(&self.store.load().theme, s)
    }
    /// How the window is laid out: chosen on this computer.
    pub fn arrange(&self) {
        let i = self.store.load();
        self.f.set_preview_lines(i.preview_lines as i32);
        self.f.set_two_chosen(i.two_columns);
        self.f.set_menu_width(i.menu_width);
        self.f.set_list_width(i.list_width);
        self.scale.set(i.interface as f32 / 100.0);
    }
    /// Icons, spaces and texts together: on top of what the screen asks for.
    pub(super) fn follow_scale(&self) {
        use slint::winit_030::WinitWindowAccessor;
        let w = self.f.window();
        if let Some(k) = w.with_winit_window(|w| w.scale_factor() as f32) {
            scale_window(w, k * self.scale.get())
        }
    }
    /// The colour of buttons and links, for this account everywhere: it takes the place of the one of Windows.
    pub fn choose_tint(self: &Rc<Self>, n: usize, then: impl FnOnce(&Rc<App>) + Send + 'static) {
        let Some(t) = themes::TINTS.get(n) else { return };
        self.store.change(|i| i.pc_tint = false);
        self.colors();
        self.set_preference("accent", t.0.into(), then)
    }
    pub(super) fn draw_tints(&self) {
        let i = self.store.load();
        self.f.set_tints(model(themes::TINTS.iter().map(|t| themes::rgb(t.1)).collect::<Vec<Color>>()));
        self.f.set_tint_names(model(
            themes::TINTS.iter().map(|t| themes::tint_label(t.0).into()).collect::<Vec<SharedString>>(),
        ));
        self.f.set_tint(themes::TINTS.iter().position(|t| i.tint == t.0 && !i.pc_tint).map_or(-1, |n| n as i32));
    }
    pub fn colors(&self) {
        self.draw_tints();
        let i = self.store.load();
        self.pc_tint.set(i.pc_tint.then(themes::pc_accent).flatten());
        self.dress(&self.f.global::<C>());
        crate::popups::colors(self);
        self.bar();
        self.draw_folders();
        if self.opened.borrow().is_some() {
            self.draw_text()
        }
    }
    /// Every window has colours of its own: they are all given the same ones.
    pub fn dress(&self, c: &C<'_>) {
        let t = self.theme();
        t.apply(c, self.pc_tint.get().map_or_else(|| t.accent(&self.store.load().tint), |c| t.accent_from(c)))
    }
    /// What the user chose in Posta, on any device, applies here too.
    pub(super) fn follow(self: &Rc<Self>) {
        let (theme, tint, l) = {
            let p = self.p.borrow();
            let s = |k: &str| p.preference(k).as_str().map(String::from);
            (s("theme").unwrap_or("system".into()), s("accent").unwrap_or("blue".into()), s("language"))
        };
        let i = self.store.load();
        if (&i.theme, &i.tint, &i.language) == (&theme, &tint, &l) {
            return;
        }
        self.store.change(|i| {
            i.theme = theme;
            i.tint = tint;
            i.language = l.clone()
        });
        if language::set(l.as_deref()) {
            let t = self.f.global::<T>();
            t.set_language(t.get_language() + 1);
            self.draw();
            crate::more::reload(self)
        }
        self.colors();
    }
}
