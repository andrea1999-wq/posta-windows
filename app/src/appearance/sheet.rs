//! A page of cards over the mail: settings, mailboxes, calendar and the rest are described here piece by piece and drawn by
//! `ui/sheet.slint`. What is typed stays here by name, so a page can be drawn again without losing it.
use crate::{
    Action, Meter, NoticeCard, Piece, PopupEntry, SectionTab, TabCard,
    api::Outcome,
    app::{App, entry},
};
use serde_json::Value;
use slint::{Color, ModelRc, VecModel};
use std::{cell::RefCell, collections::HashMap, rc::Rc};

pub type Point = (f32, f32);
pub type Doing = Rc<dyn Fn(&Rc<App>, &str, Point)>;
#[derive(Default)]
struct State {
    label: String,
    run: HashMap<String, Doing>,
    close: Option<Rc<dyn Fn(&Rc<App>)>>,
    written: HashMap<String, String>,
    store: HashMap<String, Value>,
    round: i32,
}
thread_local!(static S: RefCell<State> = RefCell::default());

/// What is typed or chosen on this page.
pub fn typed(k: &str) -> String {
    S.with_borrow(|s| s.written.get(k).cloned().unwrap_or_default())
}
pub fn has(k: &str) -> bool {
    S.with_borrow(|s| s.written.contains_key(k))
}
pub fn set_typed(k: &str, t: impl Into<String>) {
    let t = t.into();
    S.with_borrow_mut(|s| {
        s.written.insert(k.into(), t);
    })
}
pub fn clear(k: &str) {
    S.with_borrow_mut(|s| {
        s.written.remove(k);
        s.store.remove(k);
    })
}
/// What the server said for this page.
pub fn fetched(k: &str) -> Option<Value> {
    S.with_borrow(|s| s.store.get(k).cloned())
}
pub fn put(k: &str, x: Value) {
    S.with_borrow_mut(|s| {
        s.store.insert(k.into(), x);
    })
}
pub fn is_open(label: &str) -> bool {
    S.with_borrow(|s| s.label == label)
}
fn current_page() -> (String, i32) {
    S.with_borrow(|s| (s.label.clone(), s.round))
}
pub fn list(v: &Value) -> Vec<Value> {
    v.as_array().cloned().unwrap_or_default()
}
pub fn text_of<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
pub fn int_of(v: &Value, k: &str) -> i64 {
    v[k].as_i64().unwrap_or(0)
}

/// Asks the server and draws again, if the page is still there. What went wrong stays under "errore <k>".
pub fn ask(a: &Rc<App>, route: &str, k: &'static str, redraw: fn(&Rc<App>)) {
    let (api, route, place) = (a.api.clone(), route.to_string(), current_page());
    a.run(async move { api.load(&route).await }, move |a, r| {
        if current_page() != place {
            return;
        }
        arrived(k, r);
        redraw(a)
    });
}
fn arrived(k: &str, r: Outcome<Value>) {
    match r {
        Ok(v) => {
            clear(&format!("errore {k}"));
            put(k, v)
        }
        Err(e) => set_typed(&format!("errore {k}"), e.explain()),
    }
}
/// Sends something; the answer goes to `after` if the page is still there. Meanwhile nothing else can be sent.
pub fn submit(
    a: &Rc<App>,
    method: &'static str,
    route: String,
    body: Value,
    redraw: fn(&Rc<App>),
    after: impl FnOnce(&Rc<App>, Value) + Send + 'static,
) {
    if busy() {
        return;
    }
    set_typed("occupata", "1");
    clear("errore");
    redraw(a);
    let (api, place) = (a.api.clone(), current_page());
    a.run(async move { api.submit(method, &route, body).await }, move |a, r| {
        if current_page() != place {
            if let Err(e) = r {
                a.mistake(&e)
            }
            return;
        }
        clear("occupata");
        match r {
            Ok(v) => after(a, v),
            Err(e) => {
                set_typed("errore", e.explain());
                a.mistake(&e)
            }
        }
        if current_page() == place {
            redraw(a)
        }
    });
}
pub fn busy() -> bool {
    has("occupata")
}
pub fn close(a: &Rc<App>) {
    S.with_borrow_mut(|s| {
        let round = s.round + 1;
        *s = State { round, ..Default::default() }
    });
    a.f.set_sheet_open(false)
}

