//! Attachments on disk, and what opens outside this program.
use crate::app::poi;
use std::{io::Write, path::{Path, PathBuf}};

pub fn peso(n: i64) -> String {
    let virgola = |x: f64| { let s = format!("{x:.1}"); if crate::lingua::adesso() == "en" { s } else { s.replace('.', ",") } };
    match n { ..1024 => format!("{n} B"), ..1_048_576 => format!("{} KB", n / 1024), ..1_073_741_824 => format!("{} MB", virgola(n as f64 / 1_048_576.0)), _ => format!("{} GB", virgola(n as f64 / 1_073_741_824.0)) }
}
pub fn icona(tipo: &str) -> &'static str { if tipo.starts_with("image/") { "i_tavolozza" } else if tipo.starts_with("text/calendar") { "i_calendario" } else if tipo.starts_with("text/") || tipo.contains("pdf") || tipo.contains("word") { "i_testo" } else { "i_allegato" } }
/// From the name: what the server and the others will take it for.
pub fn tipo(nome: &str) -> &'static str {
    match nome.rsplit_once('.').map(|x| x.1.to_lowercase()).as_deref() {
        Some("pdf") => "application/pdf", Some("png") => "image/png", Some("jpg" | "jpeg") => "image/jpeg", Some("gif") => "image/gif", Some("webp") => "image/webp", Some("svg") => "image/svg+xml", Some("heic") => "image/heic", Some("txt" | "log" | "md") => "text/plain", Some("csv") => "text/csv", Some("html" | "htm") => "text/html", Some("ics") => "text/calendar", Some("json") => "application/json",
        Some("zip") => "application/zip", Some("7z") => "application/x-7z-compressed", Some("doc") => "application/msword", Some("docx") => "application/vnd.openxmlformats-officedocument.wordprocessingml.document", Some("xls") => "application/vnd.ms-excel", Some("xlsx") => "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", Some("ppt") => "application/vnd.ms-powerpoint", Some("pptx") => "application/vnd.openxmlformats-officedocument.presentationml.presentation",
        Some("odt") => "application/vnd.oasis.opendocument.text", Some("ods") => "application/vnd.oasis.opendocument.spreadsheet", Some("mp3") => "audio/mpeg", Some("mp4") => "video/mp4", Some("mov") => "video/quicktime", Some("eml") => "message/rfc822", _ => "application/octet-stream",
    }
}
/// A name that is good for a file here too: the sender chose it, and it must not lead elsewhere.
pub fn nome_sicuro(n: &str) -> String {
    let s: String = n.chars().map(|c| if c.is_control() || "/\\:*?\"<>|\u{202a}\u{202b}\u{202c}\u{202d}\u{202e}\u{2066}\u{2067}\u{2068}\u{2069}".contains(c) { '_' } else { c }).collect();
    let s = s.trim().trim_end_matches(['.', ' ']).trim_start_matches('.');
    let base = s.split('.').next().unwrap_or("").trim_end().to_uppercase();
    // Windows keeps these names for devices.
    let riservato = ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || base.len() == 4 && (base.starts_with("COM") || base.starts_with("LPT")) && base.as_bytes()[3].is_ascii_digit();
    let s = if riservato { format!("_{s}") } else { s.to_string() };
    if s.is_empty() { return "allegato".into() }
    if s.chars().count() <= 120 { return s }
    // Too long: the end says what kind of file it is.
    let (testa, coda) = match s.rsplit_once('.') { Some((t, c)) if c.chars().count() <= 10 => (t.to_string(), format!(".{c}")), _ => (s.clone(), String::new()) };
    testa.chars().take(110).collect::<String>() + &coda
}
/// It could run, or make something run, just by being opened.
pub fn eseguibile(n: &str) -> bool {
    const L: &[&str] = &["exe", "msi", "msp", "mst", "msix", "msixbundle", "appx", "appxbundle", "appinstaller", "bat", "cmd", "com", "cpl", "dll", "gadget", "hta", "htm", "html", "xhtml", "svg", "inf", "ins", "iso", "img", "vhd", "vhdx", "jar", "js", "jse", "lnk", "mht", "mhtml", "msc", "pif", "ps1", "ps1xml", "ps2", "psc1", "psd1", "psm1", "reg", "rgs", "scf", "scr", "sct", "settingcontent-ms", "library-ms", "search-ms", "shb", "shs", "url", "vb", "vbe", "vbs", "website", "ws", "wsc", "wsf", "wsh", "xll", "xbap", "application", "one", "chm", "hlp", "desktop", "sh", "run", "appimage", "deb", "rpm", "py", "pyw", "pyz", "rb", "pl"];
    n.rsplit_once('.').is_some_and(|(_, e)| L.contains(&e.trim().to_lowercase().as_str()))
}
/// Next to one with the same name, never over it.
fn libero(dir: &Path, nome: &str) -> std::io::Result<(std::fs::File, PathBuf)> {
    let (testa, coda) = match nome.rsplit_once('.') { Some((t, c)) if !t.is_empty() => (t, format!(".{c}")), _ => (nome, String::new()) };
    for n in 1..1000 {
        let f = dir.join(if n == 1 { nome.to_string() } else { format!("{testa} ({n}){coda}") });
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&f) { Ok(x) => return Ok((x, f)), Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {} Err(e) => return Err(e) }
    }
    Err(std::io::ErrorKind::AlreadyExists.into())
}
fn temporanea() -> PathBuf { std::env::temp_dir().join("posta-pc-allegati") }
/// `temporaneo`: only to look at it; those of the days before go away at the start.
pub fn salva(nome: &str, b: &[u8], temporaneo: bool) -> std::io::Result<PathBuf> {
    let dir = if temporaneo { temporanea() } else { dirs::download_dir().or_else(dirs::home_dir).unwrap_or_else(std::env::temp_dir) };
    if temporaneo { crate::dati::riservata(&dir) } else { std::fs::create_dir_all(&dir)? }
    scrivi_in(&dir, nome, b)
}
fn scrivi_in(dir: &Path, nome: &str, b: &[u8]) -> std::io::Result<PathBuf> {
    let (mut x, f) = libero(dir, nome)?;
    x.write_all(b)?;
    drop(x);
    // Windows then warns before opening it, as with what the browser downloads.
    #[cfg(windows)]
    { let mut z = f.clone().into_os_string(); z.push(":Zone.Identifier"); let _ = std::fs::write(z, "[ZoneTransfer]\r\nZoneId=3\r\n"); }
    Ok(f)
}
pub fn butta_vecchi() {
    for f in std::fs::read_dir(temporanea()).into_iter().flatten().flatten() {
        if f.metadata().and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|x| x.as_secs() > 86400)) { let _ = std::fs::remove_file(f.path()); }
    }
}

