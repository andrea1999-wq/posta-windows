//! The notifications drawn by us, in place of the system's: who is in which card is decided in `Queue`, without windows; below
//! it, the small window that shows them. The cards are drawn by `ui/popup.slint`, also in the preview of the settings.
use crate::{
    C, I, NoticeCard, Notices, T,
    app::{App, model, then},
    conversations::{Message, Row},
    language, lock, notifications,
    popup_queue::{Item, Look, Queue, body_text, boxes, read, samples},
    sounds,
    state::{self},
    themes,
};
use serde_json::{Value, json};
use slint::{ComponentHandle, PhysicalPosition, PhysicalSize};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::{Duration, Instant},
};

pub const SYSTEM: &str = "sistema";
pub const FULL: &str = "completa";
pub const SIMPLE: &str = "semplice";
pub const BY_MAILBOX: &str = "casella";
pub const BY_SENDER: &str = "mittente";
pub const BY_NOTHING: &str = "nessuno";
fn content(a: &App) -> String {
    a.p.borrow().preference("notificationContent").as_str().unwrap_or("preview").into()
}
/// For the settings: one message by itself, then several together with one of them touched.
pub fn preview(a: &App) -> (Vec<NoticeCard>, Vec<NoticeCard>) {
    let (l, look) = (boxes(&a.p.borrow().mailboxes), Look::of(&a.store.load()));
    let mut v = samples(&l, &content(a));
    let mut one = Queue::default();
    one.add(v.remove(0));
    let mut many = Queue::default();
    for i in v {
        many.add(i)
    }
    many.chosen = many.items.first().map(|i| i.tag.clone());
    (one.cards(&look, &l), many.cards(&look, &l))
}
/// Shows the samples for real, the way they were chosen.
pub fn try_out(a: &Rc<App>) {
    let l = boxes(&a.p.borrow().mailboxes);
    let v = samples(&l, &content(a));
    if a.store.load().notice_style == SYSTEM {
        for i in v.iter().rev().take(1) {
            notifications::show(&i.who, &body_text(i), &i.tag, "/", false)
        }
        return;
    }
    S.with_borrow_mut(|s| {
        for i in v {
            s.q.add(i)
        }
        s.at_once = true
    });
    draw(a, true)
}
/// From any thread: what the server sent.
pub fn arrive(d: Value) {
    then(move |a| {
        let sound = d["sound"].as_str().filter(|s| sounds::known(s)).map(String::from);
        if a.store.load().notice_style == SYSTEM {
            for i in read(&d) {
                notifications::show(&i.who, &body_text(&i), &i.tag, &i.url, sound.is_some())
            }
            // The system keeps its own quiet over a game or a film: ours does the same.
            if let Some(s) = sound
                && !quiet()
            {
                sounds::play(&s)
            }
            return;
        }
        // Heard when they are seen: they may have to wait for the end of a film.
        S.with_borrow_mut(|s| {
            for i in read(&d) {
                s.q.add(i)
            }
            if sound.is_some() {
                s.sound = sound
            }
        });
        draw(a, true)
    })
}
/// Something of the program itself: an update.
pub fn say(t: &str) {
    arrive(json!({"title": "Posta", "body": t, "tag": "aggiornamento", "url": "/"}))
}
/// Read or removed elsewhere.
pub fn clear(tag: &str) {
    notifications::remove(tag);
    let t = tag.to_string();
    then(move |a| {
        S.with_borrow_mut(|s| s.q.remove(&t));
        draw(a, false)
    })
}
/// Chosen otherwise in the settings: what is on the screen follows. Back to the system's, ours go.
pub fn changed(a: &Rc<App>) {
    if a.store.load().notice_style == SYSTEM {
        S.with_borrow_mut(|s| s.q = Queue::default())
    }
    draw(a, true)
}

// ---- the window ----

#[derive(Default)]
struct State {
    q: Queue,
    look: Option<Look>,
    window: Option<Notices>,
    /** Without looking at whether something is full screen. */
    at_once: bool,
    left: Duration,
    turn: Option<Instant>,
    checked: Option<Instant>,
    spot: Option<(i32, i32, u32, u32)>,
    /** Of the latest arrived, not heard yet. */
    sound: Option<String>,
}
thread_local!(static S: RefCell<State> = Default::default());
thread_local!(static OVER: Cell<bool> = const { Cell::new(false) });
thread_local!(static OPENING: Cell<bool> = const { Cell::new(false) });

