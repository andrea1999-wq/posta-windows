use std::{fmt::Write, path::Path};
fn main() {
    // The icons go inside the program, each under its name.
    let mut s = String::from("pub fn svg(n: &str) -> Option<&'static [u8]> { Some(match n {\n");
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("ui/icons");
    let mut l: Vec<_> = std::fs::read_dir(&dir).expect("icone").map(|f| f.unwrap().path()).collect();
    l.sort();
    for f in l { writeln!(s, "{:?} => include_bytes!({:?}),", f.file_stem().unwrap().to_str().unwrap(), f).unwrap() }
    s += "_ => return None }) }\n";
    std::fs::write(Path::new(&std::env::var("OUT_DIR").unwrap()).join("icone.rs"), s).unwrap();
    println!("cargo:rerun-if-changed=ui/icons");
    // Icon and name of the program, as Windows shows them.
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() { let mut r = winresource::WindowsResource::new(); r.set_icon("icons/icon.ico").set("ProductName", "Posta").set("FileDescription", "Posta").set("LegalCopyright", "AGPL-3.0"); r.compile().expect("risorse"); println!("cargo:rerun-if-changed=icons/icon.ico"); }
    // Without these the program doesn't look for updates (`src/update.rs`).
    for v in ["POSTA_AGG_REPO", "POSTA_AGG_FIRMA"] { println!("cargo:rerun-if-env-changed={v}") }
    slint_build::compile("ui/mail.slint").expect("interfaccia");
}
