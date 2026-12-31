//! Messages already opened, the lists as they were last time and the senders' pictures, kept on the computer: they open at once
//! and without asking the server again. Encrypted (`stash_key` in store.rs), within a fixed amount of room; signing out empties it.
use flate2::{Compression, read::DeflateDecoder, write::DeflateEncoder};
use ring::{
    aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey},
    hmac,
    rand::{SecureRandom, SystemRandom},
};
use std::{
    collections::HashMap,
    hash::{DefaultHasher, Hash, Hasher},
    io::{Read, Write},
    path::PathBuf,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

pub const DAY: u64 = 86_400_000;
const MAXIMUM: u64 = 150 << 20;
/// The heaviest thing kept, unless asked otherwise.
const CHOICE: usize = 6 << 20;
/// Between one count of the folder and the next.
const RECOUNT: u64 = 4 << 20;
/// The same content again isn't written, unless the copy on disk is older than this: it must not expire while still right.
const SAME_FOR: u64 = DAY;

pub struct Stash {
    dir: PathBuf,
    key: LessSafeKey,
    names: hmac::Key,
    round: AtomicU64,
    written_all: AtomicU64,
    most: AtomicU64,
    heaviest: usize,
    /** What was last written under each name, and when. */
    written: Mutex<HashMap<String, (u64, u64)>>,
}
pub fn right_now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}

