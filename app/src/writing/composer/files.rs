//! Attachments, and the big ones that go to the drive.
use super::*;

pub fn add(a: &Rc<App>, paths: Vec<PathBuf>) {
    if !st(|s| s.ready && !s.sending && s.signature.is_none()).unwrap_or(false) {
        return;
    }
    let chosen: Vec<Newer> = paths
        .into_iter()
        .filter_map(|path| {
            let m = std::fs::metadata(&path).ok().filter(|m| m.is_file())?;
            Some(Newer { label: path.file_name()?.to_string_lossy().into_owned(), weight: m.len(), path })
        })
        .collect();
    let Some((outside, max)) = st(|s| {
        let max = limit(s);
        let well = uploads::come_in(
            &chosen.iter().map(|x| x.weight).collect::<Vec<_>>(),
            weight(s) as u64,
            max.map(|m| m as u64),
        );
        let mut outside = vec![];
        for (x, yes) in chosen.into_iter().zip(well) {
            if yes { s.new_all.push(x) } else { outside.push(x) }
        }
        (outside, max.unwrap_or(0))
    }) else {
        return;
    };
    draw(a);
    if outside.is_empty() {
        return;
    }
    let m = file::size_text(max);
    let reason = match outside.iter().find(|x| x.weight as i64 > max) {
        Some(x) => tr!(
            "“{0}” pesa {1}: con questa casella gli allegati possono pesare al massimo {2} in tutto.",
            x.label,
            file::size_text(x.weight as i64),
            m
        ),
        None => tr!(
            "Non c’è più posto per {0}: con questa casella gli allegati possono pesare al massimo {1} in tutto.",
            outside.iter().map(|x| format!("“{}”", x.label)).collect::<Vec<_>>().join(", "),
            m
        ),
    };
    let api = a.api.clone();
    a.run(async move { api.load("api/drives").await }, move |a, r| {
        let drives = list(&r.unwrap_or_default()["drives"]);
        if !is_open() {
            return;
        }
        if drives.is_empty() {
            return a.say(&format!(
                "{reason} {}",
                tr!("Per mandarli con un link collega Google Drive o OneDrive in Impostazioni, Posta.")
            ));
        }
        sheet::open(a, "grandi");
        let mut c = Card::new(tr!("File troppo grandi per una mail"));
        c.tab();
        c.caption(reason).caption(tr!(
            "Posso metterli nel tuo spazio e scrivere il link nel messaggio: chi lo ha può vederli e scaricarli."
        ));
        for d in drives {
            let f = outside.clone();
            c.icon_button(
                "tasto",
                "i_outbox",
                format!("{} · {}", uploads::drive(text_of(&d, "kind")), text_of(&d, "email")),
                move |a| {
                    sheet::close(a);
                    upload(a, d.clone(), f.clone())
                },
            );
        }
        c.footer_button("tasto2", "", tr!("Annulla"), sheet::close);
        c.show(a, "grandi");
    });
}
pub(super) fn upload(a: &Rc<App>, drive: Value, l: Vec<Newer>) {
    if st(|s| s.rises.is_some()).unwrap_or(true) {
        return a.say(&tr!("Aspetta che finisca il caricamento di prima."));
    }
    let still = Arc::new(AtomicBool::new(false));
    let Some(round) = st(|s| {
        s.rises = Some(Rises {
            how_many: l.len(),
            weight: l.iter().map(|x| x.weight).sum(),
            done_all: 0,
            still: still.clone(),
        });
        s.round
    }) else {
        return;
    };
    draw(a);
    let (api, api2) = (a.api.clone(), a.api.clone());
    a.run(
        uploads::upload(api, drive, l.into_iter().map(|x| x.path).collect(), still, move |k| {
            then(move |a| {
                if st(|s| s.round) == Some(round) {
                    st(|s| {
                        if let Some(c) = &mut s.rises {
                            c.done_all = k
                        }
                    });
                    draw(a)
                }
            })
        }),
        move |a, r| {
            // Closed meanwhile: nobody will get these links.
            if st(|s| s.round) != Some(round) {
                if let Ok(l) = r {
                    a.rt.spawn(async move {
                        for x in l {
                            uploads::remove(&api2, &x.id).await
                        }
                    });
                }
                return;
            }
            st(|s| s.rises = None);
            match r {
                Ok(l) => {
                    for x in &l {
                        js(&format!(
                            "posta.insert({})",
                            text_js(&format!(
                                "<div data-file=\"\"><a href=\"{}\">{}</a> ({}, {})</div>",
                                document::caption(&x.url),
                                document::caption(&x.label),
                                file::size_text(x.weight as i64),
                                document::caption(&x.drive)
                            ))
                        ))
                    }
                    st(|s| {
                        s.orphans.extend(l.iter().map(|x| x.id.clone()));
                        s.linked.extend(l)
                    });
                }
                Err(e) => a.mistake(&e),
            }
            draw(a);
        },
    );
}
