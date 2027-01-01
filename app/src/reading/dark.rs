//! Adapts a message with its own design to the dark theme, as webui/shared/darkMode.ts: light backgrounds become dark, dark text
//! becomes light, buttons and brands keep their hue. It only rewrites colours, so it can't add elements or addresses.
use regex::{Captures, Regex};
use std::{collections::HashMap, sync::LazyLock};

static NAMES: LazyLock<HashMap<&str, &str>> = LazyLock::new(|| {
    let v: Vec<&str> = TINTS.split(' ').collect();
    v.chunks(2).map(|c| (c[0], c[1])).collect()
});
const TINTS: &str = "aliceblue f0f8ff antiquewhite faebd7 aqua 00ffff aquamarine 7fffd4 azure f0ffff beige f5f5dc bisque ffe4c4 black 000000 blanchedalmond ffebcd blue 0000ff blueviolet 8a2be2 brown a52a2a burlywood deb887 cadetblue 5f9ea0 chartreuse 7fff00 chocolate d2691e coral ff7f50 cornflowerblue 6495ed cornsilk fff8dc crimson dc143c cyan 00ffff darkblue 00008b darkcyan 008b8b darkgoldenrod b8860b darkgray a9a9a9 darkgreen 006400 darkgrey a9a9a9 darkkhaki bdb76b darkmagenta 8b008b darkolivegreen 556b2f darkorange ff8c00 darkorchid 9932cc darkred 8b0000 darksalmon e9967a darkseagreen 8fbc8f darkslateblue 483d8b darkslategray 2f4f4f darkslategrey 2f4f4f darkturquoise 00ced1 darkviolet 9400d3 deeppink ff1493 deepskyblue 00bfff dimgray 696969 dimgrey 696969 dodgerblue 1e90ff firebrick b22222 floralwhite fffaf0 forestgreen 228b22 fuchsia ff00ff gainsboro dcdcdc ghostwhite f8f8ff gold ffd700 goldenrod daa520 gray 808080 green 008000 greenyellow adff2f grey 808080 honeydew f0fff0 hotpink ff69b4 indianred cd5c5c indigo 4b0082 ivory fffff0 khaki f0e68c lavender e6e6fa lavenderblush fff0f5 lawngreen 7cfc00 lemonchiffon fffacd lightblue add8e6 lightcoral f08080 lightcyan e0ffff lightgoldenrodyellow fafad2 lightgray d3d3d3 lightgreen 90ee90 lightgrey d3d3d3 lightpink ffb6c1 lightsalmon ffa07a lightseagreen 20b2aa lightskyblue 87cefa lightslategray 778899 lightslategrey 778899 lightsteelblue b0c4de lightyellow ffffe0 lime 00ff00 limegreen 32cd32 linen faf0e6 magenta ff00ff maroon 800000 mediumaquamarine 66cdaa mediumblue 0000cd mediumorchid ba55d3 mediumpurple 9370db mediumseagreen 3cb371 mediumslateblue 7b68ee mediumspringgreen 00fa9a mediumturquoise 48d1cc mediumvioletred c71585 midnightblue 191970 mintcream f5fffa mistyrose ffe4e1 moccasin ffe4b5 navajowhite ffdead navy 000080 oldlace fdf5e6 olive 808000 olivedrab 6b8e23 orange ffa500 orangered ff4500 orchid da70d6 palegoldenrod eee8aa palegreen 98fb98 paleturquoise afeeee palevioletred db7093 papayawhip ffefd5 peachpuff ffdab9 peru cd853f pink ffc0cb plum dda0dd powderblue b0e0e6 purple 800080 rebeccapurple 663399 red ff0000 rosybrown bc8f8f royalblue 4169e1 saddlebrown 8b4513 salmon fa8072 sandybrown f4a460 seagreen 2e8b57 seashell fff5ee sienna a0522d silver c0c0c0 skyblue 87ceeb slateblue 6a5acd slategray 708090 slategrey 708090 snow fffafa springgreen 00ff7f steelblue 4682b4 tan d2b48c teal 008080 thistle d8bfd8 tomato ff6347 turquoise 40e0d0 violet ee82ee wheat f5deb3 white ffffff whitesmoke f5f5f5 yellow ffff00 yellowgreen 9acd32";

type Rgba = [f64; 4];
#[derive(Clone, Copy, PartialEq)]
pub enum Use {
    Bottom,
    Text,
    Border,
}
/// Background and text of the theme: the message's white and black become these.
pub struct Tints {
    pub bottom: String,
    pub caption: String,
}

