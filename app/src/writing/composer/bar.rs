//! The bar above the text: its menus, and what it shows of the text at the cursor. What it does to the text is in `formatting.js`.
use super::*;
use crate::TextLook;

/// The same names and values as `formatting.js`: a test keeps them together.
pub(super) const FONTS: [&str; 7] =
    ["Arial", "Verdana", "Tahoma", "Trebuchet MS", "Georgia", "Times New Roman", "Courier New"];
pub(super) const SIZES: [i64; 8] = [10, 12, 13, 15, 18, 24, 32, 48];
pub(super) const TINTS: [&str; 10] =
    ["#d32f2f", "#e8590c", "#b7791f", "#2f9e44", "#0c8599", "#1c7ed6", "#7048e8", "#d6336c", "#868e96", "#000000"];
pub(super) const MARKERS: [&str; 7] = ["#fff176", "#ffcc80", "#b2f2bb", "#a5d8ff", "#fcc2d7", "#d0bfff", "#dee2e6"];
pub(super) const WIDTHS: [i64; 3] = [200, 400, 600];

/// The cursor moved, or the text under it changed.
pub(super) fn looks(a: &App, v: &Value) {
    let (t, yes) = (|k: &str| text_of(v, k).to_string(), |k: &str| v[k] == true);
    a.f.set_s_look(TextLook {
        font: t("font").into(),
        size: v["size"].as_i64().map(|n| n.to_string()).unwrap_or_default().into(),
        bold: yes("bold"),
        italic: yes("italic"),
        underline: yes("underline"),
        strike: yes("strike"),
        align: t("align").into(),
        title: matches!(text_of(v, "block"), "h1" | "h2"),
        table: yes("table"),
        photo: v["image"].as_i64().map(|n| n.to_string()).unwrap_or_default().into(),
        place: t("place").into(),
    });
    st(|s| s.look = v.clone());
}
/// Back to the text, where the cursor was, and there it's done.
fn shape(what: &str, args: Value) {
    in_text();
    js(&format!("posta.format({},{args})", text_js(what)))
}
/// A number typed by hand, kept between the two limits.
pub(super) fn number(t: &str, from: i64, to: i64) -> Option<i64> {
    t.trim().replace(',', ".").parse::<f64>().ok().filter(|n| n.is_finite()).map(|n| (n.round() as i64).clamp(from, to))
}