impl Stash {
    pub fn new(dir: PathBuf, k: [u8; 32]) -> Self {
        crate::store::reserved(&dir);
        Stash {
            dir,
            key: LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &k).expect("32 byte")),
            names: hmac::Key::new(hmac::HMAC_SHA256, &k),
            round: AtomicU64::new(0),
            written_all: AtomicU64::new(RECOUNT),
            most: AtomicU64::new(MAXIMUM),
            heaviest: CHOICE,
            written: Mutex::default(),
        }
    }
    pub fn large(self, heaviest: usize) -> Self {
        Stash { heaviest, ..self }
    }
    /// How much it may take in all.
    pub fn room(&self, most: u64) {
        self.most.store(most, Ordering::Relaxed);
        self.thin_out(most)
    }
    pub fn used(&self) -> u64 {
        std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| Some(f.metadata().ok()?.len()))
            .sum()
    }
    pub fn nearly_full(&self) -> bool {
        self.used() > self.most.load(Ordering::Relaxed) / 100 * 88
    }
    pub fn has(&self, what_is: &str) -> bool {
        self.file(what_is).exists()
    }
    pub fn forget(&self, what_is: &str) {
        let _ = std::fs::remove_file(self.file(what_is));
    }
    /// As if it were last used then: the oldest are the first to go.
    pub fn write_as_of(&self, what_is: &str, light: &[u8], origin: u64, then: SystemTime) {
        self.write_down(what_is, light, origin);
        let _ = std::fs::File::options().append(true).open(self.file(what_is)).and_then(|f| f.set_modified(then));
    }
    /// Grows whenever everything is thrown away: what was being read before must not come back.
    pub fn round(&self) -> u64 {
        self.round.load(Ordering::SeqCst)
    }
    fn file(&self, what_is: &str) -> PathBuf {
        self.dir.join(
            hmac::sign(&self.names, what_is.as_bytes()).as_ref()[..16]
                .iter()
                .map(|b| format!("{b:02x}"))
                .collect::<String>(),
        )
    }
    fn close(&self, what_is: &str, light: &[u8], now: u64) -> Option<Vec<u8>> {
        let mut z = DeflateEncoder::new(now.to_le_bytes().to_vec(), Compression::fast());
        z.write_all(light).ok()?;
        let mut b = z.finish().ok()?;
        let mut n = [0u8; 12];
        SystemRandom::new().fill(&mut n).ok()?;
        self.key
            .seal_in_place_append_tag(Nonce::assume_unique_for_key(n), Aad::from(what_is.as_bytes()), &mut b)
            .ok()?;
        Some([&n[..], &b[..]].concat())
    }
    fn reopen(&self, what_is: &str, b: &[u8], now: u64, holds: u64) -> Option<Vec<u8>> {
        let (n, remainder) = b.split_at_checked(12)?;
        let mut remainder = remainder.to_vec();
        let light = self
            .key
            .open_in_place(Nonce::try_assume_unique_for_key(n).ok()?, Aad::from(what_is.as_bytes()), &mut remainder)
            .ok()?;
        let (moment, z) = light.split_at_checked(8)?;
        if now.checked_sub(u64::from_le_bytes(moment.try_into().ok()?)).is_none_or(|e| e > holds) {
            return None;
        }
        let mut o = vec![];
        DeflateDecoder::new(z).take(64 << 20).read_to_end(&mut o).ok()?;
        Some(o)
    }
    /// `holds`: how old at most, in milliseconds.
    pub fn load(&self, what_is: &str, holds: u64) -> Option<Vec<u8>> {
        let f = self.file(what_is);
        let b = std::fs::read(&f).ok()?;
        let o = self.reopen(what_is, &b, right_now(), holds);
        if o.is_none() {
            let _ = std::fs::remove_file(&f);
        }
        // Used now: it's among the last to go. Not at every reading, which must not cost a write.
        else if std::fs::metadata(&f)
            .and_then(|m| m.modified())
            .is_ok_and(|t| t.elapsed().is_ok_and(|e| e > Duration::from_secs(3600)))
        {
            let _ = std::fs::File::options().append(true).open(&f).and_then(|f| f.set_modified(SystemTime::now()));
        }
        o
    }
    /// `origin`: what `round()` said when it was asked for.
    pub fn write_down(&self, what_is: &str, light: &[u8], origin: u64) {
        // The lists and the mailboxes come back every couple of minutes, nearly always the same: no compressing, encrypting and writing for nothing.
        let (now, mark) = (right_now(), {
            let mut h = DefaultHasher::new();
            light.hash(&mut h);
            h.finish()
        });
        if self
            .written
            .lock()
            .unwrap()
            .get(what_is)
            .is_some_and(|&(m, t)| m == mark && now.saturating_sub(t) < SAME_FOR)
            && self.file(what_is).exists()
        {
            return;
        }
        let Some(b) = self.close(what_is, light, right_now()).filter(|b| b.len() <= self.heaviest) else { return };
        if origin != self.round() {
            return;
        }
        crate::store::write_down(&self.file(what_is), &b);
        // Emptied in the meantime: this one was old.
        if origin != self.round() {
            let _ = std::fs::remove_file(self.file(what_is));
            return;
        }
        self.written.lock().unwrap().insert(what_is.into(), (mark, now));
        if self.written_all.fetch_add(b.len() as u64, Ordering::Relaxed) + b.len() as u64 > RECOUNT {
            self.written_all.store(0, Ordering::Relaxed);
            self.thin_out(self.most.load(Ordering::Relaxed))
        }
    }
    fn thin_out(&self, maximum: u64) {
        let l = std::fs::read_dir(&self.dir)
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|f| {
                let m = f.metadata().ok()?;
                Some((m.modified().ok()?, m.len(), f.path()))
            })
            .collect();
        for f in overflow(l, maximum) {
            let _ = std::fs::remove_file(f);
        }
    }
    pub fn empty_out(&self) {
        self.round.fetch_add(1, Ordering::SeqCst);
        self.written.lock().unwrap().clear();
        for f in std::fs::read_dir(&self.dir).into_iter().flatten().flatten() {
            let _ = std::fs::remove_file(f.path());
        }
    }
}
/// Used least recently first, until a tenth is free.
fn overflow(mut l: Vec<(SystemTime, u64, PathBuf)>, maximum: u64) -> Vec<PathBuf> {
    let mut grand_total: u64 = l.iter().map(|x| x.1).sum();
    if grand_total <= maximum {
        return vec![];
    }
    l.sort();
    l.into_iter()
        .take_while(|x| {
            let yes = grand_total > maximum / 10 * 9;
            grand_total = grand_total.saturating_sub(x.1);
            yes
        })
        .map(|x| x.2)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn there_and_back() {
        let d = crate::store::test_folder("scorta");
        let s = Stash::new(d.clone(), [7; 32]);
        s.write_down("m uno", b"perche no", s.round());
        assert_eq!(s.load("m uno", DAY).unwrap(), b"perche no");
        assert!(s.load("m due", DAY).is_none());
        let b = std::fs::read(s.file("m uno")).unwrap();
        assert!(!b.windows(6).any(|w| w == b"perche"));
        // Of something else, too old, from the future or damaged.
        assert!(
            s.reopen("m due", &b, right_now(), DAY).is_none()
                && s.reopen("m uno", &b, right_now() + 2 * DAY, DAY).is_none()
                && s.reopen("m uno", &b, 1, DAY).is_none()
                && s.reopen("m uno", &b[..9], right_now(), DAY).is_none()
        );
        let before = s.round();
        s.empty_out();
        s.write_down("m uno", b"vecchio", before);
        assert!(s.load("m uno", DAY).is_none());
        assert!(Stash::new(d.clone(), [8; 32]).load("m uno", DAY).is_none());
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn the_same_again_isnt_written() {
        let d = crate::store::test_folder("uguale");
        let s = Stash::new(d.clone(), [7; 32]);
        s.write_down("elenco", b"uno", s.round());
        let first = std::fs::read(s.file("elenco")).unwrap();
        s.write_down("elenco", b"uno", s.round());
        assert_eq!(std::fs::read(s.file("elenco")).unwrap(), first, "riscritta uguale");
        s.write_down("elenco", b"due", s.round());
        assert_eq!(s.load("elenco", DAY).unwrap(), b"due");
        // Gone from the disk: written again even if the same.
        std::fs::remove_file(s.file("elenco")).unwrap();
        s.write_down("elenco", b"due", s.round());
        assert_eq!(s.load("elenco", DAY).unwrap(), b"due");
        // Old: written again, so that it doesn't expire.
        s.written.lock().unwrap().insert(
            "elenco".into(),
            (
                {
                    let mut h = DefaultHasher::new();
                    b"due".hash(&mut h);
                    h.finish()
                },
                right_now() - SAME_FOR - 1,
            ),
        );
        let before = std::fs::read(s.file("elenco")).unwrap();
        s.write_down("elenco", b"due", s.round());
        assert_ne!(std::fs::read(s.file("elenco")).unwrap(), before);
        s.empty_out();
        s.write_down("elenco", b"due", s.round());
        assert_eq!(s.load("elenco", DAY).unwrap(), b"due");
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn room_and_age() {
        let d = crate::store::test_folder("spazio");
        let s = Stash::new(d.clone(), [7; 32]);
        for (n, k) in ["vecchia", "nuova"].iter().enumerate() {
            s.write_as_of(k, k.as_bytes(), s.round(), UNIX_EPOCH + Duration::from_secs(n as u64 + 1))
        }
        assert!(s.has("vecchia") && s.has("nuova") && s.used() > 0);
        s.room(s.used() - 1);
        assert!(!s.has("vecchia") && s.has("nuova"));
        s.forget("nuova");
        assert!(!s.has("nuova") && s.used() == 0);
        std::fs::remove_dir_all(d).unwrap();
    }
    #[test]
    fn least_used_go_out() {
        let t = |n: u64| UNIX_EPOCH + Duration::from_secs(n);
        let l = vec![(t(3), 40, "a".into()), (t(1), 40, "b".into()), (t(2), 40, "c".into())];
        assert_eq!(overflow(l.clone(), 100), [PathBuf::from("b")]);
        assert!(overflow(l, 120).is_empty());
    }
}
