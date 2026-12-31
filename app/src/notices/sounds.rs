//! The sound of new mail, one for each mailbox. The choice is kept by the server and comes with the notification: here are the sounds,
//! the same files as the site and the Android app (`scripts/sounds.py`), and how they are played.
use crate::{app::App, sheet::Card};
use serde_json::json;
use std::rc::Rc;

pub const NONE: &str = "none";
/// In the order they are offered.
fn names() -> [(&'static str, String); 7] {
    [
        ("bell", tr!("Campanella")),
        ("chime", tr!("Rintocchi")),
        ("drop", tr!("Goccia")),
        ("marimba", tr!("Marimba")),
        ("knock", tr!("Bussata")),
        ("pop", tr!("Bolla")),
        (NONE, tr!("Nessun suono")),
    ]
}
fn file(name: &str) -> Option<&'static [u8]> {
    Some(match name {
        "bell" => include_bytes!("../../sounds/bell.wav"),
        "chime" => include_bytes!("../../sounds/chime.wav"),
        "drop" => include_bytes!("../../sounds/drop.wav"),
        "marimba" => include_bytes!("../../sounds/marimba.wav"),
        "knock" => include_bytes!("../../sounds/knock.wav"),
        "pop" => include_bytes!("../../sounds/pop.wav"),
        _ => return None,
    })
}
/// One Posta knows: a newer server may have others, and then the computer's own is heard.
pub fn known(name: &str) -> bool {
    name == NONE || file(name).is_some()
}

/// It goes on by itself, and a new one takes the place of the one before.
#[cfg(windows)]
pub fn play(name: &str) {
    use windows::{
        Win32::Media::Audio::{PlaySoundW, SND_ASYNC, SND_MEMORY, SND_NODEFAULT},
        core::PCWSTR,
    };
    // With SND_MEMORY it isn't a name but the file itself, which is part of the program and never goes away.
    if let Some(b) = file(name) {
        let _ = unsafe { PlaySoundW(PCWSTR(b.as_ptr().cast()), None, SND_MEMORY | SND_ASYNC | SND_NODEFAULT) };
    }
}
/// With what the system has: PipeWire, PulseAudio or ALSA. They want a file.
#[cfg(target_os = "linux")]
pub fn play(name: &str) {
    let (Some(b), Some(d)) = (file(name), dirs::cache_dir()) else { return };
    let (d, name) = (d.join("posta/sounds"), format!("{name}.wav"));
    std::thread::spawn(move || {
        let to = d.join(name);
        if std::fs::metadata(&to).map_or(0, |m| m.len()) != b.len() as u64
            && std::fs::create_dir_all(&d).and_then(|()| std::fs::write(&to, b)).is_err()
        {
            return;
        }
        for p in ["pw-play", "paplay", "aplay"] {
            if std::process::Command::new(p)
                .arg(&to)
                .stdin(std::process::Stdio::null())
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .status()
                .is_ok_and(|s| s.success())
            {
                return;
            }
        }
    });
}

/// An older server doesn't keep them.
pub fn kept(a: &App) -> bool {
    a.p.borrow().preference("accountSounds").is_object()
}
pub fn of(a: &App, mailbox: &str) -> String {
    a.p.borrow().preference("accountSounds")[mailbox].as_str().unwrap_or("").into()
}
/// Chosen, it's heard at once.
pub fn picker(c: &mut Card, label: String, now: &str, f: impl Fn(&Rc<App>, &str) + 'static) {
    let l = std::iter::once((String::new(), tr!("Quello del dispositivo")))
        .chain(names().map(|(k, t)| (k.to_string(), t)))
        .collect();
    c.chosen(label, l, now, move |a, k| {
        play(k);
        f(a, k)
    });
}
/// Empty: the one of the computer again.
pub fn choose(a: &Rc<App>, mailbox: &str, sound: &str, after: impl FnOnce(&Rc<App>) + Send + 'static) {
    a.submit(
        "PUT",
        format!("api/accounts/{}/sound", crate::api::escape(mailbox)),
        json!({"sound": sound}),
        move |a, r| {
            if r["theme"].is_string() {
                a.p.borrow_mut().io["preferences"] = r
            }
            after(a)
        },
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn each_has_its_file() {
        for (k, _) in names() {
            assert!(
                known(k) && (k == NONE || file(k).is_some_and(|b| b.starts_with(b"RIFF") && b[8..12] == *b"WAVE")),
                "{k}"
            )
        }
        assert!(!known("trumpet") && !known(""));
    }
}