/// A button of the bar. False: it isn't one of ours, but a plain command of the page.
pub(super) fn bar(a: &Rc<App>, what: &str, at: f32) -> bool {
    let look = st(|s| s.look.clone()).unwrap_or_default();
    let menu =
        |heading: String, choices: Vec<Choice>| Panel { menu: true, top: true, heading, choices, ..Default::default() };
    match what {
        "carattere" => {
            let now = text_of(&look, "font").to_string();
            let mut l = vec![Choice { tick: now.is_empty(), ..choice("normale", "i_text", tr!("Carattere normale")) }];
            l.extend(FONTS.iter().map(|n| Choice { tick: now == *n, font: n, ..choice(n, "i_text", n.to_string()) }));
            panel(a, at, menu(tr!("Carattere"), l), |_, id, _| match id {
                "" => in_text(),
                "normale" => shape("font", json!([""])),
                n => shape("font", json!([n])),
            });
        }
        "grandezza" => {
            let now = look["size"].as_i64().unwrap_or(15);
            let mut l = vec![choice("scritta", "i_done", tr!("Usa questa grandezza")).look("first")];
            l.extend(
                SIZES
                    .iter()
                    .map(|n| Choice { tick: *n == now, ..choice(&n.to_string(), "i_text_size", n.to_string()) }),
            );
            let fields =
                vec![Field { id: "numero", label: tr!("Grandezza del testo"), value: now.to_string(), kind: "number" }];
            panel(a, at, Panel { fields, ..menu(String::new(), l) }, |_, id, v| {
                match number(if id == "scritta" { text_of(v, "numero") } else { id }, 6, 120) {
                    Some(n) => shape("size", json!([n])),
                    None => in_text(),
                }
            });
        }
        "titolo" => {
            let now = text_of(&look, "block").to_string();
            let l = [("text", tr!("Testo normale")), ("h1", tr!("Titolo grande")), ("h2", tr!("Titolo medio"))].map(
                |(k, n)| Choice { tick: now == k, ..choice(k, if k == "text" { "i_text" } else { "i_heading" }, n) },
            );
            panel(a, at, menu(tr!("Titolo"), l.into()), |_, id, _| {
                if id.is_empty() { in_text() } else { shape("block", json!([id])) }
            });
        }
        "colore" | "evidenziatore" => {
            let (way, heading, none, swatches) = if what == "colore" {
                ("color", tr!("Colore del testo"), tr!("Automatico"), &TINTS[..])
            } else {
                ("marker", tr!("Evidenziatore"), tr!("Nessuno"), &MARKERS[..])
            };
            let l = vec![
                choice("nessuno", "i_clean", none),
                choice("altro", "i_palette", tr!("Usa questo colore")).look("first"),
            ];
            let fields = vec![Field { id: "altro", label: tr!("Altro…"), value: swatches[0].into(), kind: "color" }];
            panel(a, at, Panel { swatches: swatches.to_vec(), fields, ..menu(heading, l) }, move |_, id, v| match id {
                "" => in_text(),
                "nessuno" => shape(way, json!([null])),
                "altro" => shape(way, json!([text_of(v, "altro")])),
                c => shape(way, json!([c])),
            });
        }
        "allinea" => {
            let now = text_of(&look, "align").to_string();
            let mut l: Vec<_> = [
                ("left", "i_align_left", tr!("Allinea a sinistra")),
                ("center", "i_align_center", tr!("Centra")),
                ("right", "i_align_right", tr!("Allinea a destra")),
                ("justify", "i_align_justify", tr!("Giustifica")),
            ]
            .into_iter()
            .map(|(k, i, n)| Choice { tick: now == k, ..choice(k, i, n) })
            .collect();
            l.extend([
                choice("piu", "i_indent", tr!("Aumenta il rientro")),
                choice("meno", "i_outdent", tr!("Riduci il rientro")),
            ]);
            panel(a, at, menu(tr!("Allineamento e rientri"), l), |_, id, _| match id {
                "" => in_text(),
                "piu" | "meno" => shape("indent", json!([id == "piu"])),
                k => shape("align", json!([k])),
            });
        }
        "tabella" if look["table"] == true => {
            let l = [
                ("row+", "i_plus", tr!("Aggiungi riga")),
                ("column+", "i_plus", tr!("Aggiungi colonna")),
                ("row-", "i_close", tr!("Togli riga")),
                ("column-", "i_close", tr!("Togli colonna")),
            ]
            .map(|(k, i, n)| choice(k, i, n));
            let l = l.into_iter().chain([choice("table-", "i_delete", tr!("Togli tabella")).look("red")]).collect();
            panel(a, at, menu(tr!("Tabella"), l), |_, id, _| {
                if id.is_empty() { in_text() } else { shape("changeTable", json!([id])) }
            });
        }
        "tabella" => {
            let field = |id, label, value: &str| Field { id, label, value: value.into(), kind: "number" };
            let fields = vec![field("righe", tr!("Righe"), "3"), field("colonne", tr!("Colonne"), "3")];
            let l = vec![
                choice("inserisci", "i_table", tr!("Inserisci")).look("first"),
                choice("", "i_close", tr!("Annulla")),
            ];
            panel(
                a,
                0.0,
                Panel { heading: tr!("Tabella"), fields, choices: l, ..Default::default() },
                |_, id, v| match (id, number(text_of(v, "righe"), 1, 50), number(text_of(v, "colonne"), 1, 20)) {
                    ("inserisci", Some(r), Some(c)) => shape("table", json!([r, c])),
                    _ => in_text(),
                },
            );
        }
        "immagine" => a.run(signature::chosen_file(), |a, r| match r {
            Ok(Some((_, Some(src)))) => {
                let (most, start) = signature::measures(a);
                in_text();
                js(&format!("posta.insertImage({},{most},{start})", text_js(&src)))
            }
            Ok(Some((n, None))) => a.say(&tr!("Immagine non leggibile: {0}", n)),
            _ => in_text(),
        }),
        "linea" => shape("line", json!([])),
        "foto" => photo(a, at, look["image"].as_i64().unwrap_or(0)),
        x if x.starts_with("foto ") => signature::picture(a, &x[5..]),
        _ => return false,
    }
    true
}
/// How wide the picture chosen has to be.
fn photo(a: &Rc<App>, at: f32, now: i64) {
    let mut l = vec![choice("scritta", "i_done", tr!("Usa questa larghezza")).look("first")];
    l.extend(WIDTHS.iter().map(|n| Choice { tick: *n == now, ..choice(&n.to_string(), "i_image", n.to_string()) }));
    l.push(choice("originale", "i_refresh", tr!("Originale")));
    let fields =
        vec![Field { id: "numero", label: tr!("Larghezza dell’immagine"), value: now.to_string(), kind: "number" }];
    panel(a, at, Panel { menu: true, top: true, fields, choices: l, ..Default::default() }, |_, id, v| match id {
        "originale" => shape("resize", json!([null])),
        _ => match number(if id == "scritta" { text_of(v, "numero") } else { id }, 10, 2000) {
            Some(n) => shape("resize", json!([n])),
            None => in_text(),
        },
    });
}
