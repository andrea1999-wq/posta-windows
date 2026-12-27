//! What the window downloads: where it goes, and what happens next.
//! The page can't call this program, so what it asks for is written in front of the file name: `posta-apri=`, `posta-salva=` and
//! `posta-cartella=` (see web/src/download.ts). The names come from messages: here they are cleaned again, whatever the page did.
use crate::Stato;
use std::{collections::HashMap, io::{self, Read}, path::{Path, PathBuf}, sync::{Arc, Mutex}};
use tauri::{AppHandle, Manager, Url, webview::DownloadEvent};
use tauri_plugin_opener::OpenerExt;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Cosa { /** In the folder; a PDF is opened too. */ Salva, Apri, Chiedi, /** A ZIP to unpack. */ Cartella }
/// Under way, by address: the page gives each its own.
#[derive(Default)]
pub struct InCorso(Mutex<HashMap<String, Vec<(PathBuf, String, Cosa)>>>);

/// Opened by themselves, with the program of the PC: only documents, never what would run.
const APRIBILI: &[&str] = &["pdf", "png", "jpg", "jpeg", "gif", "webp", "bmp", "tif", "tiff", "heic", "txt", "csv", "rtf", "doc", "docx", "xls", "xlsx", "ppt", "pptx", "odt", "ods", "odp", "epub", "zip", "mp3", "m4a", "wav", "ogg", "mp4", "mov", "mkv", "webm", "eml", "ics", "vcf"];
fn estensione(n: &str) -> String { Path::new(n).extension().map(|e| e.to_string_lossy().to_lowercase()).unwrap_or_default() }

/// As `nomeSicuro` in web/src/zip.ts: a name every system accepts, empty if nothing is left of it.
fn sicuro(s: &str, max: usize) -> String {
    let mut o = String::new();
    for c in s.chars() {
        match c {
            '/' | '\\' | '|' | ':' => o.push('-'),
            '<' | '>' | '"' | '?' | '*' | '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}' => {}
            c if c.is_control() || c.is_whitespace() => if !o.ends_with(' ') { o.push(' ') },
            c => o.push(c),
        }
    }
    let o = o.trim_start_matches([' ', '.']);
    let o = o[..o.floor_char_boundary(max)].trim_end_matches([' ', '.']);
    let base = o.split('.').next().unwrap_or("").trim_end().to_uppercase();
    let porta = |p: &str| base.strip_prefix(p).is_some_and(|n| n.chars().count() == 1 && n.chars().all(|c| c.is_ascii_digit() || "¹²³".contains(c)));
    if ["CON", "PRN", "AUX", "NUL"].contains(&base.as_str()) || porta("COM") || porta("LPT") { format!("_{o}") } else { o.into() }
}
/// The extension stays, however long the name: it says what opens the file.
fn nome_file(s: &str) -> String {
    let n = sicuro(s, 4000);
    let n = match n.rfind('.') {
        Some(i) if i > 0 && n.len() - i <= 11 && !n[i..].contains(' ') => format!("{}{}", sicuro(&n[..i], 150), &n[i..]),
        _ => sicuro(&n, 150),
    };
    if n.is_empty() { tr!("allegato") } else { n }
}
/// Nothing is ever overwritten: "a.pdf", "a (2).pdf"…
fn libero(dir: &Path, nome: &str) -> PathBuf {
    let (base, est) = match nome.rfind('.') { Some(i) if i > 0 => nome.split_at(i), _ => (nome, "") };
    (1..).map(|i| dir.join(if i == 1 { nome.to_string() } else { format!("{base} ({i}){est}") })).find(|p| p.symlink_metadata().is_err()).unwrap()
}
fn chiesto(nome: &str) -> (Cosa, &str) {
    [("posta-apri=", Cosa::Apri), ("posta-salva=", Cosa::Chiedi), ("posta-cartella=", Cosa::Cartella)].into_iter().find_map(|(p, c)| nome.strip_prefix(p).map(|n| (c, n))).unwrap_or((Cosa::Salva, nome))
}
/// The folder chosen in the settings. If it is gone (a disk taken away) it's Download again, until it comes back.
fn cartella(h: &AppHandle) -> Option<PathBuf> {
    h.state::<Arc<Stato>>().leggi().cartella.filter(|d| d.is_dir()).or_else(|| h.path().download_dir().ok()).or_else(|| h.path().home_dir().ok())
}
/// Files still to be put in their place: from here they go away at the next start, if something went wrong.
fn attesa(h: &AppHandle) -> Option<PathBuf> { h.path().app_local_data_dir().ok().map(|d| d.join("downloads")) }
pub fn pulisci(h: &AppHandle) { if let Some(d) = attesa(h) { let _ = std::fs::remove_dir_all(d); } }

