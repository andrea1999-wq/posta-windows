//! The key that locks the sign-in on Linux. It stays in the keyring of the system (GNOME, KDE, KeePassXC: whoever answers as
//! "Secret Service"), which opens with the user's own password.
use std::sync::OnceLock;

static KEY: OnceLock<Option<[u8; 32]>> = OnceLock::new();
/// Whether the answer is already here, and `key` gives it at once.
pub fn asked() -> bool {
    cfg!(test) || KEY.get().is_some()
}
/// None: there is no keyring here, or it was not opened. Asked once: it may ask the user for a password.
/// Nobody waits forever for an answer that doesn't come: after two minutes the program opens without the sign-in.
pub fn key() -> Option<&'static [u8; 32]> {
    KEY.get_or_init(|| {
        let (say, hear) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = say.send(find());
        });
        hear.recv_timeout(std::time::Duration::from_secs(120))
            .unwrap_or_else(|_| Err("nessuna risposta".into()))
            .inspect_err(|e| eprintln!("portachiavi: {e}"))
            .ok()
    })
    .as_ref()
}

#[cfg(test)]
fn find() -> Result<[u8; 32], String> {
    Ok([5; 32])
}
#[cfg(not(test))]
fn find() -> Result<[u8; 32], String> {
    use secret_service::{EncryptionType, blocking::SecretService};
    use std::collections::HashMap;
    let x = |e: secret_service::Error| e.to_string();
    let what = HashMap::from([("application", "it.posta.app"), ("what", "sign-in")]);
    let s = SecretService::connect(EncryptionType::Dh).map_err(x)?;
    let found = s.search_items(what.clone()).map_err(x)?;
    if let Some(i) = found.unlocked.first().or(found.locked.first()) {
        i.ensure_unlocked().or_else(|_| i.unlock()).map_err(x)?;
        if let Ok(k) = i.get_secret().map_err(x)?.try_into() {
            return Ok(k);
        }
    }
    let c = s.get_default_collection().or_else(|_| s.create_collection("Login", "default")).map_err(x)?;
    if c.is_locked().map_err(x)? {
        c.unlock().map_err(x)?
    }
    let mut k = [0u8; 32];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut k)
        .map_err(|_| "numeri a caso".to_string())?;
    c.create_item("Posta", what, &k, true, "application/octet-stream").map_err(x)?;
    Ok(k)
}
