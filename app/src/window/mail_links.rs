//! The addresses touched in other programs ("mailto:…"): Posta can be the program the computer opens them with.
use crate::{
    app::{App, then},
    sheet::{self, Card},
};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
};

/// No real link is this long: anything more is not read.
pub const LONGEST: usize = 64 * 1024;
const PAGE: &str = "impostazioni/computer";

thread_local! {
    /// Waits for the mail to be on the screen: Posta may be starting, locked or signed out.
    static WAITING: RefCell<Option<String>> = const { RefCell::new(None) };
    /// As far as one knows: the system is asked away from the window, because on Linux it takes its time.
    static IS_DEFAULT: Cell<bool> = const { Cell::new(false) };
}

/// The link among the words the program was started with.
pub fn given(words: &[String]) -> Option<String> {
    let is_link = |w: &str| w.get(..7).is_some_and(|x| x.eq_ignore_ascii_case("mailto:"));
    words.iter().find(|w| w.len() <= LONGEST && is_link(w)).cloned()
}
pub fn open_when_ready(link: String) {
    WAITING.set(Some(link))
}
/// At every turn of the window: a link that was waiting becomes a new message as soon as there is a mailbox to write from.
pub fn follow(a: &Rc<App>) {
    if WAITING.with_borrow(Option::is_none) || a.f.get_screen() != "posta" || a.p.borrow().mailboxes.is_empty() {
        return;
    }
    if let Some(link) = WAITING.take() {
        // A page left open would stay above what one writes.
        crate::more::close(a);
        crate::composer::to_whom(a, &link)
    }
}

// ---- the choice in the settings ----

/// Asks the system again, and draws the page again if the answer changed: one comes back from the settings of Windows.
pub fn ask(a: &Rc<App>) {
    if sheet::label(a) != PAGE {
        return;
    }
    a.rt.spawn_blocking(|| {
        let now = is_default();
        then(move |a| {
            if IS_DEFAULT.replace(now) != now && sheet::label(a) == PAGE {
                crate::settings::computer(a)
            }
        })
    });
}
pub fn choice(c: &mut Card) {
    let already = IS_DEFAULT.get();
    c.heading(tr!("Link agli indirizzi email"));
    c.caption(if already {
        tr!("Posta è il programma predefinito: un clic su un indirizzo email, in qualsiasi programma, apre un nuovo messaggio qui.")
    } else {
        tr!("Con Posta come programma predefinito, un clic su un indirizzo email in qualsiasi programma apre un nuovo messaggio qui.")
    });
    // Windows lets only the person choose, on a page of its own; elsewhere one touch is enough, and another program is chosen there.
    if cfg!(windows) {
        c.caption(tr!("Si aprono le impostazioni di Windows: lì, accanto a MAILTO, scegli il programma."));
    }
    if already && cfg!(windows) {
        c.icon_button("tasto2", "", tr!("Cambia programma"), make_default);
    } else if !already {
        c.icon_button("tasto2", "", tr!("Usa Posta come predefinito"), make_default);
    }
}
fn make_default(a: &Rc<App>) {
    a.rt.spawn_blocking(|| {
        let outcome = become_default();
        then(move |a| {
            if let Err(e) = outcome {
                a.say(&tr!("Non riesco a cambiare il programma predefinito: {0}", e))
            }
            ask(a)
        })
    });
}

/// The name under which the setup registers Posta for these links: see `packaging/setup.nsi`.
#[cfg(windows)]
const PROGRAM_ID: &str = "Posta.mailto";
#[cfg(windows)]
fn is_default() -> bool {
    use windows::{
        Win32::UI::Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_PROGID, AssocQueryStringW},
        core::{PCWSTR, PWSTR, w},
    };
    let mut b = [0u16; 256];
    let mut n = b.len() as u32;
    let asked = unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_PROGID,
            w!("mailto"),
            PCWSTR::null(),
            Some(PWSTR(b.as_mut_ptr())),
            &mut n,
        )
    };
    asked.is_ok() && b.iter().position(|x| *x == 0).is_some_and(|end| String::from_utf16_lossy(&b[..end]) == PROGRAM_ID)
}
/// The page of Posta among the default apps; before Windows 11 the list of them all.
#[cfg(windows)]
fn become_default() -> Result<(), String> {
    crate::file::open(std::path::Path::new("ms-settings:defaultapps?registeredAppUser=Posta"));
    Ok(())
}

