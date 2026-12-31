use std::{fmt::Write as _, io::Write as _, path::Path};
fn main() {
    // The icons go inside the program, each under its name.
    let mut s = String::from("pub fn svg(n: &str) -> Option<&'static [u8]> { Some(match n {\n");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/icons");
    let mut l: Vec<_> = std::fs::read_dir(&dir).expect("icone").map(|f| f.unwrap().path()).collect();
    l.sort();
    for f in l {
        writeln!(s, "{:?} => include_bytes!({:?}),", f.file_stem().unwrap().to_str().unwrap(), f).unwrap()
    }
    s += "_ => return None }) }\n";
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("icone.rs"), s).unwrap();
    println!("cargo:rerun-if-changed=ui/icons");
    // The PDF reader: each file packed, under its path.
    let (dir, out) = (Path::new(env!("CARGO_MANIFEST_DIR")).join("pdf"), std::env::var("OUT_DIR").unwrap());
    let mut s = String::from("fn packed(n: &str) -> Option<&'static [u8]> { Some(match n {\n");
    let (mut folders, mut l) = (vec![dir.clone()], vec![]);
    while let Some(d) = folders.pop() {
        for f in std::fs::read_dir(d).expect("pdf").map(|f| f.unwrap().path()) {
            if f.is_dir() { folders.push(f) } else { l.push(f) }
        }
    }
    l.sort();
    for (n, f) in l.iter().enumerate() {
        let to = Path::new(&out).join(format!("pdf{n}.gz"));
        let mut z = flate2::write::GzEncoder::new(std::fs::File::create(&to).unwrap(), flate2::Compression::best());
        z.write_all(&std::fs::read(f).unwrap()).unwrap();
        z.finish().unwrap();
        writeln!(
            s,
            "{:?} => include_bytes!({:?}),",
            f.strip_prefix(&dir).unwrap().to_str().unwrap().replace('\\', "/"),
            to
        )
        .unwrap()
    }
    s += "_ => return None }) }\n";
    std::fs::write(Path::new(&out).join("pdf.rs"), s).unwrap();
    println!("cargo:rerun-if-changed=pdf");
    // Icon and name of the program, as Windows shows them.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut r = winresource::WindowsResource::new();
        r.set_icon("icons/icon.ico")
            .set("ProductName", "Posta")
            .set("FileDescription", "Posta")
            .set("LegalCopyright", "AGPL-3.0");
        r.compile().expect("risorse");
        println!("cargo:rerun-if-changed=icons/icon.ico");
    }
    // Without these the program doesn't look for updates (`src/updates/update.rs`).
    for v in ["POSTA_UPDATE_REPO", "POSTA_UPDATE_SIGNATURE"] {
        println!("cargo:rerun-if-env-changed={v}")
    }
    slint_build::compile("ui/mail.slint").expect("interfaccia");
}
