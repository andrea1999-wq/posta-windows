//! What stands above a message: subject, sender, notes, attachments, and the buttons that float over the text. It's part of the page,
//! because the web view covers our window and everything must scroll together. It lives in a shadow root, out of reach of the
//! message's own styles, and its links carry a word the message can't know.
use crate::document::caption as esc;
use base64::{Engine, engine::general_purpose::STANDARD};
use slint::Color;
use std::fmt::Write;

#[derive(Clone, Default)]
pub struct Entry {
    pub id: String,
    pub glyph: String,
    pub label: String,
    pub red: bool,
}
#[derive(Clone, Default)]
pub struct Person {
    pub who: String,
    pub to: String,
    pub date: String,
    pub preview: String,
    pub initials: String,
    pub tint: Color,
    pub photo: Option<Vec<u8>>,
}
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Note {
    pub id: String,
    pub glyph: String,
    pub caption: String,
    pub tint: Color,
    pub action: String,
    pub other: String,
}
#[derive(Clone, Default)]
pub struct Attachment {
    pub position: usize,
    pub label: String,
    pub weight: String,
    pub glyph: String,
    /** Can be read as an electronic invoice. */
    pub invoice: bool,
}
#[derive(Clone, Default)]
pub struct Pixel {
    pub captions: Vec<String>,
    pub question: String,
    pub choices: Vec<Entry>,
}
#[derive(Clone, Default)]
pub struct Header {
    pub word: String,
    pub subject: String,
    pub people: Vec<Person>,
    pub which: usize,
    pub notes: Vec<Note>,
    pub attachments: Vec<Attachment>,
    pub pixel: Option<Pixel>,
    pub menu: Vec<Entry>,
    pub to_all: bool,
    /// Next to the sender, whether there is a pixel or not: drawing, what it says and its colour.
    pub shield: Option<(&'static str, String, Color)>,
    /// The message on white or on dark, whatever the theme. Drawing and what it does.
    pub backdrop: Option<(&'static str, String)>,
    /// Everybody behind the names, row by row (From, To, Cc, Bcc): name and address. And when, in full.
    pub addresses: Vec<(String, Vec<(String, String)>)>,
    pub when: String,
    /// The list is hidden by its button: here is the one that brings it back. Side by side it's only over the list.
    pub list_hidden: bool,
    /// Long enough to be summed up by one's own assistant.
    pub long: bool,
    /// The invoice open over the message, as the server divided it.
    pub invoice: Option<(usize, serde_json::Value)>,
    /// The appointments attached: `invites.rs` draws them.
    pub invites: Vec<crate::invites::Invited>,
    /// bottom, caption, muted, border, accent, full, danger, veil.
    pub tints: [Color; 8],
    pub zoom: f32,
}
pub fn css(c: Color) -> String {
    format!("rgba({},{},{},{:.3})", c.red(), c.green(), c.blue(), c.alpha() as f32 / 255.0)
}
/// Drawn inside the page, in the colour of the text around it.
pub fn glyph(n: &str) -> String {
    crate::themes::svg(n)
        .map(|b| {
            String::from_utf8_lossy(b).replace("#000", "currentColor").replacen(
                "<svg ",
                "<svg aria-hidden=\"true\" ",
                1,
            )
        })
        .unwrap_or_default()
}
pub fn picture(b: &[u8]) -> Option<String> {
    let kind = if b.starts_with(b"\x89PNG") {
        "png"
    } else if b.starts_with(&[0xff, 0xd8]) {
        "jpeg"
    } else if b.starts_with(b"GIF8") {
        "gif"
    } else if b.get(8..12) == Some(b"WEBP") {
        "webp"
    } else {
        return None;
    };
    Some(format!("data:image/{kind};base64,{}", STANDARD.encode(b)))
}

/// A button that opens a menu below itself, without scripts: while it's open the button reaches the whole page, so that a click anywhere closes it.
fn popup(button: &str, menu: &str, label: &str, i: &str, inner: &str) -> String {
    format!(
        "<details class=\"p\"><summary class=\"{button}\" aria-label=\"{0}\"><span title=\"{0}\">{1}</span></summary><div class=\"{menu}\">{inner}</div></details>",
        esc(label),
        glyph(i)
    )
}

impl Header {
    pub fn link(&self, class: &str, id: &str, hint: &str, inner: &str) -> String {
        format!(
            "<a class=\"{class}\" tabindex=\"0\" draggable=\"false\" href=\"posta:{}/{}\" title=\"{}\">{inner}</a>",
            self.word,
            esc(id),
            esc(hint)
        )
    }
    fn entries(&self, l: &[Entry]) -> String {
        l.iter()
            .map(|e| {
                self.link(
                    if e.red { "e red" } else { "e" },
                    &e.id,
                    "",
                    &format!("{}<span>{}</span>", glyph(&e.glyph), esc(&e.label)),
                )
            })
            .collect()
    }
    fn person(&self, p: &Person, chosen: bool) -> String {
        let face = match p.photo.as_deref().and_then(picture) {
            Some(u) => format!("<img class=\"face\" alt=\"\" src=\"{u}\">"),
            None => format!("<span class=\"face\" style=\"background:{}\">{}</span>", css(p.tint), esc(&p.initials)),
        };
        let pixel = match &self.pixel {
            Some(x) if chosen => popup(
                "i px",
                "m wide",
                &tr!("Pixel di tracciamento"),
                "i_pixel",
                &format!(
                    "<b>{}</b>{}{}{}",
                    esc(&tr!("Pixel di tracciamento")),
                    x.captions.iter().map(|c| format!("<span class=\"t\">{}</span>", esc(c))).collect::<String>(),
                    if x.question.is_empty() {
                        String::new()
                    } else {
                        format!("<span class=\"t q\">{}</span>", esc(&x.question))
                    },
                    self.entries(&x.choices)
                ),
            ),
            _ => String::new(),
        };
        let shield = match &self.shield {
            Some((i, t, tint)) if chosen => {
                self.link("i px", "controlla", t, &format!("<span style=\"color:{}\">{}</span>", css(*tint), glyph(i)))
            }
            _ => String::new(),
        };
        let backdrop = match &self.backdrop {
            Some((i, t)) if chosen => self.link(
                "i px",
                "sfondo",
                t,
                &format!("<span style=\"color:{}\">{}</span>", css(self.tints[1]), glyph(i)),
            ),
            _ => String::new(),
        };
        let names =
            |below: &str, more: &str| format!("<b>{}</b><small><span>{}</span>{more}</small>", esc(&p.who), esc(below));
        let who = if chosen && !self.addresses.is_empty() {
            format!(
                "<details class=\"z\"><summary title=\"{}\">{}</summary>{}</details>",
                esc(&tr!("Mostra dettagli")),
                names(&p.to, &glyph("i_down")),
                self.everybody()
            )
        } else {
            names(if chosen { &p.to } else { &p.preview }, "")
        };
        format!("{face}<div class=\"n\">{who}</div>{shield}{backdrop}{pixel}<span class=\"d\">{}</span>", esc(&p.date))
    }
    /// The addresses behind the names; a click copies one.
    fn everybody(&self) -> String {
        let (mut n, mut o) = (0, String::from("<dl>"));
        for (label, l) in &self.addresses {
            let _ = write!(o, "<dt>{}</dt><dd>", esc(label));
            if l.is_empty() {
                o += &esc(&tr!("(nascosti)"))
            }
            for (name, address) in l {
                o += &self.link(
                    "",
                    &format!("indirizzo/{n}"),
                    &tr!("Copia"),
                    &format!(
                        "{}<span>{}</span>",
                        if name.trim().is_empty() || name == address {
                            String::new()
                        } else {
                            format!("<b>{}</b> ", esc(name))
                        },
                        esc(address)
                    ),
                );
                n += 1;
            }
            o += "</dd>";
        }
        o + &format!("</dl><small>{}</small>", esc(&self.when))
    }
    /// Over the message, closed by a click outside.
    fn invoice_sheet(&self, n: usize, d: &serde_json::Value) -> String {
        let close = |class: &str, inner: &str| self.link(class, "fattura/chiudi", &tr!("Chiudi"), inner);
        let list = |v: &serde_json::Value| v.as_array().cloned().unwrap_or_default();
        let text = |v: &serde_json::Value| esc(v.as_str().unwrap_or(""));
        let mut o = format!("<div class=\"v\">{}<div class=\"x\" role=\"dialog\">", close("", ""));
        for (k, i) in list(&d["invoices"]).iter().enumerate() {
            let about = [
                text(&i["date"]),
                text(&i["format"]),
                if i["signed"] == true { esc(&tr!("Firmata (firma non verificata)")) } else { String::new() },
            ]
            .into_iter()
            .filter(|x| !x.is_empty())
            .collect::<Vec<_>>()
            .join(" · ");
            let push = if k == 0 {
                self.link("i", &format!("file/{n}/salva"), &tr!("Scarica"), &glyph("i_download"))
                    + &close("i", &glyph("i_close"))
            } else {
                String::new()
            };
            let _ = write!(
                o,
                "<header><div><h2>{}</h2><small>{about}</small></div><b class=\"tot\">{}</b>{push}</header>",
                text(&i["title"]),
                text(&i["total"])
            );
            for z in list(&i["sections"]) {
                let _ = write!(o, "<h3>{}</h3><dl>", text(&z["title"]));
                for r in list(&z["rows"]) {
                    let note = text(&r["note"]);
                    let _ = write!(
                        o,
                        "<div><dt>{}{}</dt><dd>{}</dd></div>",
                        text(&r["label"]),
                        if note.is_empty() { note } else { format!("<small>{note}</small>") },
                        text(&r["value"])
                    );
                }
                o += "</dl>";
            }
        }
        o + &format!("<p class=\"note\"><small>{}</small></p></div></div>", text(&d["warning"]))
    }
    pub fn html(&self) -> String {
        format!("<posta-header><template shadowrootmode=\"open\">{}</template></posta-header>", self.inner())
    }
    /// To draw the header again under a message that stays where it is.
    pub fn inner(&self) -> String {
        let [background, text, muted, border, accent, full, danger, veil] = self.tints.map(css);
        let mut o = format!(
            "<style>:host{{all:initial!important;display:block!important;position:relative!important;z-index:2147483647!important}}\
*{{box-sizing:border-box}}.w{{zoom:{};font:14px/1.45 'Segoe UI Variable Text',system-ui,'Segoe UI',Roboto,sans-serif;color:{text};background:{background};padding:66px 24px 0;user-select:text;-webkit-user-select:text;cursor:default}}\
a{{color:inherit;text-decoration:none;cursor:pointer;-webkit-user-select:none;user-select:none}}svg{{width:18px;height:18px;flex:none;display:block}}small{{font-size:12.5px;color:{muted}}}\
h1{{font-family:'Segoe UI Variable Display',system-ui,'Segoe UI',Roboto,sans-serif;font-size:26px;line-height:1.22;letter-spacing:-.02em;font-weight:700;margin:0 0 12px;overflow-wrap:anywhere}}\
.r{{display:flex;align-items:center;gap:12px;padding:9px 0;width:100%}}a.r{{border-radius:14px;padding:9px 10px;margin:0 -10px;width:calc(100% + 20px)}}a.r:hover{{background:{veil}}}\
.face{{width:40px;height:40px;border-radius:50%;flex:none;display:grid;place-items:center;color:#fff;font-weight:600;object-fit:cover;background:#fff}}\
.n{{flex:1;min-width:0;display:flex;flex-direction:column}}.n>*{{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}}.n b{{font-weight:600;font-size:14.5px}}.d{{font-size:12.5px;color:{muted};flex:none}}\
.n small{{display:flex;align-items:center;gap:4px}}.n small span{{overflow:hidden;text-overflow:ellipsis}}.n small svg{{width:14px;height:14px}}.n>.z{{white-space:normal;overflow:visible}}.z>summary{{list-style:none;cursor:pointer;-webkit-user-select:none;user-select:none}}.z>summary::-webkit-details-marker{{display:none}}.z>summary>*{{overflow:hidden;text-overflow:ellipsis;white-space:nowrap}}.z>summary>b{{display:block}}.z>summary:hover b{{color:{accent}}}.z[open] summary svg{{transform:rotate(180deg)}}.r:has(.z[open]){{align-items:flex-start}}\
.z dl{{display:grid;grid-template-columns:auto 1fr;gap:3px 12px;margin:9px 0 5px;font-size:13.5px}}.z dt{{color:{muted};font-weight:600}}.z dd{{margin:0;min-width:0}}.z dd a{{display:block;overflow-wrap:anywhere}}.z dd b{{font-weight:600;font-size:13.5px}}.z dd a span{{color:{accent}}}.z dd a:hover span{{text-decoration:underline}}\
.k{{display:flex;align-items:center;gap:10px;flex-wrap:wrap;border-radius:16px;padding:9px 9px 9px 14px;margin:0 0 8px}}.k>span{{flex:1 1 200px;white-space:pre-line;font-size:13.5px}}\
.b{{border-radius:16px;padding:6px 14px;background:{veil};font-weight:600;font-size:13.5px}}\
.b.on{{background:{full};color:#fff}}.l{{color:{accent};font-weight:600;margin-right:14px}}.l:hover{{text-decoration:underline}}.b:hover,.c:hover,.i:hover{{filter:brightness(.93)}}\
.s{{display:flex;flex-wrap:wrap;gap:8px;padding:0 0 10px}}.c{{display:flex;align-items:center;border-radius:14px;background:{veil};max-width:100%}}.c a{{display:flex;align-items:center;gap:9px;padding:8px 6px 8px 12px;min-width:0;font-size:13px}}.c a+a{{padding:8px 6px}}.c a:last-child{{padding-right:12px}}.c a>span{{overflow:hidden;text-overflow:ellipsis;white-space:nowrap;max-width:240px}}\
.f{{position:fixed;z-index:2;display:flex;gap:8px}}.i{{width:40px;height:40px;border-radius:50%;display:grid;place-items:center;cursor:pointer;outline:0;color:{text}}}\
.f .i,.a{{background:{background};border:1px solid {border};box-shadow:0 3px 12px rgba(0,0,0,.16)}}.px{{color:{accent};background:{veil};width:34px;height:34px}}.i:focus-visible,a:focus-visible{{outline:2px solid {accent};outline-offset:1px}}\
.a{{display:flex;align-items:center;gap:9px;height:42px;padding:0 17px;border-radius:21px;font-weight:600}}.a:hover{{border-color:{accent}}}.a.first{{background:{full};border-color:{full};color:#fff}}\
.p{{position:relative;flex:none}}.m{{position:absolute;right:0;top:46px;width:250px;max-height:min(70vh,620px);overflow:auto;border-radius:18px;padding:6px;background:{background};border:1px solid {border};box-shadow:0 10px 32px rgba(0,0,0,.26);z-index:3;animation:in .15s;text-align:left}}@keyframes in{{from{{opacity:0;transform:translateY(-8px)}}}}.m.wide{{width:310px;padding:14px 10px}}.wide b,.t{{display:block;padding:0 8px 8px}}.t{{font-size:13px;color:{muted}}}.q{{color:{text};font-weight:600}}\
.p>summary{{list-style:none}}.p>summary::-webkit-details-marker{{display:none}}.i>span{{display:grid;place-items:center;width:100%;height:100%}}.p[open]>.i{{filter:none}}.p[open]>.i::before{{content:\"\";position:fixed;inset:0;z-index:2;cursor:default}}\
.e{{display:flex;align-items:center;gap:12px;padding:9px 12px;border-radius:12px}}.e:hover{{background:{veil}}}.e span{{overflow-wrap:anywhere}}.red{{color:{danger}}}.o summary{{cursor:pointer;padding:6px 0;color:{muted};font-size:13px;font-weight:600}}hr{{border:0;border-top:1px solid {border};margin:4px -24px 0}}\
@media(max-width:560px){{.a:not(.first){{padding:0;width:42px;justify-content:center}}.a:not(.first) span{{display:none}}}}@media print{{.f,.px,.s{{display:none}}.w{{padding-top:0}}}}@media(prefers-reduced-motion:reduce){{.m{{animation:none}}}}\
.v{{position:fixed;inset:0;z-index:4;display:grid;place-items:center;padding:24px}}.v>a{{position:absolute;inset:0;background:rgba(10,12,20,.42)}}.x{{position:relative;width:min(640px,100%);max-height:100%;overflow:auto;border-radius:22px;padding:20px 22px;background:{background};border:1px solid {border};box-shadow:0 16px 48px rgba(0,0,0,.34);animation:in .15s}}\
.x header{{display:flex;align-items:flex-start;gap:12px}}.x header>div{{flex:1;min-width:0}}.x h2{{font-size:19px;line-height:1.3;margin:0;overflow-wrap:anywhere}}.x h3{{font-size:13px;margin:16px 0 6px;color:{muted}}}.x .tot{{font-size:19px;color:{accent};white-space:nowrap}}.x dl{{margin:0;border-radius:14px;background:{veil};padding:5px 14px}}.x dl>div{{display:flex;gap:14px;justify-content:space-between;padding:5px 0}}.x dt{{overflow-wrap:anywhere}}.x dt small{{display:block}}.x dd{{margin:0;font-weight:600;text-align:right;overflow-wrap:anywhere}}.x .note{{margin:14px 0 0}}</style><div class=\"w\">",
            self.zoom
        );
        let _ = write!(
            o,
            "<div class=\"f\" style=\"left:12px;top:12px\">{}</div>",
            self.link("i", "back", &tr!("Chiudi il messaggio"), &glyph("i_back"))
        );
        let columns = if self.list_hidden {
            self.link("i", "colonne", &tr!("Mostra l'elenco accanto al messaggio"), &glyph("i_columns3"))
        } else {
            String::new()
        };
        let _ = write!(
            o,
            "<div class=\"f\" style=\"right:16px;top:12px\">{columns}{}</div>",
            popup("i", "m", &tr!("Altro"), "i_dots", &self.entries(&self.menu))
        );
        let answer = |class: &str, id: &str, i: &str, t: String| {
            self.link(class, id, &t, &format!("{}<span>{}</span>", glyph(i), esc(&t)))
        };
        let _ = write!(
            o,
            "<div class=\"f\" style=\"right:16px;bottom:16px\">{}{}{}</div>",
            answer("a", "inoltra", "i_forward", tr!("Inoltra")),
            if self.to_all { answer("a", "tutti", "i_reply_all", tr!("Rispondi a tutti")) } else { String::new() },
            answer("a first", "rispondi", "i_reply", tr!("Rispondi"))
        );
        let _ = write!(o, "<h1>{}</h1>", esc(&self.subject));
        if self.long {
            let _ = write!(
                o,
                "<div class=\"s\"><div class=\"c\">{}</div></div>",
                self.link(
                    "",
                    "riassunto",
                    &tr!("Lo fa il tuo assistente, che legge questi messaggi"),
                    &format!("{}<span>{}</span>", glyph("i_assistant"), esc(&tr!("Riassumi la conversazione")))
                )
            );
        }
        let rest: Vec<String> = self
            .people
            .iter()
            .enumerate()
            .filter(|x| x.0 != self.which)
            .map(|(n, p)| self.link("r", &format!("show/{n}"), "", &self.person(p, false)))
            .collect();
        // A long conversation stays folded, except its latest.
        let fold = if rest.len() > 4 { rest.len() - 2 } else { 0 };
        if fold > 0 {
            let _ = write!(
                o,
                "<details class=\"o\"><summary>{}</summary>{}</details>",
                esc(&tr!("Altri {0} messaggi della conversazione", fold)),
                rest[..fold].concat()
            );
        }
        o += &rest[fold..].concat();
        if let Some(p) = self.people.get(self.which) {
            let _ = write!(o, "<div class=\"r\">{}</div>", self.person(p, true));
        }
        for n in &self.notes {
            let act = |t: &str, w: u8| {
                if t.is_empty() { String::new() } else { self.link("b", &format!("note/{}/{w}", n.id), "", &esc(t)) }
            };
            let _ = write!(
                o,
                "<div class=\"k\" style=\"background:{}\"><i style=\"color:{}\">{}</i><span>{}</span>{}{}</div>",
                css(n.tint.with_alpha(0.12)),
                css(n.tint),
                glyph(&n.glyph),
                esc(&n.caption),
                act(&n.other, 1),
                act(&n.action, 0)
            );
        }
        for (n, i) in self.invites.iter().enumerate() {
            o += &crate::invites::html(self, n, i)
        }
        if !self.attachments.is_empty() {
            o += "<div class=\"s\">";
            for a in &self.attachments {
                // A PDF is already made to be read: the invoice inside it has a button of its own.
                let (n, pdf) = (a.position, crate::file::kind(&a.label) == Some(crate::file::Kind::Pdf));
                let link =
                    |what_is: &str, hint: &str, inner: &str| self.link("", &format!("file/{n}/{what_is}"), hint, inner);
                let main = link(
                    if a.invoice && !pdf { "fattura" } else { "apri" },
                    &a.label,
                    &format!(
                        "{}<span>{}</span><small>{}</small>",
                        glyph(if a.invoice && !pdf { "i_receipt" } else { &a.glyph }),
                        esc(&a.label),
                        esc(&a.weight)
                    ),
                );
                let _ = write!(
                    o,
                    "<div class=\"c\">{main}{}{}</div>",
                    if a.invoice && pdf {
                        link("fattura", &tr!("Vedi la fattura"), &glyph("i_receipt"))
                    } else {
                        String::new()
                    },
                    link("salva", &tr!("Scarica"), &glyph("i_download"))
                );
            }
            if self.attachments.len() > 1 {
                let t = tr!("Scarica tutti ({0})", self.attachments.len());
                let _ = write!(
                    o,
                    "<div class=\"c\">{}</div>",
                    self.link("", "file/0/tutti", &t, &format!("{}<span>{}</span>", glyph("i_download"), esc(&t)))
                );
            }
            o += "</div>";
        }
        o += "<hr>";
        if let Some((n, d)) = &self.invoice {
            o += &self.invoice_sheet(*n, d)
        }
        o + "</div>"
    }
}
impl Pixel {
    /// None: nobody is watching.
    pub fn of(d: &serde_json::Value) -> Option<Self> {
        let t = d["trackers"].as_object()?;
        let names = |k: &str| {
            t.get(k).and_then(|v| v.as_array()).into_iter().flatten().filter_map(|x| x.as_str()).collect::<Vec<_>>()
        };
        let first = |l: &[&str]| {
            l.iter().take(3).copied().collect::<Vec<_>>().join(", ") + if l.len() > 3 { "…" } else { "" }
        };
        let (behind, passed) = (names("names"), names("passed"));
        let (count, blocked) = (
            t.get("count").and_then(|n| n.as_i64()).unwrap_or(behind.len() as i64),
            t.get("blocked").is_some_and(|b| b == true),
        );
        let mut x = Pixel::default();
        if count > 0 {
            x.captions.push(if blocked {
                tr!(
                    "Pixel di tracciamento bloccato ({0}): serviva a sapere se e quando apri il messaggio.",
                    first(&behind)
                )
            } else if d["remoteContentLoaded"] == true {
                tr!(
                    "Questo messaggio ha un pixel di tracciamento ({0}): chi l'ha mandato può sapere che l'hai aperto.",
                    first(&behind)
                )
            } else {
                tr!(
                    "Questo messaggio ha un pixel di tracciamento ({0}): si attiva se mostri le immagini.",
                    first(&behind)
                )
            })
        }
        if !passed.is_empty() {
            x.captions.push(tr!("Un pixel di tracciamento è passato ({0}): si è riconosciuto solo dopo averlo caricato, quindi chi l'ha mandato può sapere che hai aperto il messaggio.", first(&passed)))
        }
        let choice = |id: &str, glyph: &str, label: String| Entry {
            id: format!("pixel/{id}"),
            glyph: glyph.into(),
            label,
            red: false,
        };
        if blocked && count > 0 {
            x.question = tr!("Lascia che sappia quando apri");
            x.choices.push(choice("once", "i_done", tr!("Solo per questo messaggio")));
            // A sender that fails the checks could be somebody else: no permission in their name.
            if let (Some(who), Some(domain), true) = (
                d["from"][0]["address"].as_str().filter(|w| !w.is_empty()),
                d["senderDomain"]["display"].as_str(),
                d["allowlistSkipped"].is_null(),
            ) {
                x.choices.push(choice("sender", "i_done", tr!("Sempre a {0}", who)));
                x.choices.push(choice("domain", "i_done", tr!("Sempre a tutto {0}", domain)));
            }
        }
        if let Some(who) = t.get("allowedBy").and_then(|v| v.as_str()) {
            x.choices.push(choice("block", "i_shield", tr!("Blocca di nuovo {0}", who)))
        }
        (!x.captions.is_empty() || !x.choices.is_empty()).then_some(x)
    }
}
/// "posta:word/command", only if the word is ours.
pub fn command<'a>(u: &'a str, word: &str) -> Option<&'a str> {
    u.strip_prefix("posta:")?.split_once('/').filter(|x| !word.is_empty() && x.0 == word).map(|x| x.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample() -> Header {
        let p = |who: &str| Person {
            who: who.into(),
            to: "a me".into(),
            preview: "<img src=x>".into(),
            initials: "AL".into(),
            ..Default::default()
        };
        Header {
            word: "w0".into(),
            subject: "</template><script>1</script>".into(),
            people: vec![p("Ada <b>"), p("Ida")],
            which: 1,
            zoom: 1.0,
            menu: vec![Entry {
                id: "archivia".into(),
                glyph: "i_archive".into(),
                label: "Archivia".into(),
                red: false,
            }],
            ..Default::default()
        }
    }
    #[test]
    fn nothing_escapes() {
        let h = sample().html();
        assert!(!h.contains("<script") && !h.contains("<img src=x>") && !h.contains("Ada <b>"));
        assert_eq!(h.matches("</template>").count(), 1);
        assert!(h.contains("href=\"posta:w0/show/0\"") && !h.contains("show/1") && h.contains("posta:w0/archivia"));
    }
    #[test]
    fn answers_have_a_name() {
        let mut h = sample();
        assert!(
            h.html().contains("<span>Rispondi</span>")
                && h.html().contains("<span>Inoltra</span>")
                && !h.html().contains("Rispondi a tutti")
        );
        h.to_all = true;
        assert!(h.html().contains("<span>Rispondi a tutti</span>"));
    }
    #[test]
    fn attachments_and_invoices() {
        use serde_json::json;
        let a = |position: usize, label: &str, invoice: bool| Attachment {
            position,
            label: label.into(),
            invoice,
            ..Default::default()
        };
        let mut h = sample();
        h.attachments = vec![a(2, "x.xml", true)];
        assert!(
            h.html().contains("posta:w0/file/2/fattura")
                && !h.html().contains("file/2/apri")
                && !h.html().contains("tutti")
        );
        h.attachments = vec![a(0, "x.pdf", true), a(1, "y.zip", false)];
        let t = h.html();
        assert!(
            t.contains("file/0/apri")
                && t.contains("file/0/fattura")
                && t.contains("file/1/apri")
                && !t.contains("file/1/fattura")
                && t.contains("file/0/tutti")
                && !t.contains("class=\"x\"")
        );
        h.invoice = Some((
            0,
            json!({
                "warning": "w",
                "invoices": [
                    {
                        "title": "<script>7",
                        "total": "10",
                        "signed": true,
                        "sections": [{"title": "Totali", "rows": [{"label": "<b>IVA", "value": "2", "note": "su 8"}]}],
                    },
                ],
            }),
        ));
        let t = h.html();
        assert!(
            t.contains("class=\"x\"")
                && !t.contains("<script")
                && !t.contains("<b>IVA")
                && t.contains("su 8")
                && t.matches("fattura/chiudi").count() == 2
        );
    }
    #[test]
    fn addresses_behind_the_names() {
        let mut h = sample();
        assert!(!h.html().contains("class=\"z\""));
        h.addresses = vec![
            ("Da".into(), vec![("Ida <i>".into(), "ida@example.org".into())]),
            ("A".into(), vec![]),
            ("Cc".into(), vec![("".into(), "bo@example.org".into())]),
        ];
        let t = h.html();
        assert_eq!(t.matches("<details class=\"z\">").count(), 1, "only for the open message");
        assert!(
            t.contains("<b>Ida &lt;i&gt;</b> <span>ida@example.org</span>")
                && t.contains("(nascosti)")
                && t.contains("w0/indirizzo/0")
                && t.contains("w0/indirizzo/1")
                && !t.contains("indirizzo/2")
        );
    }
    #[test]
    fn a_hidden_list_can_come_back() {
        assert!(!sample().inner().contains("/colonne\""), "side by side, the button is only over the list");
        let h = Header { list_hidden: true, ..sample() }.inner();
        assert!(h.contains("posta:w0/colonne\"") && h.contains("Mostra l"));
        assert!(glyph("i_columns2").contains("<svg") && glyph("i_columns3").contains("<svg"));
    }
    #[test]
    fn only_long_ones_are_summed_up() {
        assert!(
            !sample().inner().contains("/riassunto\"")
                && Header { long: true, ..sample() }.inner().contains("posta:w0/riassunto\"")
        )
    }
    #[test]
    fn menus_open_without_scripts() {
        let h = sample().html();
        assert_eq!(h.matches("<details class=\"p\">").count(), 1);
        assert!(h.contains("<summary class=\"i\"") && !h.contains("focus-within") && h.contains(&sample().inner()));
    }
    #[test]
    fn pixel_only_if_there() {
        let mut h = sample();
        assert!(!h.html().contains("class=\"i px\""));
        h.pixel = Some(Pixel {
            captions: vec!["Mailchimp".into()],
            question: "?".into(),
            choices: vec![Entry { id: "pixel/once".into(), ..Default::default() }],
        });
        let t = h.html();
        assert!(t.contains("class=\"i px\"") && t.contains("Mailchimp") && t.contains("posta:w0/pixel/once"));
    }
    #[test]
    fn the_shield_is_always_there() {
        let mut h = sample();
        h.shield = Some(("i_shield", "Non ho trovato niente di sospetto".into(), Color::from_rgb_u8(1, 2, 3)));
        let t = h.html();
        assert_eq!(t.matches("posta:w0/controlla").count(), 1, "one, on the open message, without a pixel too");
        assert!(
            t.contains("color:rgba(1,2,3,1.000)") && t.contains("title=\"Non ho trovato") && !t.contains("w0/sfondo")
        );
        h.backdrop = Some(("i_sun", "Messaggio su sfondo bianco".into()));
        assert_eq!(h.html().matches("posta:w0/sfondo").count(), 1);
    }
    #[test]
    fn who_may_know() {
        use serde_json::json;
        let ids = |v: serde_json::Value| {
            Pixel::of(&v).map(|p| p.choices.iter().map(|c| c.id[6..].to_string()).collect::<Vec<_>>().join(" "))
        };
        let from = json!([{"address": "a@b.example"}]);
        assert_eq!(ids(json!({})), None);
        assert_eq!(ids(json!({"trackers": null})), None);
        assert_eq!(
            ids(json!({"trackers": {"count": 0, "names": [], "blocked": true, "passed": [], "allowedBy": null}})),
            None
        );
        let t = json!({"count": 1, "names": ["Mailchimp"], "blocked": true, "passed": [], "allowedBy": null});
        assert_eq!(
            ids(json!({"trackers": t, "from": from, "senderDomain": {"display": "b.example"}})).as_deref(),
            Some("once sender domain")
        );
        assert_eq!(
            ids(json!({
                "trackers": t,
                "from": from,
                "senderDomain": {"display": "b.example"},
                "allowlistSkipped": "dmarc",
            }))
            .as_deref(),
            Some("once")
        );
        assert_eq!(
            ids(json!({"trackers": {"count": 1, "names": ["X"], "blocked": false, "allowedBy": "b.example"}}))
                .as_deref(),
            Some("block")
        );
        assert_eq!(
            ids(json!({"trackers": {"count": 0, "names": [], "blocked": true, "passed": ["X"]}})).as_deref(),
            Some("")
        );
    }
    #[test]
    fn long_ones_fold() {
        let mut h = sample();
        h.people = vec![h.people[0].clone(); 9];
        assert!(h.html().contains("<details class=\"o\"><summary>Altri 6 "));
    }
    #[test]
    fn only_our_word() {
        assert_eq!(command("posta:w0/note/spam/1", "w0"), Some("note/spam/1"));
        for u in ["posta:altra/elimina", "posta:elimina", "posta:/elimina", "https://example.com/"] {
            assert_eq!(command(u, "w0"), None, "{u}")
        }
        assert_eq!(command("posta:/elimina", ""), None);
    }
}
