//! Messages already opened, the lists as they were last time and the senders' pictures, kept on the computer: they open at once
//! and without asking the server again. Encrypted (`Dati::chiave_scorta`), within a fixed amount of room; signing out empties it.
use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use ring::{aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey}, hmac, rand::{SecureRandom, SystemRandom}};
use std::{io::{Read, Write}, path::PathBuf, sync::atomic::{AtomicU64, Ordering}, time::{Duration, SystemTime, UNIX_EPOCH}};

pub const GIORNO: u64 = 86_400_000;
const MASSIMO: u64 = 150 << 20;
const UNA: usize = 6 << 20;
/// Between one count of the folder and the next.
const CONTA: u64 = 4 << 20;

pub struct Scorta { dir: PathBuf, chiave: LessSafeKey, nomi: hmac::Key, giro: AtomicU64, scritti: AtomicU64 }
pub fn adesso() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64 }

impl Scorta {
    pub fn nuova(dir: PathBuf, k: [u8; 32]) -> Self {
        crate::dati::riservata(&dir);
        Scorta { dir, chiave: LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &k).expect("32 byte")), nomi: hmac::Key::new(hmac::HMAC_SHA256, &k), giro: AtomicU64::new(0), scritti: AtomicU64::new(CONTA) }
    }
    /// Grows whenever everything is thrown away: what was being read before must not come back.
    pub fn giro(&self) -> u64 { self.giro.load(Ordering::SeqCst) }
    fn file(&self, cosa: &str) -> PathBuf { self.dir.join(hmac::sign(&self.nomi, cosa.as_bytes()).as_ref()[..16].iter().map(|b| format!("{b:02x}")).collect::<String>()) }
    fn chiudi(&self, cosa: &str, chiaro: &[u8], ora: u64) -> Option<Vec<u8>> {
        let mut z = DeflateEncoder::new(ora.to_le_bytes().to_vec(), Compression::fast());
        z.write_all(chiaro).ok()?;
        let mut b = z.finish().ok()?;
        let mut n = [0u8; 12];
        SystemRandom::new().fill(&mut n).ok()?;
        self.chiave.seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::from(cosa.as_bytes()), &mut b).ok()?;
        Some([&n[..], &b[..]].concat())
    }
    fn riapri(&self, cosa: &str, b: &[u8], ora: u64, vale: u64) -> Option<Vec<u8>> {
        let (n, resto) = b.split_at_checked(12)?;
        let mut resto = resto.to_vec();
        let chiaro = self.chiave.open_in_place(Nonce::try_assume_unique_for_key(n).ok()?, Aad::from(cosa.as_bytes()), &mut resto).ok()?;
        let (quando, z) = chiaro.split_at_checked(8)?;
        if ora.checked_sub(u64::from_le_bytes(quando.try_into().ok()?)).is_none_or(|e| e > vale) { return None }
        let mut o = vec![];
        DeflateDecoder::new(z).take(64 << 20).read_to_end(&mut o).ok()?;
        Some(o)
    }
    /// `vale`: how old at most, in milliseconds.
    pub fn leggi(&self, cosa: &str, vale: u64) -> Option<Vec<u8>> {
        let f = self.file(cosa);
        let b = std::fs::read(&f).ok()?;
        let o = self.riapri(cosa, &b, adesso(), vale);
        if o.is_none() { let _ = std::fs::remove_file(&f); }
        // Used now: it's among the last to go. Not at every reading, which must not cost a write.
        else if std::fs::metadata(&f).and_then(|m| m.modified()).is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(3600))) { let _ = std::fs::File::options().append(true).open(&f).and_then(|f| f.set_modified(SystemTime::now())); }
        o
    }
    /// `da`: `giro()` when it was asked for.
    pub fn scrivi(&self, cosa: &str, chiaro: &[u8], da: u64) {
        let Some(b) = self.chiudi(cosa, chiaro, adesso()).filter(|b| b.len() <= UNA) else { return };
        if da != self.giro() { return }
        crate::dati::scrivi(&self.file(cosa), &b);
        // Emptied in the meantime: this one was old.
        if da != self.giro() { let _ = std::fs::remove_file(self.file(cosa)); return }
        if self.scritti.fetch_add(b.len() as u64, Ordering::Relaxed) + b.len() as u64 > CONTA { self.scritti.store(0, Ordering::Relaxed); self.sfoltisci(MASSIMO) }
    }
    fn sfoltisci(&self, massimo: u64) {
        let l = std::fs::read_dir(&self.dir).into_iter().flatten().flatten().filter_map(|f| { let m = f.metadata().ok()?; Some((m.modified().ok()?, m.len(), f.path())) }).collect();
        for f in via(l, massimo) { let _ = std::fs::remove_file(f); }
    }
    pub fn svuota(&self) {
        self.giro.fetch_add(1, Ordering::SeqCst);
        for f in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() { let _ = std::fs::remove_file(f.path()); }
    }
}
/// Used least recently first, until a tenth is free.
fn via(mut l: Vec<(SystemTime, u64, PathBuf)>, massimo: u64) -> Vec<PathBuf> {
    let mut totale: u64 = l.iter().map(|x| x.1).sum();
    if totale <= massimo { return vec![] }
    l.sort();
    l.into_iter().take_while(|x| { let si = totale > massimo / 10 * 9; totale = totale.saturating_sub(x.1); si }).map(|x| x.2).collect()
}

#[cfg(test)]
mod prove {
    use super::*;
    #[test]
    fn andata_e_ritorno() {
        let d = crate::dati::cartella_prova("scorta");
        let s = Scorta::nuova(d.clone(), [7; 32]);
        s.scrivi("m uno", b"perche no", s.giro());
        assert_eq!(s.leggi("m uno", GIORNO).unwrap(), b"perche no");
        assert!(s.leggi("m due", GIORNO).is_none());
        let b = std::fs::read(s.file("m uno")).unwrap();
        assert!(!b.windows(6).any(|w| w == b"perche"));
        // Of something else, too old, from the future or damaged.
        assert!(s.riapri("m due", &b, adesso(), GIORNO).is_none() && s.riapri("m uno", &b, adesso() + 2 * GIORNO, GIORNO).is_none() && s.riapri("m uno", &b, 1, GIORNO).is_none() && s.riapri("m uno", &b[..9], adesso(), GIORNO).is_none());
        let prima = s.giro();
        s.svuota();
        s.scrivi("m uno", b"vecchio", prima);
        assert!(s.leggi("m uno", GIORNO).is_none());
        assert!(Scorta::nuova(d.clone(), [8; 32]).leggi("m uno", GIORNO).is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn escono_le_meno_usate() {
        let t = |n: u64| UNIX_EPOCH + Duration::from_secs(n);
        let l = vec![(t(3), 40, "a".into()), (t(1), 40, "b".into()), (t(2), 40, "c".into())];
        assert_eq!(via(l.clone(), 100), [PathBuf::from("b")]);
        assert!(via(l, 120).is_empty());
    }
}