/// Before any window: ours, and only ours, is born without taking the keyboard and without a place among the open programs.
pub fn prepare() -> Result<(), slint::PlatformError> {
    slint::BackendSelector::new()
        .with_winit_window_attributes_hook(|w| {
            if !OPENING.get() {
                return w;
            }
            let w = w.with_active(false);
            #[cfg(windows)]
            {
                use slint::winit_030::winit::platform::windows::{CornerPreference, WindowAttributesExtWindows};
                // The corners are those of the cards: the window itself is not to be seen, with its border and its shadow.
                w.with_skip_taskbar(true)
                    .with_transparent(true)
                    .with_undecorated_shadow(false)
                    .with_border_color(None)
                    .with_corner_preference(CornerPreference::DoNotRound)
            }
            // On its own, out of reach of the window manager: it neither moves it nor gives it the keyboard.
            #[cfg(target_os = "linux")]
            {
                use slint::winit_030::winit::platform::x11::{WindowAttributesExtX11, WindowType};
                w.with_transparent(true)
                    .with_override_redirect(true)
                    .with_x11_window_type(vec![WindowType::Notification])
            }
        })
        .select()
}
fn open(a: &Rc<App>) -> Result<Notices, slint::PlatformError> {
    use slint::winit_030::{EventResult, WinitWindowAccessor, winit::event::WindowEvent};
    OPENING.set(true);
    // Whoever asks for the window first makes it be born: here, while the sign is up.
    let w = Notices::new().inspect(|w| {
        w.window();
    });
    OPENING.set(false);
    let w = w?;
    w.set_see_through(mixes_windows());
    w.global::<I>().on_of(|n| themes::glyph(&n));
    w.global::<T>().on_translate(|k, _| language::compose(&k, &[]).into());
    a.dress(&w.global::<C>());
    w.on_tap(|id, what| {
        let (id, what) = (id.to_string(), what.to_string());
        then(move |a| tap(a, &id, &what))
    });
    OVER.set(false);
    w.window().on_winit_window_event(|_, e| {
        match e {
            WindowEvent::CursorEntered { .. } | WindowEvent::CursorMoved { .. } => OVER.set(true),
            WindowEvent::CursorLeft { .. } => OVER.set(false),
            _ => {}
        }
        EventResult::Propagate
    });
    Ok(w)
}
/// Whether what is behind a transparent window can be seen: always on Windows, on Linux only with a compositor.
#[cfg(windows)]
fn mixes_windows() -> bool {
    true
}
#[cfg(target_os = "linux")]
fn mixes_windows() -> bool {
    gtk::gdk::Screen::default().is_some_and(|s| s.is_composited())
}
/// `again`: the time they stay starts over.
fn draw(a: &Rc<App>, again: bool) {
    let look = Look::of(&a.store.load());
    let cards = S.with_borrow(|s| s.q.cards(&look, &boxes(&a.p.borrow().mailboxes)));
    let w = S.with_borrow_mut(|s| {
        if again {
            s.left = look.lasts.unwrap_or_default()
        }
        s.look = Some(look);
        s.window.as_ref().map(|w| w.clone_strong())
    });
    if let Some(w) = w {
        w.set_cards(model(cards))
    }
}
pub fn colors(a: &App) {
    if let Some(w) = S.with_borrow(|s| s.window.as_ref().map(|w| w.clone_strong())) {
        a.dress(&w.global::<C>())
    }
}
fn hide() {
    let w = S.with_borrow_mut(|s| {
        s.spot = None;
        s.at_once = false;
        s.window.take()
    });
    if let Some(w) = w {
        let _ = w.hide();
    }
    OVER.set(false)
}