fn number(s: &str) -> Option<f64> {
    let s = s.trim_end_matches(|c: char| c == '%' || c.is_ascii_alphabetic());
    s.parse().ok().filter(|x: &f64| x.is_finite())
}
/// None if it isn't a colour or depends on context.
pub fn load(s: &str) -> Option<Rgba> {
    let t = s.trim().to_lowercase();
    if let Some(h) = t.strip_prefix('#').or_else(|| NAMES.get(t.as_str()).copied()) {
        if !h.bytes().all(|b| b.is_ascii_hexdigit()) || ![3, 4, 6, 8].contains(&h.len()) {
            return None;
        }
        let h: String = if h.len() < 6 { h.chars().flat_map(|c| [c, c]).collect() } else { h.into() };
        let n = |i: usize| h.get(i..i + 2).and_then(|x| u8::from_str_radix(x, 16).ok()).map(|x| x as f64 / 255.0);
        return Some([n(0)?, n(2)?, n(4)?, n(6).unwrap_or(1.0)]);
    }
    let (label, inner) = t.strip_suffix(')')?.split_once('(')?;
    let rgb = match label {
        "rgb" | "rgba" => true,
        "hsl" | "hsla" => false,
        _ => return None,
    };
    let v: Vec<&str> =
        inner.split(|c: char| c.is_whitespace() || c == ',' || c == '/').filter(|x| !x.is_empty()).collect();
    let n: Vec<f64> = v.iter().filter_map(|x| number(x)).collect();
    if n.len() != v.len() || !(3..=4).contains(&n.len()) {
        return None;
    }
    let part = |i: usize, scale: f64| (n[i] / if v[i].ends_with('%') { 100.0 } else { scale }).clamp(0.0, 1.0);
    let a = if n.len() == 4 { part(3, 1.0) } else { 1.0 };
    if rgb {
        return Some([part(0, 255.0), part(1, 255.0), part(2, 255.0), a]);
    }
    let (q, sat, l) = (n[0], (n[1] / 100.0).clamp(0.0, 1.0), (n[2] / 100.0).clamp(0.0, 1.0));
    let k = |i: f64| {
        let m = (i + q / 30.0).rem_euclid(12.0);
        l - sat * l.min(1.0 - l) * (m - 3.0).min(9.0 - m).min(1.0).max(-1.0)
    };
    Some([k(0.0), k(8.0), k(4.0), a])
}
// OKLab: here "light" means light to the eye, so yellow counts as light and blue as dark.
fn in_lab(c: Rgba) -> [f64; 3] {
    let f = |c: f64| if c <= 0.04045 { c / 12.92 } else { ((c + 0.055) / 1.055).powf(2.4) };
    let (r, g, b) = (f(c[0]), f(c[1]), f(c[2]));
    let l = (0.4122214708 * r + 0.5363325363 * g + 0.0514459929 * b).cbrt();
    let m = (0.2119034982 * r + 0.6806995451 * g + 0.1073969566 * b).cbrt();
    let s = (0.0883024619 * r + 0.2817188376 * g + 0.6299787005 * b).cbrt();
    [
        0.2104542553 * l + 0.793617785 * m - 0.0040720468 * s,
        1.9779984951 * l - 2.428592205 * m + 0.4505937099 * s,
        0.0259040371 * l + 0.7827717662 * m - 0.808675766 * s,
    ]
}
fn from_lab(l: f64, a: f64, b: f64, opacity: f64) -> String {
    let x = (l + 0.3963377774 * a + 0.2158037573 * b).powi(3);
    let y = (l - 0.1055613458 * a - 0.0638541728 * b).powi(3);
    let z = (l - 0.0894841775 * a - 1.291485548 * b).powi(3);
    let f = |c: f64| {
        let c = c.max(0.0);
        ((if c <= 0.0031308 { 12.92 * c } else { 1.055 * c.powf(1.0 / 2.4) - 0.055 }).clamp(0.0, 1.0) * 255.0).round()
            as u8
    };
    let (r, g, b) = (
        f(4.0767416621 * x - 3.3077115913 * y + 0.2309699292 * z),
        f(-1.2684380046 * x + 2.6097574011 * y - 0.3413193965 * z),
        f(-0.0041960863 * x - 0.7034186147 * y + 1.707614701 * z),
    );
    if opacity >= 1.0 {
        format!("#{r:02x}{g:02x}{b:02x}")
    } else {
        format!("rgba({r}, {g}, {b}, {})", (opacity * 1000.0).round() / 1000.0)
    }
}
pub fn darken(color: &str, usage: Use, t: &Tints) -> String {
    let Some(c) = load(color).filter(|c| c[3] != 0.0) else { return color.into() };
    let [l, a, b] = in_lab(c);
    let among = |origin: f64, until: f64, x: f64, y: f64| x + (l - origin) / (until - origin) * (y - x);
    if usage == Use::Text {
        if l >= 0.75 {
            return color.into();
        }
        let [tl, ta, tb] = in_lab(load(&t.caption).unwrap_or([0.91, 0.93, 0.96, 1.0]));
        // Black and greys take the theme's hue; colours stay themselves, only lighter.
        let grey = a.hypot(b) < 0.03;
        return from_lab(
            among(0.0, 0.75, tl, 0.75),
            if grey { ta } else { a * 0.8 },
            if grey { tb } else { b * 0.8 },
            c[3],
        );
    }
    let [fl, ago, fb] = in_lab(load(&t.bottom).unwrap_or([0.106, 0.125, 0.165, 1.0]));
    let grey = a.hypot(b) < 0.02;
    let (q, l2) = if usage == Use::Border {
        if l <= 0.5 && !grey {
            return color.into();
        }
        (0.6, if l <= 0.5 { 0.5 } else { among(0.5, 1.0, 0.5, fl + 0.12) })
    } else {
        if l <= 0.55 {
            return color.into();
        }
        (if l > 0.9 { 0.5 } else { 0.8 }, among(0.55, 1.0, 0.5, fl))
    };
    from_lab(l2, if grey { ago } else { a * q }, if grey { fb } else { b * q }, c[3])
}