/// Windows warns about files that come from outside, as it does for a browser's: what we write ourselves needs the mark put on.
#[cfg(windows)]
fn da_fuori(p: &Path) { let mut s = p.as_os_str().to_owned(); s.push(":Zone.Identifier"); let _ = std::fs::write(s, "[ZoneTransfer]\r\nZoneId=3\r\n"); }
#[cfg(not(windows))]
fn da_fuori(_: &Path) {}

/// Between disks a file can't just change place. The mark is lost on the way, so it is put again.
fn sposta(da: &Path, a: &Path) -> io::Result<()> {
    if std::fs::rename(da, a).is_ok() { return Ok(()) }
    std::fs::copy(da, a)?;
    da_fuori(a);
    let _ = std::fs::remove_file(da);
    Ok(())
}
/// The files of a ZIP made by the page, all in one new folder. Halfway through, nothing stays.
fn spacchetta(zip: &Path, dir: &Path, nome: &str) -> io::Result<PathBuf> {
    let mut z = zip::ZipArchive::new(io::BufReader::new(std::fs::File::open(zip)?)).map_err(io::Error::other)?;
    let nome = sicuro(nome, 120);
    let dove = libero(dir, &if nome.is_empty() { tr!("Allegati") } else { nome });
    std::fs::create_dir(&dove)?;
    let r = (0..z.len()).try_for_each(|i| {
        let mut f = z.by_index(i).map_err(io::Error::other)?;
        if f.is_dir() { return Ok(()) }
        // Only the last part of the name counts: nothing can get out of the folder.
        let p = libero(&dove, &nome_file(f.name().map_err(io::Error::other)?.rsplit('/').next().unwrap_or("")));
        let atteso = f.size();
        let scritti = io::copy(&mut (&mut f).take(atteso + 1), &mut std::fs::File::create_new(&p)?)?;
        if scritti != atteso { return Err(io::ErrorKind::InvalidData.into()) }
        da_fuori(&p);
        Ok(())
    });
    if let Err(e) = r { let _ = std::fs::remove_dir_all(&dove); return Err(e) }
    Ok(dove)
}

fn di(h: &AppHandle, p: &Path, ok: bool) {
    let n = |p: Option<&std::ffi::OsStr>| p.map(|x| x.to_string_lossy().into_owned()).unwrap_or_default();
    let d = serde_json::json!({"nome": n(p.file_name()), "dove": n(p.parent().and_then(Path::file_name)), "ok": ok});
    if let Some(w) = h.get_webview_window("posta") { let _ = w.eval(format!("window.dispatchEvent(new CustomEvent('posta-scaricato',{{detail:{d}}}))")); }
}
fn apri(h: &AppHandle, p: &Path) {
    let r = if APRIBILI.contains(&estensione(&p.to_string_lossy()).as_str()) { h.opener().open_path(p.to_string_lossy(), None::<&str>) } else { h.opener().reveal_item_in_dir(p) };
    if let Err(e) = r { eprintln!("apertura: {e}") }
}

