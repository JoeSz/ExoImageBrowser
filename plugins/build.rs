//! For all plugins in this folder: on Windows the file says what it is.
include!("../build_windows.rs");

fn main() {
    println!("cargo:rerun-if-changed=../build.rs");
    println!("cargo:rerun-if-changed=../../build_windows.rs");
    println!("cargo:rerun-if-changed=plugin.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let library = std::fs::read_to_string("plugin.toml").unwrap_or_default().contains("type = \"library\"");
    let from_cargo = |name: &str| std::env::var(name).unwrap_or_default();
    let (name, about) = (from_cargo("CARGO_PKG_NAME"), from_cargo("CARGO_PKG_DESCRIPTION"));
    if let Some(object) = describe_for_windows(&name, &about, ("", "."), library) {
        println!("cargo:rustc-link-arg={}", object.display());
    }
}