/// A row: touched it does `tocco`; at its right, small buttons.
#[derive(Default)]
pub struct Entry {
    pub glyph: &'static str,
    pub tint: Option<Color>,
    pub caption: String,
    pub hint: String,
    pub value: String,
    tap: Option<Doing>,
    actions: Vec<(&'static str, String, Doing)>,
}
impl Entry {
    pub fn of(caption: impl Into<String>) -> Self {
        Entry { caption: caption.into(), ..Default::default() }
    }
    pub fn glyph(mut self, i: &'static str) -> Self {
        self.glyph = i;
        self
    }
    pub fn tint(mut self, c: Color) -> Self {
        self.tint = Some(c);
        self
    }
    pub fn hint(mut self, t: impl Into<String>) -> Self {
        self.hint = t.into();
        self
    }
    pub fn value(mut self, t: impl Into<String>) -> Self {
        self.value = t.into();
        self
    }
    pub fn tap(mut self, f: impl Fn(&Rc<App>) + 'static) -> Self {
        self.tap = Some(Rc::new(move |a, _, _| f(a)));
        self
    }
    /// With an icon, or without it (""): then the name is written on the button.
    pub fn with(self, glyph: &'static str, hint: impl Into<String>, f: impl Fn(&Rc<App>) + 'static) -> Self {
        self.with_menu(glyph, hint, move |a, _| f(a))
    }
    pub fn with_menu(
        mut self,
        glyph: &'static str,
        hint: impl Into<String>,
        f: impl Fn(&Rc<App>, Point) + 'static,
    ) -> Self {
        self.actions.push((glyph, hint.into(), Rc::new(move |a, _, p| f(a, p))));
        self
    }
}

/// `badge`: the icon of the role, "" for none. `fresh`: the first time it's seen, the bars fill.
pub struct Face {
    pub name: String,
    pub you: String,
    pub role: String,
    pub badge: &'static str,
    pub role_tint: Color,
    pub hint: String,
    pub meters: Vec<Meter>,
    pub open: bool,
    pub fresh: bool,
}

fn model<T: Clone + 'static>(l: Vec<T>) -> ModelRc<T> {
    ModelRc::new(VecModel::from(l))
}
#[derive(Default)]
pub struct Card {
    heading: String,
    wide: bool,
    waiting: bool,
    back: Option<Rc<dyn Fn(&Rc<App>)>>,
    cards: Vec<Vec<Piece>>,
    above: Vec<Piece>,
    footer: Vec<Piece>,
    sections: Vec<SectionTab>,
    section: usize,
    run: HashMap<String, Doing>,
    fields: Vec<(String, String)>,
    how_many: usize,
}
impl Card {
    pub fn new(heading: impl Into<String>) -> Self {
        Card { heading: heading.into(), ..Default::default() }
    }
    pub fn wide(mut self) -> Self {
        self.wide = true;
        self
    }
    pub fn waiting(mut self, yes: bool) -> Self {
        self.waiting = yes;
        self
    }
    /// Goes back there instead of closing.
    pub fn back(mut self, f: impl Fn(&Rc<App>) + 'static) -> Self {
        self.back = Some(Rc::new(f));
        self
    }
    fn id(&mut self, f: Doing) -> String {
        self.how_many += 1;
        let id = format!("#{}", self.how_many);
        self.run.insert(id.clone(), f);
        id
    }
    fn put(&mut self, p: Piece) -> &mut Self {
        if self.cards.is_empty() {
            self.cards.push(vec![])
        }
        self.cards.last_mut().unwrap().push(p);
        self
    }
    /// From here on, another card.
    pub fn tab(&mut self) -> &mut Self {
        if self.cards.last().is_none_or(|s| !s.is_empty()) {
            self.cards.push(vec![])
        }
        self
    }
    fn text_piece(&mut self, variant: &str, t: impl Into<String>) -> &mut Self {
        let t: String = t.into();
        if t.is_empty() {
            return self;
        }
        self.put(Piece { variant: variant.into(), caption: t.into(), ..Default::default() })
    }
    pub fn heading(&mut self, t: impl Into<String>) -> &mut Self {
        self.text_piece("titolo", t)
    }
    /// Right after a choice it explains that one, and stays under its name.
    pub fn caption(&mut self, t: impl Into<String>) -> &mut Self {
        let t: String = t.into();
        if let Some(p) = self
            .cards
            .last_mut()
            .and_then(|s| s.last_mut())
            .filter(|p| p.variant == "scelta" && !p.caption.is_empty() && p.hint.is_empty())
        {
            p.hint = t.into();
            return self;
        }
        self.text_piece("testo", t)
    }
    pub fn error(&mut self, t: impl Into<String>) -> &mut Self {
        self.text_piece("errore", t)
    }
    /// Whatever the server refused last on this page.
    pub fn mistakes(&mut self) -> &mut Self {
        let t = typed("errore");
        self.error(t)
    }
    fn field_of(
        &mut self,
        variant: &str,
        k: &str,
        label: String,
        placeholder: String,
        now: &str,
        send_action: Option<Doing>,
    ) -> &mut Self {
        self.fields.push((k.into(), now.into()));
        let value = if has(k) { typed(k) } else { now.to_string() };
        if let Some(f) = send_action {
            self.run.insert(format!("{k}/invio"), f);
        }
        self.put(Piece {
            variant: variant.into(),
            id: k.into(),
            caption: label.into(),
            hint: placeholder.into(),
            value: value.into(),
            ..Default::default()
        })
    }
    /// `now` is what it holds until something is typed; it's read with `v(k)`.
    pub fn field(&mut self, k: &str, label: impl Into<String>, placeholder: impl Into<String>, now: &str) -> &mut Self {
        self.field_of("campo", k, label.into(), placeholder.into(), now, None)
    }
    pub fn field_submit(
        &mut self,
        k: &str,
        label: impl Into<String>,
        placeholder: impl Into<String>,
        now: &str,
        f: impl Fn(&Rc<App>) + 'static,
    ) -> &mut Self {
        self.field_of("campo", k, label.into(), placeholder.into(), now, Some(Rc::new(move |a, _, _| f(a))))
    }
    pub fn secret(&mut self, k: &str, label: impl Into<String>, placeholder: impl Into<String>) -> &mut Self {
        self.field_of("segreto", k, label.into(), placeholder.into(), "", None)
    }
    pub fn area(&mut self, k: &str, label: impl Into<String>, now: &str) -> &mut Self {
        self.field_of("area", k, label.into(), String::new(), now, None)
    }
    pub fn switch(
        &mut self,
        t: impl Into<String>,
        hint: impl Into<String>,
        now: bool,
        f: impl Fn(&Rc<App>, bool) + 'static,
    ) -> &mut Self {
        let id = self.id(Rc::new(move |a, _, _| f(a, !now)));
        self.put(Piece {
            variant: "si".into(),
            id: id.into(),
            caption: t.into().into(),
            hint: hint.into().into(),
            tick: now,
            ..Default::default()
        })
    }
    /// One among a few: key and name.
    pub fn chosen(
        &mut self,
        t: impl Into<String>,
        entries: Vec<(String, String)>,
        now: &str,
        f: impl Fn(&Rc<App>, &str) + 'static,
    ) -> &mut Self {
        let value = entries.iter().find(|x| x.0 == now).map_or_else(|| now.to_string(), |x| x.1.clone());
        let (now, f) = (now.to_string(), Rc::new(f));
        let id = self.id(Rc::new(move |a, _, (x, y)| {
            let f = f.clone();
            a.open_menu(
                x,
                y,
                entries.iter().map(|(k, n)| PopupEntry { tick: *k == now, ..entry(k, "", n.clone()) }).collect(),
                move |a, k| f(a, k),
            )
        }));
        self.put(Piece {
            variant: "scelta".into(),
            id: id.into(),
            caption: t.into().into(),
            value: value.into(),
            ..Default::default()
        })
    }
    /// Somebody who uses the server; touched, `tap`.
    pub fn person(&mut self, f: Face, tap: Option<Doing>) -> &mut Self {
        let touch = tap.is_some();
        let id = self.id(tap.unwrap_or_else(|| Rc::new(|_, _, _| {})));
        self.put(Piece {
            variant: "persona".into(),
            id: id.into(),
            value: crate::themes::initials(&f.name).into(),
            tint: crate::themes::tint_of(&f.name),
            caption: f.name.into(),
            hint: f.hint.into(),
            glyph: f.badge.into(),
            entries: model(vec![f.you.into(), f.role.into()]),
            tints: model(vec![f.role_tint]),
            meters: model(f.meters),
            tick: touch,
            selected: f.open as i32,
            fresh: f.fresh,
            ..Default::default()
        })
    }
    /// The measures alone, with nobody using them.
    pub fn meters(&mut self, l: Vec<Meter>) -> &mut Self {
        self.put(Piece { variant: "misure".into(), meters: model(l), ..Default::default() })
    }
    pub fn entry(&mut self, r: Entry) -> &mut Self {
        let touch = r.tap.is_some();
        let id = self.id(r.tap.unwrap_or_else(|| Rc::new(|_, _, _| {})));
        let actions = r
            .actions
            .into_iter()
            .enumerate()
            .map(|(n, (i, t, f))| {
                let k = n.to_string();
                self.run.insert(format!("{id}/{k}"), f);
                Action { id: k.into(), glyph: i.into(), hint: t.into() }
            })
            .collect();
        self.put(Piece {
            variant: "riga".into(),
            id: id.into(),
            glyph: r.glyph.into(),
            caption: r.caption.into(),
            hint: r.hint.into(),
            value: r.value.into(),
            tick: touch,
            disabled: busy(),
            tint: r.tint.unwrap_or(Color::from_argb_encoded(0)),
            actions: model(actions),
            ..Default::default()
        })
    }
    fn button(
        &mut self,
        variant: &str,
        glyph: &str,
        t: String,
        yes: bool,
        f: impl Fn(&Rc<App>, Point) + 'static,
    ) -> Piece {
        let id = self.id(Rc::new(move |a, _, p| f(a, p)));
        Piece {
            variant: variant.into(),
            id: id.into(),
            glyph: glyph.into(),
            caption: t.into(),
            disabled: !yes,
            ..Default::default()
        }
    }
    /// `variant`: "tasto" the main one, "tasto2", "rosso".
    pub fn icon_button(
        &mut self,
        variant: &str,
        glyph: &str,
        t: impl Into<String>,
        f: impl Fn(&Rc<App>) + 'static,
    ) -> &mut Self {
        let p = self.button(variant, glyph, t.into(), !busy(), move |a, _| f(a));
        self.put(p)
    }
    pub fn footer_button(
        &mut self,
        variant: &str,
        glyph: &str,
        t: impl Into<String>,
        f: impl Fn(&Rc<App>) + 'static,
    ) -> &mut Self {
        let p = self.button(variant, glyph, t.into(), !busy(), move |a, _| f(a));
        self.footer.push(p);
        self
    }
    pub fn footer_menu(
        &mut self,
        variant: &str,
        glyph: &str,
        t: impl Into<String>,
        f: impl Fn(&Rc<App>, Point) + 'static,
    ) -> &mut Self {
        let p = self.button(variant, glyph, t.into(), !busy(), f);
        self.footer.push(p);
        self
    }
    /// At the top right: written, or only the icon with its name.
    pub fn header_button(
        &mut self,
        variant: &str,
        glyph: &str,
        t: impl Into<String>,
        written: bool,
        f: impl Fn(&Rc<App>, Point) + 'static,
    ) -> &mut Self {
        let t: String = t.into();
        let p = self.button(variant, glyph, if written { t.clone() } else { String::new() }, true, f);
        self.above.push(Piece { hint: t.into(), ..p });
        self
    }
    /// Something to copy as it is: a code, an address.
    pub fn copy(&mut self, t: impl Into<String>) -> &mut Self {
        let t: String = t.into();
        let id = {
            let t = t.clone();
            self.id(Rc::new(move |a, _, _| {
                a.f.invoke_copy(t.as_str().into());
                a.say(&tr!("Copiato"))
            }))
        };
        self.put(Piece { variant: "copia".into(), id: id.into(), caption: t.into(), ..Default::default() })
    }
    /// A text to read, select and copy: the notes of an appointment.
    pub fn read_only(&mut self, t: impl Into<String>) -> &mut Self {
        let t: String = t.into();
        let id = {
            let t = t.clone();
            self.id(Rc::new(move |a, _, _| {
                a.f.invoke_copy(t.as_str().into());
                a.say(&tr!("Copiato"))
            }))
        };
        self.put(Piece { variant: "leggi".into(), id: id.into(), caption: t.into(), ..Default::default() })
    }
    /// An address as a square code, to be framed with the phone.
    pub fn qr_code(&mut self, t: &str) -> &mut Self {
        let Ok(q) = qrcodegen::QrCode::encode_text(t, qrcodegen::QrCodeEcc::Medium) else { return self };
        let n = q.size();
        let mut b = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(n as u32, n as u32);
        for (i, p) in b.make_mut_slice().iter_mut().enumerate() {
            let c = if q.get_module(i as i32 % n, i as i32 / n) { 0 } else { 255 };
            *p = slint::Rgb8Pixel::new(c, c, c)
        }
        self.put(Piece { variant: "immagine".into(), picture: slint::Image::from_rgb8(b), ..Default::default() })
    }
    pub fn cards(&mut self, entries: Vec<String>, now: usize, f: impl Fn(&Rc<App>, usize) + 'static) -> &mut Self {
        let id = self.id(Rc::new(move |a, k, _| {
            if let Ok(n) = k.parse() {
                f(a, n)
            }
        }));
        self.put(Piece {
            variant: "schede".into(),
            id: id.into(),
            selected: now as i32,
            entries: model(entries.into_iter().map(Into::into).collect()),
            ..Default::default()
        })
    }
    /// The menu of the settings: the sections, and the one this page is.
    pub fn sections(&mut self, l: Vec<SectionTab>, now: usize, f: impl Fn(&Rc<App>, usize) + 'static) -> &mut Self {
        self.run.insert(
            "sezione".into(),
            Rc::new(move |a, k, _| {
                if let Ok(n) = k.parse() {
                    f(a, n)
                }
            }),
        );
        self.sections = l;
        self.section = now;
        self
    }
    pub fn tints(&mut self, l: Vec<Color>, now: Option<usize>, f: impl Fn(&Rc<App>, usize) + 'static) -> &mut Self {
        let id = self.id(Rc::new(move |a, k, _| {
            if let Ok(n) = k.parse() {
                f(a, n)
            }
        }));
        self.put(Piece {
            variant: "tinte".into(),
            id: id.into(),
            entries: model(crate::themes::TINTS.iter().map(|t| crate::themes::tint_label(t.0).into()).collect()),
            selected: now.map_or(-1, |n| n as i32),
            tints: model(l),
            ..Default::default()
        })
    }
    /// The notifications as they'd come up on the screen.
    pub fn notices(&mut self, l: Vec<NoticeCard>) -> &mut Self {
        self.put(Piece { variant: "avvisi".into(), notices: model(l), ..Default::default() })
    }
    /// Where on the screen: six places, from the top left.
    pub fn place(
        &mut self,
        names: Vec<String>,
        now: usize,
        tint: Color,
        f: impl Fn(&Rc<App>, usize) + 'static,
    ) -> &mut Self {
        let id = self.id(Rc::new(move |a, k, _| {
            if let Ok(n) = k.parse() {
                f(a, n)
            }
        }));
        self.put(Piece {
            variant: "posto".into(),
            id: id.into(),
            selected: now as i32,
            tint,
            entries: model(names.into_iter().map(Into::into).collect()),
            ..Default::default()
        })
    }
    /// The month or the week; what is touched there arrives as "giorno", "evento", "ora", "nuovo" and its value;
    /// "sposta" and "allunga" say the event, by how many days and by how many minutes.
    pub fn grid(&mut self, variant: &str, f: impl Fn(&Rc<App>, &str, &str) + 'static) -> &mut Self {
        let f = Rc::new(f);
        for k in ["giorno", "evento", "ora", "nuovo", "sposta", "allunga"] {
            let f = f.clone();
            self.run.insert(k.into(), Rc::new(move |a, x, _| f(a, k, x)));
        }
        self.put(Piece { variant: variant.into(), ..Default::default() })
    }
    /// `label`: with the same name it's the same page drawn again; with another one, what was typed goes away.
    pub fn show(self, a: &Rc<App>, label: &str) {
        S.with_borrow_mut(|s| {
            if s.label != label {
                a.f.set_sheet_way(0);
                let old = (label.split('/').next() == s.label.split('/').next()).then(|| std::mem::take(&mut s.store));
                *s = State {
                    label: label.into(),
                    round: s.round + 1,
                    store: old.unwrap_or_default(),
                    ..Default::default()
                }
            }
            for (k, now) in self.fields {
                s.written.entry(k).or_insert(now);
            }
            s.run = self.run;
            s.close = self.back.clone();
        });
        let f = &a.f;
        f.set_sheet_title(self.heading.into());
        f.set_sheet_wide(self.wide);
        f.set_sheet_busy(self.waiting || busy());
        f.set_sheet_back(self.back.is_some());
        f.set_sheet_sections(model(self.sections));
        f.set_sheet_section(self.section as i32);
        f.set_sheet_above(model(self.above));
        f.set_sheet_footer(model(self.footer));
        f.set_sheet_cards(model(
            self.cards.into_iter().filter(|s| !s.is_empty()).map(|s| TabCard { pieces: model(s) }).collect(),
        ));
        f.set_sheet_round(current_page().1);
        f.set_sheet_open(true);
    }
}
/// The page on the screen, "" if there is none.
pub fn label(a: &App) -> String {
    if a.f.get_sheet_open() { S.with_borrow(|s| s.label.clone()) } else { String::new() }
}
/// Starts a page: before the first drawing nothing of the one before must be left.
pub fn open(a: &Rc<App>, label: &str) {
    S.with_borrow_mut(|s| {
        let round = s.round + 1;
        *s = State { label: label.into(), round, ..Default::default() }
    });
    a.f.set_menu_is_open(false);
    a.f.set_sheet_way(0)
}
/// As `open`, but what is on the screen slides away while the new page comes in: 1 from the right, -1 from the left.
pub fn slide(a: &Rc<App>, label: &str, way: i32) {
    open(a, label);
    a.f.set_sheet_leaving(a.f.get_sheet_cards());
    a.f.set_sheet_left(a.f.get_sheet_section());
    a.f.set_sheet_way(way)
}