#[cfg(windows)]
fn sistema(cosa: &std::ffi::OsStr) {
    use windows::{Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL}, core::{HSTRING, PCWSTR, w}};
    let c = HSTRING::from(cosa);
    unsafe { ShellExecuteW(None, w!("open"), &c, PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL); }
}
#[cfg(not(windows))]
fn sistema(cosa: &std::ffi::OsStr) {
    let c = cosa.to_owned();
    // An AppImage brings its own libraries: the programs of the system must not find them.
    std::thread::spawn(move || { let mut p = std::process::Command::new("xdg-open"); p.arg(c); for v in ["LD_LIBRARY_PATH", "GDK_BACKEND", "GTK_PATH", "GIO_MODULE_DIR"] { p.env_remove(v); } if let Err(e) = p.status() { eprintln!("xdg-open: {e}") } });
}
pub fn apri(f: &Path) { sistema(f.as_os_str()) }
fn da_aprire(u: &str) -> bool { reqwest::Url::parse(u).is_ok_and(|u| matches!(u.scheme(), "http" | "https" | "tel")) }
/// Addresses only: nothing that starts a program.
pub fn fuori(u: &str) { if da_aprire(u) { sistema(reqwest::Url::parse(u).unwrap().as_str().as_ref()) } }
/// A link touched in a message.
pub fn fuori_da_pagina(u: String) { if u.get(..7).is_some_and(|x| x.eq_ignore_ascii_case("mailto:")) { poi(move |a| crate::scrivi::a_chi(a, &u)) } else { fuori(&u) } }

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn dal_nome() { assert_eq!((tipo("a.b.PDF"), tipo("foto.jpeg"), tipo("senza"), tipo("x.exe")), ("application/pdf", "image/jpeg", "application/octet-stream", "application/octet-stream")) }
    #[test]
    fn nomi_innocui() {
        for (a, b) in [("conto.pdf", "conto.pdf"), ("../../etc/passwd", "_.._etc_passwd"), ("a\\b:c.txt", "a_b_c.txt"), ("", "allegato"), ("...", "allegato"), ("CON.txt", "_CON.txt"), ("com1", "_com1"), ("fattura\u{202e}fdp.exe", "fattura_fdp.exe"), ("x.exe. .", "x.exe")] { assert_eq!(nome_sicuro(a), b, "{a}") }
        let l = nome_sicuro(&("è".repeat(300) + ".pdf"));
        assert!(l.ends_with(".pdf") && l.chars().count() == 114);
    }
    #[test]
    fn cosa_non_si_apre() {
        for n in ["a.exe", "a.pdf.JS", "a.lnk", "a.html", "a.sh"] { assert!(eseguibile(n), "{n}") }
        for n in ["a.pdf", "a", "exe", "a.exe.pdf"] { assert!(!eseguibile(n), "{n}") }
        for u in ["file:///etc/passwd", "ms-settings:", "javascript:alert(1)", "\\\\server\\x", "C:\\x.exe"] { assert!(!da_aprire(u), "{u}") }
        assert!(da_aprire("https://example.com/a?b=c"));
    }
    #[test]
    fn mai_sopra_un_altro() {
        let d = crate::dati::cartella_prova("file"); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (scrivi_in(&d, "a.b.txt", b"1").unwrap(), scrivi_in(&d, "a.b.txt", b"2").unwrap());
        assert_eq!((a.file_name().unwrap().to_str(), b.file_name().unwrap().to_str()), (Some("a.b.txt"), Some("a.b (2).txt")));
        assert_eq!((std::fs::read(a).unwrap(), std::fs::read(b).unwrap()), (b"1".to_vec(), b"2".to_vec()));
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn pesi() { assert_eq!((peso(10), peso(2048), peso(1_572_864)), ("10 B".into(), "2 KB".into(), "1,5 MB".into())) }
}
