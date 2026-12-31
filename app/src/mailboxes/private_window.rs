//! The page of somebody's sign-in in a private window of the browser they use: the account doesn't stay signed in there afterwards.
use crate::{app::then, file};
use std::process::Command;

/// How this browser is asked for a private window. `name`: of the program, or of its entry in the menu. None: not one we know.
fn flag(name: &str) -> Option<&'static str> {
    const KNOWN: [(&[&str], &str); 4] = [
        (&["msedge", "microsoft-edge", "microsoft.edge"], "--inprivate"),
        (&["firefox", "librewolf", "waterfox"], "--private-window"),
        (&["opera"], "--private"),
        (&["chrome", "chromium", "brave", "vivaldi"], "--incognito"),
    ];
    let name = name.to_lowercase();
    KNOWN.iter().find(|(l, _)| l.iter().any(|x| name.contains(x))).map(|x| x.1)
}
/// The program of a menu entry and its arguments, without the places where an address would go.
#[cfg(any(test, not(windows)))]
fn command(entry: &str) -> Option<Vec<String>> {
    let line = entry
        .lines()
        .skip_while(|l| l.trim() != "[Desktop Entry]")
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .find_map(|l| l.strip_prefix("Exec="))?;
    let l: Vec<String> = line
        .split_whitespace()
        .map(|x| x.trim_matches('"').to_string())
        .filter(|x| !x.starts_with('%') && !x.starts_with("@@") && !x.is_empty())
        .collect();
    (!l.is_empty()).then_some(l)
}
/// The usual browser, ready to be given an address.
#[cfg(windows)]
fn browser() -> Option<Command> {
    use windows::{
        Win32::UI::Shell::{ASSOCF_IS_PROTOCOL, ASSOCSTR_EXECUTABLE, AssocQueryStringW},
        core::{PWSTR, w},
    };
    let mut b = [0u16; 1024];
    let mut n = b.len() as u32;
    unsafe {
        AssocQueryStringW(
            ASSOCF_IS_PROTOCOL,
            ASSOCSTR_EXECUTABLE,
            w!("https"),
            w!("open"),
            Some(PWSTR(b.as_mut_ptr())),
            &mut n,
        )
    }
    .ok()
    .ok()?;
    let program = std::path::PathBuf::from(String::from_utf16_lossy(&b[..b.iter().position(|x| *x == 0)?]));
    let mut c = Command::new(&program);
    c.arg(flag(program.file_stem()?.to_str()?)?);
    Some(c)
}
#[cfg(not(windows))]
fn browser() -> Option<Command> {
    let said = file::without_ours(Command::new("xdg-settings").args(["get", "default-web-browser"])).output().ok()?;
    let id = String::from_utf8_lossy(&said.stdout).trim().to_string();
    if id.contains('/') {
        return None;
    }
    let flag = flag(&id)?;
    let var = |k: &str, usual: &str| std::env::var(k).ok().filter(|x| !x.is_empty()).unwrap_or_else(|| usual.into());
    let home = var("HOME", "/");
    let places = format!(
        "{}:{}:/usr/local/share:/usr/share:/var/lib/snapd/desktop:/var/lib/flatpak/exports/share:{home}/.local/share/flatpak/exports/share",
        var("XDG_DATA_HOME", &format!("{home}/.local/share")),
        var("XDG_DATA_DIRS", "/usr/share")
    );
    let entry = places
        .split(':')
        .find_map(|d| std::fs::read_to_string(std::path::Path::new(d).join("applications").join(&id)).ok())?;
    let l = command(&entry)?;
    let mut c = Command::new(&l[0]);
    file::without_ours(&mut c).args(&l[1..]).arg(flag);
    Some(c)
}
/// If it can't be done the page opens as usual, and it's said: the account may stay in the browser.
pub fn open(u: &str) {
    let Some(u) = reqwest::Url::parse(u).ok().filter(|u| u.scheme() == "https").map(String::from) else {
        return file::outside(u);
    };
    std::thread::spawn(move || match browser().and_then(|mut c| c.arg(&u).spawn().ok()) {
        Some(mut p) => {
            let _ = p.wait();
        }
        None => then(move |a| {
            file::outside(&u);
            a.say(&tr!("Qui non si può aprire una finestra privata: ho usato il browser normale, e l’account può restare collegato lì."))
        }),
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn how_each_is_asked() {
        for (n, f) in [
            ("msedge", "--inprivate"),
            ("microsoft-edge.desktop", "--inprivate"),
            ("firefox_firefox.desktop", "--private-window"),
            ("org.mozilla.firefox.desktop", "--private-window"),
            ("google-chrome.desktop", "--incognito"),
            ("Brave", "--incognito"),
            ("opera", "--private"),
        ] {
            assert_eq!(flag(n), Some(f), "{n}")
        }
        for n in ["", "org.gnome.Epiphany.desktop", "iexplore"] {
            assert_eq!(flag(n), None, "{n}")
        }
    }
    #[test]
    fn from_the_menu() {
        let chrome = "[Desktop Entry]\nName=Chrome\nExec=/usr/bin/google-chrome-stable %U\n[Desktop Action new-private-window]\nExec=/usr/bin/google-chrome-stable --incognito\n";
        assert_eq!(command(chrome).unwrap(), ["/usr/bin/google-chrome-stable"]);
        assert_eq!(
            command("[Desktop Entry]\nExec=/usr/bin/flatpak run --command=firefox --file-forwarding org.mozilla.firefox @@u %u @@\n").unwrap(),
            ["/usr/bin/flatpak", "run", "--command=firefox", "--file-forwarding", "org.mozilla.firefox"]
        );
        assert!(command("[Desktop Entry]\nName=x\n").is_none() && command("").is_none());
    }
}