/// At every turn of the window: opens it, keeps it in its corner, and closes it in time.
/// No notification waiting or on the screen.
pub fn is_quiet() -> bool {
    S.with_borrow(|s| s.q.items.is_empty() && s.window.is_none())
}
pub fn follow(a: &Rc<App>) {
    let now = Instant::now();
    let (empty, shown) = S.with_borrow(|s| (s.q.items.is_empty(), s.window.is_some()));
    if empty {
        if shown {
            hide()
        }
        return S.with_borrow_mut(|s| s.sound = None);
    }
    if !shown {
        // Something is full screen: they wait, all of them, and it's looked at again in a second.
        let wait = S.with_borrow_mut(|s| {
            if s.checked.is_some_and(|t| now - t < Duration::from_secs(1)) && !s.at_once {
                return true;
            }
            s.checked = Some(now);
            !s.at_once && s.look.as_ref().is_some_and(|l| l.wait) && quiet()
        });
        if wait {
            return;
        }
        match open(a) {
            Ok(w) => {
                S.with_borrow_mut(|s| {
                    s.window = Some(w.clone_strong());
                    s.turn = None
                });
                draw(a, true);
                settle(a, &w);
                if let Err(e) = w.show() {
                    eprintln!("avviso non mostrato: {e}")
                }
            }
            Err(e) => {
                eprintln!("avviso non mostrato: {e}");
                S.with_borrow_mut(|s| s.q = Queue::default())
            }
        }
        return;
    }
    if let Some(s) = S.with_borrow_mut(|s| s.sound.take()) {
        sounds::play(&s)
    }
    let (over, w) = S.with_borrow_mut(|s| {
        let passed = s.turn.replace(now).map_or(Duration::ZERO, |t| now - t);
        let stays = s.look.as_ref().is_none_or(|l| l.lasts.is_none());
        // With the mouse on them, or while something is being done, the time stands still.
        if !stays && !OVER.get() && s.q.waiting.is_empty() {
            s.left = s.left.saturating_sub(passed)
        }
        (!stays && s.left.is_zero(), s.window.as_ref().map(|w| w.clone_strong()))
    });
    if over {
        S.with_borrow_mut(|s| s.q = Queue::default());
        return hide();
    }
    if let Some(w) = w {
        settle(a, &w)
    }
}
/// Its size and its place, in the corner chosen; both change with what it shows.
fn settle(a: &Rc<App>, w: &Notices) {
    use slint::winit_030::WinitWindowAccessor;
    // Before it exists, the scale is that of the main window.
    let base = w
        .window()
        .with_winit_window(|x| x.scale_factor() as f32)
        .or_else(|| a.f.window().with_winit_window(|x| x.scale_factor() as f32))
        .unwrap_or(1.0);
    crate::app::scale_window(w.window(), base * a.scale.get());
    let k = base * a.scale.get();
    let Some(area) = area() else { return };
    let margin = (12.0 * base) as i32;
    let size = ((420.0 * k) as i32, (w.get_tall() * k).ceil() as i32);
    let place = S.with_borrow(|s| s.look.as_ref().map_or(5, |l| l.place));
    let to = spot(place, area, size, margin);
    if S.with_borrow_mut(|s| s.spot.replace(to) != Some(to)) {
        w.window().set_size(PhysicalSize::new(to.2, to.3));
        w.window().set_position(PhysicalPosition::new(to.0, to.1))
    }
    #[cfg(windows)]
    never_in_front(lock::handle(w.window()));
}
/// Where it goes, and how big it can be. `place` from the top left, in rows of three.
fn spot(place: u32, (x, y, w, h): (i32, i32, i32, i32), (wide, tall): (i32, i32), margin: i32) -> (i32, i32, u32, u32) {
    let (wide, tall) = (wide.clamp(1, (w - 2 * margin).max(1)), tall.clamp(1, (h - 2 * margin).max(1)));
    let left = match place % 3 {
        0 => x + margin,
        1 => x + (w - wide) / 2,
        _ => x + w - wide - margin,
    };
    let top = if place < 3 { y + margin } else { y + h - tall - margin };
    (left, top, wide as u32, tall as u32)
}
/// The part of the main screen the bar leaves free.
#[cfg(windows)]
fn area() -> Option<(i32, i32, i32, i32)> {
    use windows::Win32::{
        Foundation::RECT,
        UI::WindowsAndMessaging::{SPI_GETWORKAREA, SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SystemParametersInfoW},
    };
    let mut r = RECT::default();
    unsafe {
        SystemParametersInfoW(SPI_GETWORKAREA, 0, Some((&raw mut r).cast()), SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0))
    }
    .ok()?;
    Some((r.left, r.top, r.right - r.left, r.bottom - r.top))
}
#[cfg(target_os = "linux")]
fn area() -> Option<(i32, i32, i32, i32)> {
    use gtk::gdk::{self, prelude::*};
    let d = gdk::Display::default()?;
    let m = d.primary_monitor().or_else(|| d.monitor(0))?;
    let (r, k) = (m.workarea(), m.scale_factor());
    Some((r.x() * k, r.y() * k, r.width() * k, r.height() * k))
}
/// A click on it must not take the keyboard from whoever is typing elsewhere. The library writes these again now and then.
#[cfg(windows)]
fn never_in_front(h: isize) {
    use windows::Win32::{
        Foundation::HWND,
        UI::WindowsAndMessaging::{
            GWL_EXSTYLE, GetWindowLongPtrW, SetWindowLongPtrW, WS_EX_APPWINDOW, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW,
        },
    };
    if h == 0 {
        return;
    }
    let h = HWND(h as *mut _);
    unsafe {
        let x = GetWindowLongPtrW(h, GWL_EXSTYLE);
        let y = (x | (WS_EX_NOACTIVATE.0 | WS_EX_TOOLWINDOW.0) as isize) & !(WS_EX_APPWINDOW.0 as isize);
        if x != y {
            SetWindowLongPtrW(h, GWL_EXSTYLE, y);
        }
    }
}
/// A game, a film or a presentation has the whole screen, or the screen is locked.
#[cfg(windows)]
fn quiet() -> bool {
    use windows::Win32::UI::Shell::{
        QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN, SHQueryUserNotificationState,
    };
    unsafe { SHQueryUserNotificationState() }
        .is_ok_and(|s| [QUNS_BUSY, QUNS_NOT_PRESENT, QUNS_PRESENTATION_MODE, QUNS_RUNNING_D3D_FULL_SCREEN].contains(&s))
}
#[cfg(not(windows))]
fn quiet() -> bool {
    false
}

