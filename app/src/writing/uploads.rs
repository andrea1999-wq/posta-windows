//! Files that don't fit in a message go to the user's own Google Drive or OneDrive, a piece at a time, as web/src/writing/bigFiles.ts.
use crate::{
    api::{Api, Body, Error, Outcome, escape},
    sheet::{int_of, text_of},
};
use serde_json::{Value, json};
use std::{
    future::Future,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};
use tokio::time::sleep;

/// `None`: it was stopped.
#[derive(Clone, Debug, PartialEq)]
pub struct Link {
    pub id: String,
    pub url: String,
    pub label: String,
    pub weight: u64,
    pub drive: String,
}
pub struct Point {
    pub after: u64,
    pub link: Option<String>,
}
/// The connection or the service is momentarily missing: worth another try.
fn transient(e: &Error) -> bool {
    matches!(e, Error::Slow | Error::Unreachable | Error::Server { status: 408 | 503 | 504, .. })
}
/// `one(from, how many)` sends a piece and says where to go on from.
pub async fn submit<F: Future<Output = Outcome<Point>>>(
    weight: u64,
    piece: u64,
    still: &AtomicBool,
    waiting: Duration,
    mut one: impl FnMut(u64, u64) -> F,
    done_all: impl Fn(u64),
) -> Outcome<Option<String>> {
    let (mut origin, mut drops) = (0, 0u32);
    loop {
        if still.load(Ordering::Relaxed) {
            return Ok(None);
        }
        match one(origin, piece.min(weight - origin)).await {
            Err(e) => {
                drops += 1;
                if !transient(&e) || drops > 5 {
                    return Err(e);
                }
                sleep(waiting * drops).await
            }
            Ok(Point { link: Some(l), .. }) => return Ok(Some(l)),
            Ok(p) => {
                if p.after > origin {
                    drops = 0
                } else {
                    drops += 1;
                    if drops > 5 {
                        return Err(Error::Server {
                            caption: tr!("Il caricamento non va avanti: riprova più tardi."),
                            status: 0,
                            expired: false,
                            code: false,
                        });
                    }
                }
                origin = p.after.min(weight);
                done_all(origin)
            }
        }
    }
}
pub fn drive(kind: &str) -> &str {
    match kind {
        "google" => "Google Drive",
        "microsoft" => "OneDrive",
        x => x,
    }
}
pub async fn remove(api: &Api, id: &str) {
    let _ = api.submit("DELETE", &format!("api/uploads/{}", escape(id)), Value::Null).await;
}
/// Halfway, whatever is already up there is taken away.
pub async fn upload(
    api: Arc<Api>,
    d: Value,
    file: Vec<PathBuf>,
    still: Arc<AtomicBool>,
    mark: impl Fn(u64),
) -> Outcome<Vec<Link>> {
    let fault = |e: std::io::Error| Error::Server { caption: e.to_string(), status: 0, expired: false, code: false };
    let (mut ready_all, mut before): (Vec<Link>, u64) = (vec![], 0);
    for f in file {
        let r: Outcome<Option<Link>> = async {
            let weight = std::fs::metadata(&f).map_err(fault)?.len();
            let label = f.file_name().unwrap_or_default().to_string_lossy().into_owned();
            let r = api
                .submit(
                    "POST",
                    "api/uploads",
                    json!({"driveId": d["id"], "name": label, "type": crate::file::mime_type(&label), "size": weight}),
                )
                .await?;
            let id = text_of(&r, "id").to_string();
            let u = submit(
                weight,
                int_of(&r, "chunk").max(1) as u64,
                &still,
                Duration::from_secs(1),
                |origin, how_many| {
                    let (api, f, id) = (api.clone(), f.clone(), id.clone());
                    async move {
                        let b = tokio::task::spawn_blocking(move || piece(&f, origin, how_many))
                            .await
                            .map_err(|_| Error::Unreachable)?
                            .map_err(fault)?;
                        let v: Value = api
                            .open("PUT", &format!("api/uploads/{}?from={origin}", escape(&id)), Body::Byte(b), 600)
                            .await?
                            .text()
                            .await
                            .ok()
                            .and_then(|t| serde_json::from_str(&t).ok())
                            .unwrap_or_default();
                        Ok(Point { after: int_of(&v, "next").max(0) as u64, link: v["url"].as_str().map(Into::into) })
                    }
                },
                |k| mark(before + k),
            )
            .await;
            match u {
                Ok(Some(url)) => Ok(Some(Link { id, url, label, weight, drive: drive(text_of(&d, "kind")).into() })),
                x => {
                    remove(&api, &id).await;
                    x.map(|_| None)
                }
            }
        }
        .await;
        match r {
            Ok(Some(l)) => {
                before += l.weight;
                ready_all.push(l)
            }
            x => {
                for l in &ready_all {
                    remove(&api, &l.id).await
                }
                return x.map(|_| vec![]);
            }
        }
    }
    Ok(ready_all)
}
pub fn piece(f: &std::path::Path, origin: u64, how_many: u64) -> std::io::Result<Vec<u8>> {
    use std::io::{Read, Seek, SeekFrom};
    let mut x = std::fs::File::open(f)?;
    x.seek(SeekFrom::Start(origin))?;
    let mut b = vec![0; how_many as usize];
    x.read_exact(&mut b)?;
    Ok(b)
}
/// Which of them still fit: `already` bytes are taken, `max` is the limit (None: not known).
pub fn come_in(weights: &[u64], already: u64, max: Option<u64>) -> Vec<bool> {
    let mut p = already;
    weights
        .iter()
        .map(|x| {
            let yes = max.is_none_or(|m| p + x <= m);
            if yes {
                p += x
            }
            yes
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    fn spin(r: Vec<Outcome<Point>>) -> (Outcome<Option<String>>, Vec<(u64, u64)>) {
        let (r, requests) = (Mutex::new(r.into_iter()), Mutex::new(vec![]));
        let rt = tokio::runtime::Builder::new_current_thread().enable_all().build().unwrap();
        let o = rt.block_on(submit(
            25,
            10,
            &AtomicBool::new(false),
            Duration::ZERO,
            |origin, q| {
                requests.lock().unwrap().push((origin, q));
                let x = r.lock().unwrap().next().unwrap_or(Err(Error::Unreachable));
                async { x }
            },
            |_| {},
        ));
        (o, requests.into_inner().unwrap())
    }
    fn p(after: u64) -> Outcome<Point> {
        Ok(Point { after, link: None })
    }
    #[test]
    fn in_pieces() {
        let (o, c) = spin(vec![
            p(10),
            Err(Error::Slow),
            p(15),
            Ok(Point { after: 25, link: Some("https://example.com/x".into()) }),
        ]);
        assert_eq!((o, c), (Ok(Some("https://example.com/x".into())), vec![(0, 10), (10, 10), (10, 10), (15, 10)]));
    }
    #[test]
    fn gives_up_in_time() {
        assert_eq!(spin(vec![]).1.len(), 6);
        assert!(spin((0..9).map(|_| p(0)).collect()).0.is_err());
        let no = || Error::Server { caption: "Spazio finito".into(), status: 400, expired: false, code: false };
        assert_eq!(spin(vec![Err(no())]), (Err(no()), vec![(0, 10)]));
    }
    #[test]
    fn which_ones_fit() {
        assert_eq!(come_in(&[5, 10, 3], 4, Some(12)), [true, false, true]);
        assert_eq!(come_in(&[99], 0, None), [true])
    }
}