/// `false`: the download doesn't start.
pub fn evento(h: &AppHandle, e: DownloadEvent<'_>) -> bool {
    let corso = h.state::<InCorso>();
    match e {
        DownloadEvent::Requested { url, destination } => {
            let intero = destination.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let (cosa, nome) = chiesto(&intero);
            let nome = nome_file(nome);
            let dir = if matches!(cosa, Cosa::Chiedi | Cosa::Cartella) { attesa(h) } else { cartella(h) };
            let Some(dir) = dir.filter(|d| std::fs::create_dir_all(d).is_ok()) else { di(h, Path::new(&nome), false); return false };
            let p = libero(&dir, &nome);
            *destination = p.clone();
            corso.0.lock().unwrap().entry(url.into()).or_default().push((p, nome, cosa));
        }
        DownloadEvent::Finished { url, success, .. } => {
            let Some((p, nome, cosa)) = togli(&corso, &url) else { return true };
            let h = h.clone();
            // Unpacking and opening can take a while: not on the thread of the window.
            tauri::async_runtime::spawn_blocking(move || finito(&h, &p, &nome, cosa, success));
        }
        _ => {}
    }
    true
}
fn togli(c: &InCorso, url: &Url) -> Option<(PathBuf, String, Cosa)> {
    let mut m = c.0.lock().unwrap();
    let l = m.get_mut(url.as_str())?;
    let x = l.pop();
    if l.is_empty() { m.remove(url.as_str()); }
    x
}
fn finito(h: &AppHandle, p: &Path, nome: &str, cosa: Cosa, ok: bool) {
    if !ok { return di(h, Path::new(nome), false) }
    match cosa {
        Cosa::Salva => { di(h, p, true); if estensione(nome) == "pdf" { apri(h, p) } }
        Cosa::Apri => { di(h, p, true); apri(h, p) }
        Cosa::Cartella => {
            let Some(dir) = cartella(h) else { return di(h, Path::new(nome), false) };
            match spacchetta(p, &dir, nome.strip_suffix(".zip").unwrap_or(nome)) {
                Ok(d) => { let _ = std::fs::remove_file(p); di(h, &d, true) }
                // Better the ZIP than nothing.
                Err(e) => { eprintln!("cartella: {e}"); let a = libero(&dir, nome); let r = sposta(p, &a); di(h, &a, r.is_ok()) }
            }
        }
        Cosa::Chiedi => {
            let (h2, p, nome) = (h.clone(), p.to_path_buf(), nome.to_string());
            let mut d = rfd::AsyncFileDialog::new().set_title(tr!("Salva con nome")).set_file_name(&nome);
            if let Some(c) = cartella(h) { d = d.set_directory(c) }
            let e = estensione(&nome);
            if !e.is_empty() { d = d.add_filter(e.to_uppercase(), &[&e]).add_filter(tr!("Tutti i file"), &["*"]) }
            let _ = h.run_on_main_thread(move || {
                if let Some(w) = h2.get_webview_window("posta") { d = d.set_parent(&w) }
                let scelta = d.save_file();
                tauri::async_runtime::spawn(async move {
                    match scelta.await {
                        // Whoever is asked has already said yes to replacing a file.
                        Some(a) => { let a = a.path().to_path_buf(); let r = sposta(&p, &a); if let Err(e) = &r { eprintln!("salva con nome: {e}") } di(&h2, &a, r.is_ok()) }
                        None => { let _ = std::fs::remove_file(&p); }
                    }
                });
            });
        }
    }
}

/// Tells the page which folder is in use: nothing is the ordinary one.
pub fn racconta(h: &AppHandle) {
    let d = h.state::<Arc<Stato>>().leggi().cartella.map(|d| d.to_string_lossy().into_owned()).unwrap_or_default();
    if let Some(w) = h.get_webview_window("posta") { let _ = w.eval(format!("window.postaCartella={};window.dispatchEvent(new Event('posta-cartella'))", serde_json::json!(d))); }
}
pub fn predefinita(h: &AppHandle) { h.state::<Arc<Stato>>().cambia(|i| i.cartella = None); racconta(h) }
/// The page can only ask for this window: which folder, only the user says.
pub fn scegli(h: &AppHandle) {
    static APERTA: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    use std::sync::atomic::Ordering::SeqCst;
    if APERTA.swap(true, SeqCst) { return }
    let h2 = h.clone();
    let r = h.run_on_main_thread(move || {
        let mut d = rfd::AsyncFileDialog::new().set_title(tr!("Dove salvare i file scaricati"));
        if let Some(c) = cartella(&h2) { d = d.set_directory(c) }
        if let Some(w) = h2.get_webview_window("posta") { d = d.set_parent(&w) }
        let scelta = d.pick_folder();
        tauri::async_runtime::spawn(async move {
            let c = scelta.await;
            APERTA.store(false, SeqCst);
            if let Some(c) = c { h2.state::<Arc<Stato>>().cambia(|i| i.cartella = Some(c.path().to_path_buf())); racconta(&h2) }
        });
    });
    if r.is_err() { APERTA.store(false, SeqCst) }
}