// ---- what is touched ----

pub fn tap(a: &Rc<App>, id: &str, what: &str) {
    let item = S.with_borrow(|s| s.q.find(id).cloned());
    match (what, item) {
        ("chiudi", _) => {
            let (by, l) = (a.store.load().notice_groups, boxes(&a.p.borrow().mailboxes));
            S.with_borrow_mut(|s| s.q.close(id, &by, &l))
        }
        ("altre", _) => S.with_borrow_mut(|s| {
            s.q.spread.insert(id.into());
        }),
        ("riga", Some(_)) => S.with_borrow_mut(|s| {
            let q = &mut s.q;
            q.asks = None;
            q.chosen = if q.chosen.as_deref() == Some(id) { None } else { Some(id.into()) }
        }),
        ("elimina", Some(_)) => S.with_borrow_mut(|s| {
            s.q.errors.remove(id);
            s.q.asks = Some(id.into())
        }),
        ("no", Some(_)) => S.with_borrow_mut(|s| s.q.asks = None),
        (_, Some(i)) if i.sample => S.with_borrow_mut(|s| s.q.remove(id)),
        // Locked: first the window, that asks for the check.
        ("letto" | "sì" | "rispondi", Some(_)) if lock::closed(a) => a.front(),
        ("letto", Some(i)) => send(a, i, json!({"type": "seen", "value": true})),
        ("sì", Some(i)) => send(a, i, json!({"type": "delete"})),
        ("rispondi", Some(Item { mail: Some(m), .. })) => {
            S.with_borrow_mut(|s| s.q.remove(id));
            a.front();
            // A page left open would stay above what one writes.
            if a.f.get_screen() == "posta" {
                crate::more::close(a)
            }
            crate::composer::reply(a, "rispondi", &Row::alone(Message { mail_ref: m, ..Default::default() }))
        }
        ("partecipa", Some(i)) => {
            S.with_borrow_mut(|s| s.q.remove(id));
            crate::file::outside(&i.join)
        }
        ("apri", Some(i)) => {
            S.with_borrow_mut(|s| s.q.remove(id));
            a.open_notice(&i.url)
        }
        _ => return,
    }
    draw(a, true)
}
/// The line goes away when the server has done it; if it says no, it stays and says why.
fn send(a: &Rc<App>, i: Item, action: Value) {
    let Some(m) = i.mail else { return };
    let tag = i.tag;
    if !S.with_borrow_mut(|s| {
        s.q.errors.remove(&tag);
        s.q.waiting.insert(tag.clone())
    }) {
        return;
    }
    let (api, body) = (a.api.clone(), state::action_body(&[m], &action));
    a.run(async move { api.submit("POST", "api/messages/actions", body).await }, move |a, r| {
        S.with_borrow_mut(|s| {
            s.q.waiting.remove(&tag);
            match &r {
                Ok(_) => s.q.remove(&tag),
                Err(e) => {
                    s.q.asks = None;
                    if s.q.find(&tag).is_some() {
                        s.q.errors.insert(tag.clone(), e.explain());
                    }
                }
            }
        });
        if r.is_ok() {
            a.refresh()
        }
        draw(a, true)
    });
}
/// For the walk through the screens: the first message on them, and where the window is.
#[cfg(debug_assertions)]
pub fn first() -> Option<String> {
    S.with_borrow(|s| s.q.items.first().map(|i| i.tag.clone()))
}
#[cfg(debug_assertions)]
pub fn position() -> Option<(i32, i32, u32, u32)> {
    S.with_borrow(|s| s.spot)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn in_every_corner() {
        let area = (0, 0, 1000, 700);
        let at = |p| spot(p, area, (400, 200), 10);
        assert_eq!((at(0), at(1), at(5)), ((10, 10, 400, 200), (300, 10, 400, 200), (590, 490, 400, 200)));
        assert_eq!(spot(3, (100, 50, 300, 300), (400, 900), 10), (110, 60, 280, 280));
    }
}
