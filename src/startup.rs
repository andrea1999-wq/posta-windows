//! Starting with the computer, and one Posta at a time.
use crate::app::then;
use std::{io::{Read, Write}, net::{Ipv4Addr, TcpListener, TcpStream}, path::Path, time::Duration};

pub const HIDDEN: &str = "--hidden";
/// What versions up to 1.13 left written in the start-up entry.
pub const HIDDEN_OLD: &str = "--nascosta";

#[cfg(windows)]
const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
#[cfg(windows)]
pub fn with_computer() -> bool { windows_registry::CURRENT_USER.open(RUN).and_then(|k| k.get_string("PostaPC")).is_ok() }
#[cfg(windows)]
pub fn change(yes: bool) -> std::io::Result<()> {
    let k = windows_registry::CURRENT_USER.create(RUN).map_err(std::io::Error::other)?;
    if yes { k.set_string("PostaPC", format!("\"{}\" {HIDDEN}", std::env::current_exe()?.display())).map_err(std::io::Error::other) } else { let _ = k.remove_value("PostaPC"); Ok(()) }
}
#[cfg(not(windows))]
fn entry() -> std::path::PathBuf { dirs::config_dir().unwrap_or_default().join("autostart/posta-pc.desktop") }
#[cfg(not(windows))]
pub fn with_computer() -> bool { entry().is_file() }
#[cfg(not(windows))]
pub fn change(yes: bool) -> std::io::Result<()> {
    let f = entry();
    if !yes { return if f.exists() { std::fs::remove_file(f) } else { Ok(()) } }
    // The AppImage itself, not the program unpacked from it for this time only.
    let here = std::env::var_os("APPIMAGE").map(Into::into).map_or_else(std::env::current_exe, Ok)?;
    std::fs::create_dir_all(f.parent().unwrap())?;
    std::fs::write(f, format!("[Desktop Entry]\nType=Application\nName=Posta\nExec=\"{}\" {HIDDEN}\n", here.display()))
}

/// The one already open listens on a door of this computer only; which door and the word to say are in a file only the user
/// can read. True: there was one, and it came to the front.
pub fn already_open(dir: &Path) -> bool {
    let f = dir.join("aperta");
    if let Some((bring, word)) = std::fs::read_to_string(&f).ok().and_then(|s| { let (a, b) = s.split_once(' ')?; Some((a.parse::<u16>().ok()?, b.to_string())) })
        && let Ok(mut c) = TcpStream::connect_timeout(&(Ipv4Addr::LOCALHOST, bring).into(), Duration::from_millis(500)) {
        let _ = c.set_read_timeout(Some(Duration::from_secs(2)));
        let mut r = [0; 2];
        if c.write_all(word.as_bytes()).is_ok() && c.read_exact(&mut r).is_ok() && &r == b"si" { return true }
    }
    let Ok(l) = TcpListener::bind((Ipv4Addr::LOCALHOST, 0)) else { return false };
    let mut k = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k).expect("numeri a caso");
    let word: String = k.iter().map(|b| format!("{b:02x}")).collect();
    if let Ok(a) = l.local_addr() { crate::store::write_down(&f, format!("{} {word}", a.port()).as_bytes()) }
    std::thread::spawn(move || for c in l.incoming().flatten() { if call(c, &word) { then(|a| a.front()) } });
    false
}
fn call(mut c: TcpStream, word: &str) -> bool {
    let _ = c.set_read_timeout(Some(Duration::from_secs(1)));
    let mut b = vec![0; word.len()];
    c.read_exact(&mut b).is_ok() && b.iter().zip(word.as_bytes()).fold(0, |d, (x, y)| d | (x ^ y)) == 0 && c.write_all(b"si").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn one_at_a_time() {
        let d = crate::store::test_folder("avvio"); std::fs::create_dir_all(&d).unwrap();
        // Left there by one that crashed.
        std::fs::write(d.join("aperta"), "1 abc").unwrap();
        assert!(!already_open(&d));
        assert!(already_open(&d));
        let bring: u16 = std::fs::read_to_string(d.join("aperta")).unwrap().split(' ').next().unwrap().parse().unwrap();
        let mut c = TcpStream::connect((Ipv4Addr::LOCALHOST, bring)).unwrap();
        c.write_all(&[b'0'; 32]).unwrap();
        assert!(c.read_exact(&mut [0; 2]).is_err(), "senza la parola giusta non risponde");
        std::fs::remove_dir_all(d).unwrap();
    }
}