static PROPERTY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(^|[;{\s])(color|-webkit-text-fill-color|background(?:-color|-image)?|border(?:-(?:top|right|bottom|left))?(?:-color)?|outline(?:-color)?|text-decoration(?:-color)?)(\s*:)([^;{}]+)").expect("proprietà")
});
/// Shops multiply product photos into their light box, to hide the white border, and undo it only in their own dark
/// rules, which are switched off here: on a dark background the photo would turn black.
static DARKENING_BLEND: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(^|[;{\s])(mix-blend-mode\s*:)\s*(?:multiply|darken|color-burn)\b").expect("fusione")
});
/// Whole words and hexadecimals; what is before and after is checked by hand (no look-around here).
static PIECES: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)#[0-9a-z_-]+|(?:rgb|hsl)a?\([^()]*\)|[\w.-]+\(?").expect("pezzi"));
static TICK: LazyLock<Regex> = LazyLock::new(|| Regex::new("\u{0}(\\d+)\u{0}").expect("segno"));

/// Sets the url(…) aside: there are no colours inside a picture, and it can weigh tens of MB.
fn without_addresses(css: &str) -> (String, Vec<&str>) {
    static START: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)url\(\s*").expect("url"));
    let (mut route, mut o, mut origin) = (vec![], String::new(), 0);
    while let Some(m) = START.find_at(css, origin) {
        let mut i = m.end();
        if let Some(q) = css[i..].chars().next().filter(|c| *c == '"' || *c == '\'') {
            match css[i + 1..].find(q) {
                Some(x) => i += 1 + x,
                None => break,
            }
        }
        let Some(f) = css[i..].find(')') else { break };
        o.push_str(&css[origin..m.start()]);
        o.push_str(&format!("\u{0}{}\u{0}", route.len()));
        origin = i + f + 1;
        route.push(&css[m.start()..origin]);
    }
    o.push_str(&css[origin..]);
    (o, route)
}
/// A style attribute or a whole sheet.
pub fn css(s: &str, t: &Tints) -> String {
    let clean = s.replace('\u{0}', "");
    let (body, route) = without_addresses(&clean);
    let r = PROPERTY.replace_all(&body, |c: &Captures| {
        let p = c[2].to_lowercase();
        let usage = if p.starts_with("background") {
            Use::Bottom
        } else if p.starts_with("border") || p.starts_with("outline") {
            Use::Border
        } else {
            Use::Text
        };
        // A background picture darkens with the background under it, or the lightened text would vanish.
        let backdrop =
            if usage == Use::Bottom && c[4].contains('\u{0}') { ";background-blend-mode:multiply" } else { "" };
        format!(
            "{}{}{}{}{backdrop}",
            &c[1],
            &c[2],
            &c[3],
            PIECES.replace_all(&c[4], |x: &Captures| darken(&x[0], usage, t))
        )
    });
    let r = DARKENING_BLEND.replace_all(&r, "${1}${2}normal");
    TICK.replace_all(&r, |c: &Captures| {
        c[1].parse::<usize>().ok().and_then(|n| route.get(n)).copied().unwrap_or("").to_string()
    })
    .into_owned()
}
/// Colours written in elements: style, bgcolor and font's color. It only goes forwards.
pub fn html(s: &str, t: &Tints) -> String {
    let b = s.as_bytes();
    let (mut o, mut origin, mut i) = (String::with_capacity(s.len() + s.len() / 8), 0, 0);
    while i + 1 < b.len() {
        if b[i] != b'<' || !b[i + 1].is_ascii_alphabetic() {
            i += 1;
            continue;
        }
        i += 2;
        while i < b.len() && b[i] != b'>' {
            if !b[i].is_ascii_whitespace() {
                i += 1;
                continue;
            }
            let n = i + 1;
            let mut f = n;
            while f < b.len() && !b[f].is_ascii_whitespace() && !b"<>\"=".contains(&b[f]) {
                f += 1
            }
            if f == n || !b[f..].starts_with(b"=\"") {
                i = f.max(i + 1);
                continue;
            }
            let v = f + 2;
            let Some(l) = s[v..].find('"') else {
                o.push_str(&s[origin..]);
                return o;
            };
            let (label, value) = (s[n..f].to_ascii_lowercase(), &s[v..v + l]);
            i = v + l + 1;
            let newer = match label.as_str() {
                "style" => css(value, t),
                "bgcolor" | "color" => {
                    // In old HTML the hash sign is often missing.
                    let x = value.trim();
                    let x = if x.len() == 6 && x.bytes().all(|b| b.is_ascii_hexdigit()) {
                        format!("#{x}")
                    } else {
                        value.into()
                    };
                    darken(&x, if label == "color" { Use::Text } else { Use::Bottom }, t)
                }
                _ => continue,
            };
            o.push_str(&s[origin..v]);
            o.push_str(&newer);
            origin = v + l;
        }
    }
    o.push_str(&s[origin..]);
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    fn t() -> Tints {
        Tints { bottom: "#1a1b1f".into(), caption: "#f3f4f8".into() }
    }
    #[test]
    fn colors() {
        assert_eq!(load("White"), Some([1.0; 4]));
        assert_eq!(load("rgba(255, 0, 0, 50%)"), Some([1.0, 0.0, 0.0, 0.5]));
        assert_eq!(load("#f00"), load("hsl(0, 100%, 50%)"));
        for x in ["inherit", "#12", "rgb(1,2)", "url(x)", ""] {
            assert!(load(x).is_none(), "{x}")
        }
    }
    #[test]
    fn white_and_black_become_the_theme_ones() {
        assert_eq!(darken("#ffffff", Use::Bottom, &t()), "#1a1b1f");
        assert_eq!(darken("black", Use::Text, &t()), "#f3f4f8");
        assert_eq!(
            (darken("#0a3d91", Use::Bottom, &t()), darken("transparent", Use::Bottom, &t())),
            ("#0a3d91".into(), "transparent".into())
        );
    }
    #[test]
    fn a_product_photo_does_not_blend_into_the_dark() {
        assert_eq!(
            html("<img style=\"width:90px;mix-blend-mode: multiply\">", &t()),
            "<img style=\"width:90px;mix-blend-mode:normal\">"
        );
        assert_eq!(
            css(".a{mix-blend-mode:multiply!important}.b{mix-blend-mode:screen}", &t()),
            ".a{mix-blend-mode:normal!important}.b{mix-blend-mode:screen}"
        );
    }
    #[test]
    fn only_the_colors() {
        let h = html(
            r##"<td bgcolor="FFFFFF" style="color:#000;background:url('data:x;color:#000') white" title="color:#000"><p>color:#000 "bgcolor"</p>"##,
            &t(),
        );
        assert_eq!(
            h,
            r##"<td bgcolor="#1a1b1f" style="color:#f3f4f8;background:url('data:x;color:#000') #1a1b1f;background-blend-mode:multiply" title="color:#000"><p>color:#000 "bgcolor"</p>"##
        );
        assert_eq!(css("a{border:1px solid white-ish;margin:0}", &t()), "a{border:1px solid white-ish;margin:0}");
        assert_eq!(html("<p style=\"color:#000", &t()), "<p style=\"color:#000");
        assert_eq!(html("è < 3 <b>ù</b>", &t()), "è < 3 <b>ù</b>");
    }
}
