//! Aggiornamenti dalle release di GitHub: se non si raggiunge non succede nulla.
//! Si installa solo ciò che è firmato con la nostra chiave ed è più nuovo, e mai mentre si usa la finestra.
use crate::{Stato, notifiche, rete};
use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::StreamExt;
use ring::signature::{ECDSA_P256_SHA256_ASN1, UnparsedPublicKey};
use sha2::{Digest, Sha256};
use std::{path::{Path, PathBuf}, sync::{Arc, atomic::Ordering}, time::Duration};
use tauri::{AppHandle, Manager};

/// Dove cercare (`https://github.com/…/releases`) e la chiave pubblica: li mette chi compila (scripts/canale.mjs). Senza, l'app non cerca nulla.
struct Canale { base: &'static str, firma: &'static str }
fn canale() -> Option<Canale> { Some(Canale { base: option_env!("POSTA_AGG_BASE")?, firma: option_env!("POSTA_AGG_FIRMA")? }) }

#[derive(serde::Deserialize)]
struct Pacchetto { file: String, sha256: String, misura: u64 }
#[derive(serde::Deserialize)]
struct Avviso { versione: String, windows: Option<Pacchetto>, linux: Option<Pacchetto> }

fn numero(v: &str) -> Option<[u32; 3]> {
    let mut i = v.split('.').map(|x| if x.bytes().all(|b| b.is_ascii_digit()) { x.parse().ok() } else { None });
    let n = [i.next()??, i.next()??, i.next()??];
    i.next().is_none().then_some(n)
}
/// Prima riga: firma. Il resto è l'avviso, che si legge solo se la firma è giusta.
fn verificato<'a>(b: &'a [u8], chiave: &str) -> Option<&'a [u8]> {
    let n = b.iter().position(|c| *c == b'\n')?;
    let (firma, chiave) = (STANDARD.decode(&b[..n]).ok()?, STANDARD.decode(chiave).ok()?);
    let testo = &b[n + 1..];
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_ASN1, chiave).verify(testo, &firma).ok().map(|_| testo)
}
fn nuovo(testo: &[u8], attuale: &str) -> Option<(String, Pacchetto)> {
    let a: Avviso = serde_json::from_slice(testo).ok()?;
    let p = if cfg!(windows) { a.windows } else { a.linux }?;
    let buono = p.file.len() < 100 && p.file.bytes().all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b)) && p.misura < 200 << 20;
    (buono && numero(&a.versione)? > numero(attuale)?).then_some((a.versione, p))
}

enum Trovato { Niente, Pronto(String, PathBuf) }
/// Cerca e scarica. L'errore vuol dire quasi sempre che manca il collegamento.
async fn cerca(c: &Canale, dir: &Path) -> Result<Trovato, String> {
    let http = rete::scarica()?;
    let prendi = |u: String, t: u64| { let r = http.get(format!("{}/{u}", c.base)).timeout(Duration::from_secs(t)); async move { r.send().await.and_then(|r| r.error_for_status()).map_err(|e| e.to_string()) } };
    let mut b = vec![];
    let mut s = prendi("latest/download/ultima.txt".into(), 25).await?.bytes_stream();
    while let Some(p) = s.next().await { b.extend_from_slice(&p.map_err(|e| e.to_string())?); if b.len() > 65536 { return Err("avviso troppo lungo".into()) } }
    let testo = verificato(&b, c.firma).ok_or("la firma dell'aggiornamento non è valida")?;
    let Some((v, p)) = nuovo(testo, env!("CARGO_PKG_VERSION")) else { let _ = std::fs::remove_dir_all(dir); return Ok(Trovato::Niente) };
    let f = dir.join(format!("Posta-{v}{}", if cfg!(windows) { "-installa.exe" } else { ".AppImage" }));
    if !intatto(&f, &p.sha256) {
        let _ = std::fs::remove_dir_all(dir);
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
        let mut b = Vec::with_capacity(p.misura as usize);
        let mut s = prendi(format!("download/v{v}/{}", p.file), 900).await?.bytes_stream();
        while let Some(x) = s.next().await { b.extend_from_slice(&x.map_err(|e| e.to_string())?); if b.len() as u64 > p.misura { return Err("pacchetto troppo grande".into()) } }
        if esa(&b) != p.sha256 { return Err("il pacchetto non corrisponde a quello firmato".into()) }
        std::fs::write(&f, b).map_err(|e| e.to_string())?;
        if !intatto(&f, &p.sha256) { return Err("il pacchetto scritto su disco non è integro".into()) }
    }
    Ok(Trovato::Pronto(v, f))
}
fn esa(b: &[u8]) -> String { Sha256::digest(b).iter().map(|x| format!("{x:02x}")).collect() }
fn tentativi(dir: &Path) -> u32 { std::fs::read_to_string(dir.join("tentativi")).ok().and_then(|t| t.trim().parse().ok()).unwrap_or(0) }
fn intatto(f: &Path, sha: &str) -> bool { std::fs::read(f).is_ok_and(|b| esa(&b) == sha) }