#[cfg(test)]
mod prove {
    use super::*;
    use std::io::Write;

    #[test]
    fn nomi_che_ogni_sistema_accetta() {
        for (da, a) in [("Re: a/b", "Re- a-b"), ("  ..x\"?*<>  ", "x"), ("CON", "_CON"), ("nul.txt", "_nul.txt"), ("com1", "_com1"), ("COM¹.x", "_COM¹.x"), ("Contratto", "Contratto"), ("comune", "comune"), ("fine. .", "fine"), ("a\u{202e}fdp.exe", "afdp.exe"), ("a\r\n\tb", "a b"), ("../../etc", "-..-etc"), ("??", "")] { assert_eq!(sicuro(da, 120), a, "{da:?}") }
        assert!(sicuro(&"🎉".repeat(200), 121).len() <= 121);
        assert_eq!(nome_file("a:b.PDF"), "a-b.PDF");
        let n = nome_file(&format!("{}.pdf", "è".repeat(400)));
        assert!(n.ends_with("è.pdf") && n.len() <= 160, "{n}");
        assert_eq!(nome_file("???"), "allegato");
    }
    #[test]
    fn cosa_chiede_la_pagina() {
        assert_eq!(chiesto("posta-salva=a=b.pdf"), (Cosa::Chiedi, "a=b.pdf"));
        assert_eq!(chiesto("posta-cartella=x.zip"), (Cosa::Cartella, "x.zip"));
        assert_eq!(chiesto("posta-apri=x"), (Cosa::Apri, "x"));
        assert_eq!(chiesto("x.pdf"), (Cosa::Salva, "x.pdf"));
        for e in ["exe", "lnk", "js", "docm", "html", "bat", "scr", "msi", "desktop", "sh", "svg"] { assert!(!APRIBILI.contains(&e)) }
    }
    #[test]
    fn la_cartella_non_si_scavalca_e_nulla_si_sovrascrive() {
        let t = std::env::temp_dir().join(format!("posta-prova-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&t);
        std::fs::create_dir_all(&t).unwrap();
        let zip = t.join("a.zip");
        let mut z = zip::ZipWriter::new(std::fs::File::create(&zip).unwrap());
        for (n, d) in [("Offerta/a.txt", "uno"), ("Offerta/A.txt", "due"), ("../../fuori.txt", "tre"), ("x\\..\\y.txt", "quattro"), ("Offerta/a.txt ", "cinque")] {
            z.start_file(n, zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored)).unwrap();
            z.write_all(d.as_bytes()).unwrap();
        }
        z.finish().unwrap();
        let d = spacchetta(&zip, &t, "Offerta: prova.").unwrap();
        assert_eq!(d, t.join("Offerta- prova"));
        let mut l: Vec<String> = std::fs::read_dir(&d).unwrap().map(|x| x.unwrap().file_name().into_string().unwrap()).collect();
        l.sort();
        assert_eq!(l.len(), 5, "{l:?}");
        assert!(l.contains(&"fuori.txt".into()) && l.contains(&"a (2).txt".into()) && l.contains(&"x-..-y.txt".into()), "{l:?}");
        assert_eq!(std::fs::read_dir(&t).unwrap().count(), 2);
        assert_eq!(spacchetta(&zip, &t, "Offerta: prova").unwrap(), t.join("Offerta- prova (2)"));
        std::fs::write(&zip, "rotto").unwrap();
        assert!(spacchetta(&zip, &t, "c").is_err() && !t.join("c").exists());
        std::fs::remove_dir_all(&t).unwrap();
    }
}