// ---- what the window says ----
/// `id` alone, or "id/azione" when the piece has more than one.
pub fn tap(a: &Rc<App>, id: &str, action: &str, p: Point) {
    let f = S.with_borrow(|s| s.run.get(&format!("{id}/{action}")).or_else(|| s.run.get(id)).cloned());
    if let Some(f) = f {
        f(a, action, p)
    }
}
pub fn back(a: &Rc<App>) {
    let f = S.with_borrow(|s| s.close.clone());
    match f {
        Some(f) => f(a),
        None => close(a),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn what_is_typed() {
        set_typed("nome", "Ada");
        put("lista", serde_json::json!([1, 2]));
        assert!(
            has("nome")
                && typed("nome") == "Ada"
                && typed("altro").is_empty()
                && list(&fetched("lista").unwrap()).len() == 2
        );
        arrived("lista", Err(crate::api::Error::Slow));
        assert!(!typed("errore lista").is_empty());
        arrived("lista", Ok(Value::Null));
        assert!(!has("errore lista") && fetched("lista") == Some(Value::Null));
        clear("nome");
        assert!(!has("nome"));
    }
    #[test]
    fn cards_and_pieces() {
        let mut c = Card::new("Prova");
        c.tab();
        c.heading("Uno").caption("").field("k", "Nome", "", "x");
        c.tab();
        c.tab();
        c.entry(Entry::of("riga").with("i_close", "Togli", |_| {}));
        assert_eq!(c.cards.iter().map(|s| s.len()).collect::<Vec<_>>(), [2, 1]);
        assert_eq!((c.cards[0][1].value.as_str(), c.cards[1][0].id.as_str(), c.cards[1][0].tick), ("x", "#1", false));
        assert!(c.run.contains_key("#1") && c.run.contains_key("#1/0"));
    }
}