/// Finestra nascosta o ridotta a icona, e nessun messaggio lasciato a metà.
fn libera(h: &AppHandle, s: &Stato) -> bool {
    !s.scrive.load(Ordering::Relaxed) && h.get_webview_window("collega").is_none() && h.get_webview_window("posta").is_none_or(|w| !w.is_visible().unwrap_or(true) || w.is_minimized().unwrap_or(false))
}
/// L'AppImage da cui gira questa copia. Senza (compilata a mano, cartella) non c'è niente da sostituire.
fn appimage() -> Option<PathBuf> { std::env::var_os("APPIMAGE").map(PathBuf::from).filter(|p| p.is_file()) }
/// La nuova prende il posto della vecchia in un colpo solo: un'interruzione non lascia un file a metà.
#[cfg(unix)]
fn sostituisci(nuova: &Path, vecchia: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut n = vecchia.as_os_str().to_owned(); n.push(".nuovo"); let n = PathBuf::from(n);
    let r = std::fs::copy(nuova, &n).and_then(|_| std::fs::set_permissions(&n, std::fs::Permissions::from_mode(0o755))).and_then(|()| std::fs::File::open(&n)?.sync_all()).and_then(|()| std::fs::rename(&n, vecchia));
    if r.is_err() { let _ = std::fs::remove_file(&n); }
    r
}
#[cfg(unix)]
fn installa(h: &AppHandle, f: &Path, mostra: bool) -> std::io::Result<()> {
    let qui = appimage().ok_or(std::io::ErrorKind::NotFound)?;
    sostituisci(f, &qui)?;
    // Si riapre solo dopo che questa copia si è chiusa, altrimenti la nuova vedrebbe Posta già accesa.
    std::process::Command::new("/bin/sh").args(["-c", "n=0; while kill -0 \"$1\" 2>/dev/null && [ $n -lt 150 ]; do sleep 0.1; n=$((n+1)); done; if [ -n \"$2\" ]; then exec \"$0\"; else exec \"$0\" --nascosta; fi"]).arg(&qui).arg(std::process::id().to_string()).arg(if mostra { "si" } else { "" }).spawn()?;
    h.exit(0);
    Ok(())
}
/// L'installazione chiude Posta, la sostituisce e la riapre.
#[cfg(windows)]
fn installa(h: &AppHandle, f: &Path, mostra: bool) -> std::io::Result<()> {
    let mut c = std::process::Command::new(f);
    c.arg("/S");
    if mostra { c.arg("/MOSTRA"); }
    c.spawn()?;
    h.exit(0);
    Ok(())
}