#[cfg(not(windows))]
const KIND: &str = "x-scheme-handler/mailto";
/// The menu entry of the package; an AppImage has none, and writes its own under another name, not to hide that of a package.
#[cfg(not(windows))]
fn entry_name() -> &'static str {
    if crate::update::packaged().is_some() { "posta-app.desktop" } else { "posta-appimage.desktop" }
}
#[cfg(not(windows))]
fn own_entry() -> Option<(std::path::PathBuf, String)> {
    if crate::update::packaged().is_some() {
        return None;
    }
    let program = std::env::var_os("APPIMAGE").map(Into::into).or_else(|| std::env::current_exe().ok())?;
    let icon = dirs::data_local_dir()?.join("it.posta.app/posta.png");
    Some((dirs::data_dir()?.join("applications").join(entry_name()), entry_text(&program, &icon)))
}
#[cfg(not(windows))]
fn entry_text(program: &std::path::Path, icon: &std::path::Path) -> String {
    let path = program.to_string_lossy();
    let mut quoted = String::new();
    for x in path.chars() {
        match x {
            // Once for the quotes, once more for the file: this is how the rules of these entries want it.
            '"' | '`' | '$' => quoted += "\\\\",
            '\\' => quoted += "\\\\\\",
            '%' => quoted.push('%'),
            _ => {}
        }
        quoted.push(x)
    }
    format!(
        "[Desktop Entry]\nType=Application\nName=Posta\nTryExec={}\nExec=\"{quoted}\" %u\nIcon={}\nCategories=Network;Email;\nMimeType={KIND};\n",
        path.replace('\\', "\\\\"),
        icon.display()
    )
}
#[cfg(not(windows))]
fn xdg_mime(words: &[&str]) -> std::io::Result<std::process::Output> {
    crate::file::without_ours(std::process::Command::new("xdg-mime").args(words)).output()
}
#[cfg(not(windows))]
fn is_default() -> bool {
    // An AppImage that was moved is no longer where its entry says: it has to be written again.
    own_entry().is_none_or(|(f, text)| std::fs::read_to_string(f).is_ok_and(|t| t == text))
        && xdg_mime(&["query", "default", KIND])
            .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).trim() == entry_name())
}
#[cfg(not(windows))]
fn become_default() -> Result<(), String> {
    if let Some((f, text)) = own_entry() {
        f.parent().map_or(Ok(()), std::fs::create_dir_all).map_err(|e| e.to_string())?;
        std::fs::write(f, text).map_err(|e| e.to_string())?
    }
    let o = xdg_mime(&["default", entry_name(), KIND]).map_err(|e| format!("xdg-mime: {e}"))?;
    if o.status.success() && is_default() {
        return Ok(());
    }
    Err(format!("xdg-mime: {}", String::from_utf8_lossy(&o.stderr).trim()))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_link_among_the_words() {
        let words = |l: &[&str]| l.iter().map(|x| x.to_string()).collect::<Vec<_>>();
        assert_eq!(
            given(&words(&["Posta", "MailTo:a@example.com?subject=x"])).unwrap(),
            "MailTo:a@example.com?subject=x"
        );
        assert_eq!(given(&words(&["Posta", "--hidden"])), None);
        assert_eq!(given(&words(&["Posta", "https://example.com/?mailto:a@example.com", "è", ""])), None);
        assert_eq!(given(&[format!("mailto:{}", "a".repeat(LONGEST))]), None);
    }
    #[cfg(not(windows))]
    #[test]
    fn the_entry_of_an_appimage() {
        let t = entry_text("/home/a b/100%/$x.AppImage".as_ref(), "/i.png".as_ref());
        assert!(t.contains("\nExec=\"/home/a b/100%%/\\\\$x.AppImage\" %u\n"), "{t}");
        assert!(t.contains("\nTryExec=/home/a b/100%/$x.AppImage\n"), "{t}");
        assert!(t.ends_with("\nMimeType=x-scheme-handler/mailto;\n"), "{t}");
    }
}
