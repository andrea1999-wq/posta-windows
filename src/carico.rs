//! Files that don't fit in a message go to the user's own Google Drive or OneDrive, a piece at a time, as web/src/bigFiles.ts.
use crate::{api::{Api, Corpo, Errore, Esito, q}, foglio::{n, s}};
use serde_json::{Value, json};
use std::{future::Future, path::PathBuf, sync::{Arc, atomic::{AtomicBool, Ordering}}, time::Duration};
use tokio::time::sleep;

/// `None`: it was stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct Link { pub id: String, pub url: String, pub nome: String, pub peso: u64, pub disco: String }
pub struct Punto { pub dopo: u64, pub link: Option<String> }
/// The connection or the service is momentarily missing: worth another try.
fn passeggero(e: &Errore) -> bool { matches!(e, Errore::Lento | Errore::Irraggiungibile | Errore::Server { stato: 408 | 503 | 504, .. }) }
/// `uno(da, quanti)` sends a piece and says where to go on from.
pub async fn manda<F: Future<Output = Esito<Punto>>>(peso: u64, pezzo: u64, fermo: &AtomicBool, attesa: Duration, mut uno: impl FnMut(u64, u64) -> F, fatti: impl Fn(u64)) -> Esito<Option<String>> {
    let (mut da, mut cadute) = (0, 0u32);
    loop {
        if fermo.load(Ordering::Relaxed) { return Ok(None) }
        match uno(da, pezzo.min(peso - da)).await {
            Err(e) => { cadute += 1; if !passeggero(&e) || cadute > 5 { return Err(e) } sleep(attesa * cadute).await }
            Ok(Punto { link: Some(l), .. }) => return Ok(Some(l)),
            Ok(p) => { if p.dopo > da { cadute = 0 } else { cadute += 1; if cadute > 5 { return Err(Errore::Server { testo: tr!("Il caricamento non va avanti: riprova più tardi."), stato: 0, scaduto: false, codice: false }) } } da = p.dopo.min(peso); fatti(da) }
        }
    }
}
pub fn disco(kind: &str) -> &str { match kind { "google" => "Google Drive", "microsoft" => "OneDrive", x => x } }
pub async fn togli(api: &Api, id: &str) { let _ = api.manda("DELETE", &format!("api/uploads/{}", q(id)), Value::Null).await; }
/// Halfway, whatever is already up there is taken away.
pub async fn carica(api: Arc<Api>, d: Value, file: Vec<PathBuf>, fermo: Arc<AtomicBool>, segna: impl Fn(u64)) -> Esito<Vec<Link>> {
    let guasto = |e: std::io::Error| Errore::Server { testo: e.to_string(), stato: 0, scaduto: false, codice: false };
    let (mut pronti, mut prima): (Vec<Link>, u64) = (vec![], 0);
    for f in file {
        let r: Esito<Option<Link>> = async {
            let peso = std::fs::metadata(&f).map_err(guasto)?.len();
            let nome = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let r = api.manda("POST", "api/uploads", json!({"driveId": d["id"], "name": nome, "type": crate::file::tipo(&nome), "size": peso})).await?;
            let id = s(&r, "id").to_string();
            let u = manda(peso, n(&r, "chunk").max(1) as u64, &fermo, Duration::from_secs(1), |da, quanti| { let (api, f, id) = (api.clone(), f.clone(), id.clone()); async move {
                let b = tokio::task::spawn_blocking(move || pezzo(&f, da, quanti)).await.map_err(|_| Errore::Irraggiungibile)?.map_err(guasto)?;
                let v: Value = api.apri("PUT", &format!("api/uploads/{}?from={da}", q(&id)), Corpo::Byte(b), 600).await?.text().await.ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default();
                Ok(Punto { dopo: n(&v, "next").max(0) as u64, link: v["url"].as_str().map(Into::into) })
            } }, |k| segna(prima + k)).await;
            match u { Ok(Some(url)) => Ok(Some(Link { id, url, nome, peso, disco: disco(s(&d, "kind")).into() })), x => { togli(&api, &id).await; x.map(|_| None) } }
        }.await;
        match r { Ok(Some(l)) => { prima += l.peso; pronti.push(l) } x => { for l in &pronti { togli(&api, &l.id).await } return x.map(|_| vec![]) } }
    }
    Ok(pronti)
}
fn pezzo(f: &PathBuf, da: u64, quanti: u64) -> std::io::Result<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut x = std::fs::File::open(f)?; x.seek(SeekFrom::Start(da))?;
    let mut b = vec![0; quanti as usize]; x.read_exact(&mut b)?; Ok(b)
}
/// Which of them still fit: `gia` bytes are taken, `max` is the limit (None: not known).
pub fn entrano(pesi: &[u64], gia: u64, max: Option<u64>) -> Vec<bool> { let mut p = gia; pesi.iter().map(|x| { let si = max.is_none_or(|m| p + x <= m); if si { p += x } si }).collect() }

#[cfg(test)]
mod prove {
    use super::*;
    use std::sync::Mutex;
    fn gira(r: Vec<Esito<Punto>>) -> (Esito<Option<String>>, Vec<(u64, u64)>) {
        let (r, chieste) = (Mutex::new(r.into_iter()), Mutex::new(vec![]));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let o = rt.block_on(manda(25, 10, &AtomicBool::new(false), Duration::ZERO, |da, q| { chieste.lock().unwrap().push((da, q)); let x = r.lock().unwrap().next().unwrap_or(Err(Errore::Irraggiungibile)); async { x } }, |_| {}));
        (o, chieste.into_inner().unwrap())
    }
    fn p(dopo: u64) -> Esito<Punto> { Ok(Punto { dopo, link: None }) }
    #[test]
    fn a_pezzi() {
        let (o, c) = gira(vec![p(10), Err(Errore::Lento), p(15), Ok(Punto { dopo: 25, link: Some("https://example.com/x".into()) })]);
        assert_eq!((o, c), (Ok(Some("https://example.com/x".into())), vec![(0, 10), (10, 10), (10, 10), (15, 10)]));
    }
    #[test]
    fn si_arrende() {
        assert_eq!(gira(vec![]).1.len(), 6);
        assert!(gira((0..9).map(|_| p(0)).collect()).0.is_err());
        let no = || Errore::Server { testo: "Spazio finito".into(), stato: 400, scaduto: false, codice: false };
        assert_eq!(gira(vec![Err(no())]), (Err(no()), vec![(0, 10)]));
    }
    #[test]
    fn quali_entrano() { assert_eq!(entrano(&[5, 10, 3], 4, Some(12)), [true, false, true]); assert_eq!(entrano(&[99], 0, None), [true]) }
}