pub async fn gira(h: AppHandle, s: Arc<Stato>, dir: PathBuf) {
    let Some(c) = canale().filter(|_| cfg!(windows) || appimage().is_some()) else { loop { s.cerca.notified().await; dillo(&h, &tr!("Questa versione non si aggiorna da sola")) } };
    let dir = h.path().app_local_data_dir().unwrap_or(dir).join("aggiornamento");
    let (mut attesa, mut detta) = (Duration::from_secs(20), String::new());
    loop {
        let chiesto = tokio::select! { _ = tokio::time::sleep(attesa) => false, _ = s.cerca.notified() => true };
        // Se manca il collegamento si riprova presto, altrimenti ogni tre ore.
        attesa = Duration::from_secs(20 * 60);
        match cerca(&c, &dir).await {
            Err(e) => { eprintln!("aggiornamenti: {e}"); if chiesto { dillo(&h, &tr!("Non riesco a cercare aggiornamenti: controlla il collegamento a Internet")) } }
            Ok(Trovato::Niente) => { attesa = Duration::from_secs(3 * 3600); if chiesto { dillo(&h, &tr!("Hai già la versione più recente")) } }
            Ok(Trovato::Pronto(v, f)) => {
                let scrive = s.scrive.load(Ordering::Relaxed);
                // Se non riesce per tre volte non si insiste: resta il comando nel menu.
                let n = tentativi(&dir);
                if (chiesto && !scrive) || (n < 3 && libera(&h, &s)) {
                    let _ = std::fs::write(dir.join("tentativi"), (n + 1).to_string());
                    if let Err(e) = installa(&h, &f, chiesto) { eprintln!("aggiornamento non avviato: {e}"); if chiesto { dillo(&h, &tr!("Non riesco ad avviare l'aggiornamento")) } } else { return }
                } else {
                    if chiesto || detta != v { dillo(&h, &tr!("La versione {0} è pronta: si installa quando chiudi la finestra", v)); detta = v }
                    attesa = Duration::from_secs(if n < 3 { 60 } else { 3 * 3600 });
                }
            }
        }
    }
}
fn dillo(h: &AppHandle, t: &str) { notifiche::mostra(h, "Posta", t, "aggiornamento", "/") }

#[cfg(test)]
mod prove {
    use super::*;
    use ring::{rand::SystemRandom, signature::{ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair, KeyPair}};
    /// Contro le release vere, con il canale di chi compila: `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn canale_vero() {
        let c = canale().expect("compilato senza canale");
        assert!(matches!(cerca(&c, &std::env::temp_dir().join("posta-canale")).await, Ok(Trovato::Niente)));
        let altra = "BAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA=";
        assert!(cerca(&Canale { firma: altra, ..c }, Path::new("/nessuna")).await.is_err());
    }
    #[cfg(unix)]
    #[test]
    fn appimage_sostituita_intera() {
        use std::os::unix::fs::PermissionsExt;
        let d = std::env::temp_dir().join(format!("posta-appimage-{}", std::process::id())); std::fs::create_dir_all(&d).unwrap();
        let (a, b) = (d.join("Posta.AppImage"), d.join("nuova")); std::fs::write(&a, "vecchia").unwrap(); std::fs::write(&b, "nuova").unwrap();
        sostituisci(&b, &a).unwrap();
        assert_eq!(std::fs::read(&a).unwrap(), b"nuova"); assert_eq!(std::fs::metadata(&a).unwrap().permissions().mode() & 0o777, 0o755);
        assert!(sostituisci(&d.join("manca"), &a).is_err()); assert_eq!(std::fs::read(&a).unwrap(), b"nuova"); assert_eq!(std::fs::read_dir(&d).unwrap().count(), 2);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn solo_firmati_e_piu_nuovi() {
        let r = SystemRandom::new();
        let nuova = || EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_ASN1_SIGNING, &r).unwrap().as_ref(), &r).unwrap();
        let (k, altra) = (nuova(), nuova());
        let t = br#"{"versione":"0.10.0","windows":{"file":"Posta-0.10.0-installa.exe","sha256":"ab","misura":5},"linux":{"file":"Posta-0.10.0-x86_64.AppImage","sha256":"ab","misura":5}}"#;
        let mut b = STANDARD.encode(k.sign(&r, t).unwrap()).into_bytes();
        b.push(b'\n'); b.extend_from_slice(t);
        let p = STANDARD.encode(k.public_key());
        assert_eq!(verificato(&b, &p), Some(&t[..]));
        assert!(verificato(&b, &STANDARD.encode(altra.public_key())).is_none());
        let n = b.len(); b[n - 3] ^= 1;
        assert!(verificato(&b, &p).is_none() && verificato(b"x", &p).is_none());
        assert_eq!(nuovo(t, "0.9.9").unwrap().0, "0.10.0");
        for v in ["0.10.0", "1.0.0"] { assert!(nuovo(t, v).is_none()) }
        assert!(nuovo(br#"{"versione":"9.0.0","windows":{"file":"../x.exe","sha256":"ab","misura":5},"linux":{"file":"../x","sha256":"ab","misura":5}}"#, "0.1.0").is_none());
        for v in ["1.2", "1.2.3.4", "1.-2.3", "1.+2.3", "a.b.c", ""] { assert!(numero(v).is_none(), "{v}") }
    }
}
