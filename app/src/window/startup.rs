//! Starting with the computer, and one Posta at a time.
use crate::app::then;
use std::{
    io::{Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::Path,
    time::Duration,
};

pub const HIDDEN: &str = "--hidden";
/// What versions up to 0.37 left written in the start-up entry.
pub const HIDDEN_OLD: &str = "--nascosta";
pub const LARGE: &str = "--maximized";

/// What Posta does when the computer starts. It's kept in the start-up entry itself, so there is only one place to look at.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Start {
    No,
    Hidden,
    Large,
}
impl Start {
    pub const ALL: [(Start, &str); 3] = [(Start::No, "no"), (Start::Hidden, "nascosta"), (Start::Large, "grande")];
    pub fn key(self) -> &'static str {
        Self::ALL.iter().find(|x| x.0 == self).map_or("no", |x| x.1)
    }
    pub fn from_key(k: &str) -> Start {
        Self::ALL.iter().find(|x| x.1 == k).map_or(Start::No, |x| x.0)
    }
}
/// The command of the entry; None: no entry.
fn command(here: &Path, s: Start) -> Option<String> {
    let how = match s {
        Start::No => return None,
        Start::Hidden => HIDDEN,
        Start::Large => LARGE,
    };
    Some(format!("\"{}\" {how}", here.display()))
}
fn read_back(command: Option<&str>) -> Start {
    match command {
        None => Start::No,
        Some(c) if c.trim_end().ends_with(LARGE) => Start::Large,
        _ => Start::Hidden,
    }
}

#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
pub fn at_start() -> Start {
    read_back(windows_registry::CURRENT_USER.open(RUN).and_then(|k| k.get_string("Posta")).ok().as_deref())
}
#[cfg(windows)]
pub fn change(s: Start) -> std::io::Result<()> {
    let k = windows_registry::CURRENT_USER.create(RUN).map_err(std::io::Error::other)?;
    match command(&std::env::current_exe()?, s) {
        Some(c) => k.set_string("Posta", c).map_err(std::io::Error::other),
        None => {
            let _ = k.remove_value("Posta");
            Ok(())
        }
    }
}
#[cfg(not(windows))]
fn entry() -> std::path::PathBuf {
    dirs::config_dir().unwrap_or_default().join("autostart/Posta.desktop")
}
#[cfg(not(windows))]
fn exec_line(s: &str) -> &str {
    s.lines().find_map(|r| r.strip_prefix("Exec=")).unwrap_or("")
}
#[cfg(not(windows))]
pub fn at_start() -> Start {
    read_back(std::fs::read_to_string(entry()).ok().as_deref().map(exec_line))
}
#[cfg(not(windows))]
pub fn change(s: Start) -> std::io::Result<()> {
    let f = entry();
    // The AppImage itself, not the program unpacked from it for this time only; and a package always puts it in the same place.
    let here = if crate::update::packaged().is_some() {
        crate::update::PROGRAM.into()
    } else {
        std::env::var_os("APPIMAGE").map(Into::into).map_or_else(std::env::current_exe, Ok)?
    };
    let Some(c) = command(&here, s) else { return if f.exists() { std::fs::remove_file(f) } else { Ok(()) } };
    std::fs::create_dir_all(f.parent().unwrap())?;
    // TryExec: once the program is removed, the entry left behind does nothing.
    std::fs::write(f, format!("[Desktop Entry]\nType=Application\nName=Posta\nTryExec={}\nExec={c}\n", here.display()))
}

/// The one already open listens on a door of this computer only; which door and the word to say are in a file only the user
/// can read. True: there was one, and it came to the front.
pub fn already_open(dir: &Path) -> bool {
    let f = dir.join("aperta");
    if let Some((port, word)) = std::fs::read_to_string(&f).ok().and_then(|s| {
        let (a, b) = s.split_once(' ')?;
        Some((a.parse::<u16>().ok()?, b.to_string()))
    }) && let Ok(mut c) = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, port).into(), Duration::from_millis(500))
    {
        let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
        let mut r = [0; 2];
        if c.write_all(word.as_bytes()).is_ok() && c.read_exact(&mut r).is_ok() && &r == b"si" {
            return true;
        }
    }
    let Ok(l) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return false };
    let mut k = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k).expect("numeri a caso");
    let word: String = k.iter().map(|b| format!("{b:02x}")).collect();
    if let Ok(a) = l.local_addr() {
        crate::store::write_down(&f, format!("{} {word}", a.port()).as_bytes())
    }
    std::thread::spawn(move || {
        for c in l.incoming().flatten() {
            if call(c, &word) {
                then(|a| a.front())
            }
        }
    });
    false
}
fn call(mut c: TcpStream, word: &str) -> bool {
    let _ = c.set_read_timeout(Some(Duration::from_secs(1)));
    let mut b = vec![0; word.len()];
    c.read_exact(&mut b).is_ok()
        && b.iter().zip(word.as_bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0
        && c.write_all(b"si").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_entry_says_how() {
        let here = Path::new("/usr/bin/Posta");
        assert_eq!(command(here, Start::No), None);
        assert_eq!(command(here, Start::Large).unwrap(), "\"/usr/bin/Posta\" --maximized");
        for (s, k) in Start::ALL {
            assert_eq!(read_back(command(here, s).as_deref()), s);
            assert_eq!((s.key(), Start::from_key(k)), (k, s))
        }
        // What the versions before this one, and the setup, left written.
        for c in ["\"C:\\x\\Posta.exe\" --hidden", "\"C:\\x\\Posta.exe\" --nascosta"] {
            assert_eq!(read_back(Some(c)), Start::Hidden)
        }
        assert_eq!(Start::from_key("altro"), Start::No);
    }
    #[cfg(not(windows))]
    #[test]
    fn the_line_of_the_entry() {
        assert_eq!(
            read_back(Some(exec_line("[Desktop Entry]\nName=Posta\nTryExec=/a b/P\nExec=\"/a b/P\" --maximized\n"))),
            Start::Large
        );
        assert_eq!(read_back(Some(exec_line("[Desktop Entry]\nExec=\"/a\" --hidden"))), Start::Hidden);
    }
    #[test]
    fn one_at_a_time() {
        let d = crate::store::test_folder("avvio");
        std::fs::create_dir_all(&d).unwrap();
        // Left there by one that crashed.
        std::fs::write(d.join("aperta"), "1 abc").unwrap();
        assert!(!already_open(&d));
        assert!(already_open(&d));
        let port: u16 = std::fs::read_to_string(d.join("aperta")).unwrap().split(' ').next().unwrap().parse().unwrap();
        let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        c.write_all(&[b'0'; 32]).unwrap();
        assert!(c.read_exact(&mut [0; 2]).is_err(), "senza la parola giusta non risponde");
        std::fs::remove_dir_all(d).unwrap();
    }
}
