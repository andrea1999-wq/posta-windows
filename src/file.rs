//! Attachments on disk, and what opens outside this program.
use crate::app::then;
use std::{io::Write, path::{Path, PathBuf}};

pub fn weight(n: i64) -> String {
    let comma = |x: f64| { let s = format!("{x:.1}"); if crate::language::right_now() == "en" { s } else { s.replace('.', ",") } };
    match n { ..1024 => format!("{n} B"), ..1_048_576 => format!("{} KB", n / 1024), ..1_073_741_824 => format!("{} MB", comma(n as f64 / 1_048_576.0)), _ => format!("{} GB", comma(n as f64 / 1_073_741_824.0)) }
}
pub fn glyph(variant: &str) -> &'static str { if variant.starts_with("image/") { "i_palette" } else if variant.starts_with("text/calendar") { "i_calendar" } else if variant.starts_with("text/") || variant.contains("pdf") || variant.contains("word") { "i_text" } else { "i_attachment" } }
/// From the name: what the server and the others will take it for.
pub fn variant(label: &str) -> &'static str {
    match label.rsplit_once('.').map(|x| x.1.to_lowercase()).as_deref() {
        Some("pdf") => "application/pdf", Some("png") => "image/png", Some("jpg" | "jpeg") => "image/jpeg", Some("gif") => "image/gif", Some("webp") => "image/webp", Some("svg") => "image/svg+xml", Some("heic") => "image/heic", Some("txt" | "log" | "md") => "text/plain", Some("csv") => "text/csv", Some("html" | "htm") => "text/html", Some("ics") => "text/calendar", Some("json") => "application/json",
        Some("zip") => "application/zip", Some("7z") => "application/x-7z-compressed", Some("doc") => "application/msword", Some("docx") => "application/vnd.openxmlformats-officedocument.wordprocessingml.document", Some("xls") => "application/vnd.ms-excel", Some("xlsx") => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", Some("ppt") => "application/vnd.ms-powerpoint", Some("pptx") => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        Some("odt") => "application/vnd.oasis.opendocument.text", Some("ods") => "application/vnd.oasis.opendocument.spreadsheet", Some("mp3") => "audio/mpeg", Some("mp4") => "video/mp4", Some("mov") => "video/quicktime", Some("eml") => "message/rfc822", _ => "application/octet-stream",
    }
}
/// A name that is good for a file here too: the sender chose it, and it must not lead elsewhere.
pub fn safe_name(n: &str) -> String {
    let s: String = n.chars().map(|c| if c.is_control() || "/\\:*?\"<>|\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}".contains(c) { '_' } else { c }).collect();
    let s = s.trim().trim_end_matches(['.', ' ']).trim_start_matches('.');
    let base = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    // Windows keeps these names for devices.
    let private_one = ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit();
    let s = if private_one { format!("_{s}") } else { s.to_string() };
    if s.is_empty() { return "allegato".into() }
    if s.chars().count() <= 120 { return s }
    // Too long: the end says what kind of file it is.
    let (head, queue) = match s.rsplit_once('.') { Some((t, c)) if c.chars().count() <= 10 => (t.to_string(), format!(".{c}")), _ => (s.clone(), String::new()) };
    head.chars().take(110).collect::<String>() + &queue
}
/// It could run, or make something run, just by being opened.
pub fn executable(n: &str) -> bool {
    const L: &[&str] = &["exe", "msi", "msp", "mst", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "bat", "cmd", "com", "cpl", "dll", "gadget", "hta", "htm", "html", "xhtml", "svg", "inf", "ins", "iso", "img", "vhd", "vhdx", "jar", "js", "jse", "lnk", "mht", "mhtml", "msc", "pif", "ps1", "ps1xml", "ps2", "psc1", "psd1", "psm1", "reg", "rgs", "scf", "scr", "sct", "settingcontent-ms", "library-ms", "search-ms", "shb", "shs", "url", "vb", "vbe", "vbs", "website", "ws", "wsc", "wsf", "wsh", "xll", "xbap", "application", "one", "chm", "hlp", "desktop", "sh", "run", "appimage", "deb", "rpm", "py", "pyw", "pyz", "rb", "pl"];
    n.rsplit_once('.').is_some_and(|(_, e)| L.contains(&e.trim().to_lowercase().as_str()))
}
/// Next to one with the same name, never over it.
fn free(dir: &Path, label: &str) -> std::io::Result<(std::fs::File, PathBuf)> {
    let (head, queue) = match label.rsplit_once('.') { Some((t, c)) if !t.is_empty() => (t, format!(".{c}")), _ => (label, String::new()) };
    for n in 1..1000 {
        let f = dir.join(if n == 1 { label.to_string() } else { format!("{head} ({n}){queue}") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&f) { Ok(x) => return Ok((x, f)), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e) }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}
fn temporary() -> PathBuf { std::env::temp_dir().join("posta-pc-allegati") }
/// `temporaneo`: only to look at it; those of the days before go away at the start.
pub fn save(label: &str, b: &[u8], temp: bool) -> std::io::Result<PathBuf> {
    let dir = if temp { temporary() } else { dirs::download_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir) };
    if temp { crate::store::reserved(&dir) } else { std::fs::create_dir_all(&dir)? }
    write_in(&dir, label, b)
}
fn write_in(dir: &Path, label: &str, b: &[u8]) -> std::io::Result<PathBuf> {
    let (mut x, f) = free(dir, label)?;
    x.write_all(b)?;
    drop(x);
    // Windows then warns before opening it, as with what the browser downloads.
    #[cfg(windows)]
    { let mut z = f.clone().into_os_string(); z.push(":Zone.Identifier"); let _ = std::fs::write(z, "[ZoneTransfer]\r\nZoneId=3\r\n"); }
    Ok(f)
}
pub fn discard_old() {
    for f in std::fs::read_dir(temporary()).into_iter().flatten().flatten() {
        if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|x| x.as_secs() > 86400)) { let _ = std::fs::remove_file(f.path()); }
    }
}

#[cfg(windows)]
fn system(what_is: &std::ffi::OsStr) {
    use windows::{Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}, core::{HSTRING, PCWSTR, w}};
    let c = HSTRING::from(what_is);
    unsafe { ShellExecuteW(None, w!("open"), &c, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
}
#[cfg(not(windows))]
fn system(what_is: &std::ffi::OsStr) {
    let c = what_is.to_owned();
    // An AppImage brings its own libraries: the programs of the system must not find them.
    std::thread::spawn(move || { let mut p = std::process::Command::new("xdg-open"); p.arg(c); for v in ["LD_LIBRARY_PATH", "GDK_BACKEND", "GTK_PATH", "GIO_MODULE_DIR"] { p.env_remove(v); } if let Err(e) = p.status() { eprintln!("xdg-open: {e}") } });
}
pub fn open(f: &Path) { system(f.as_os_str()) }
fn to_open_at(u: &str) -> bool { reqwest::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "tel")) }
/// Addresses only: nothing that starts a program.
pub fn outside(u: &str) { if to_open_at(u) { system(reqwest::Url::parse(u).unwrap().as_str().as_ref()) } }
/// A link touched in a message.
pub fn outside_page(u: String) { if u.starts_with("posta:") { then(move |a| a.header_command(&u)) } else if u.get(..7).is_some_and(|x| x.eq_ignore_ascii_case("mailto:")) { then(move |a| crate::composer::to_whom(a, &u)) } else { outside(&u) } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn from_name() { assert_eq!((variant("a.b.PDF"), variant("foto.jpeg"), variant("senza"), variant("x.exe")), ("application/pdf", "image/jpeg", "application/octet-stream", "application/octet-stream")) }
    #[test]
    fn harmless_names() {
        for (a, b) in [("conto.pdf", "conto.pdf"), ("../../etc/passwd", "_.._etc_passwd"), ("a\\b:c.txt", "a_b_c.txt"), ("", "allegato"), ("...", "allegato"), ("CON.txt", "_CON.txt"), ("com1", "_com1"), ("fattura\u{202e}fdp.exe", "fattura_fdp.exe"), ("x.exe. .", "x.exe")] { assert_eq!(safe_name(a), b, "{a}") }
        let l = safe_name(&("è".repeat(300) + ".pdf"));
        assert!(l.ends_with(".pdf") && l.chars().count() == 114);
    }
    #[test]
    fn what_does_not_open() {
        for n in ["a.exe", "a.pdf.JS", "a.lnk", "a.html", "a.sh"] { assert!(executable(n), "{n}") }
        for n in ["a.pdf", "a", "exe", "a.exe.pdf"] { assert!(!executable(n), "{n}") }
        for u in ["file:///etc/passwd", "ms-settings:", "javascript:alert(1)", "\\\\server\\x", "C:\\x.exe"] { assert!(!to_open_at(u), "{u}") }
        assert!(to_open_at("https://example.com/a?b=c"));
    }
    #[test]
    fn never_over_another() {
        let d = crate::store::test_folder("file"); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (write_in(&d, "a.b.txt", b"1").unwrap(), write_in(&d, "a.b.txt", b"2").unwrap());
        assert_eq!((a.file_name().unwrap().to_str(), b.file_name().unwrap().to_str()), (Some("a.b.txt"), Some("a.b (2).txt")));
        assert_eq!((std::fs::read(a).unwrap(), std::fs::read(b).unwrap()), (b"1".to_vec(), b"2".to_vec()));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn weights() { assert_eq!((weight(10), weight(2048), weight(1_572_864)), ("10 B".into(), "2 KB".into(), "1,5 MB".into())) }
}
