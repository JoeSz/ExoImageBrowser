//! For all plugins in this folder: what Windows shows in the properties of the file (name, version, license), and that it needs no special
//! rights. The same way as the icon of the program (../build.rs): windres makes an object file, and it is linked into the plugin.

use std::path::Path;

fn main() {
    println!("cargo:rerun-if-changed=../build.rs");
    println!("cargo:rerun-if-changed=plugin.toml");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        describe();
    }
}

fn describe() {
    let from_cargo = |name: &str| std::env::var(name).unwrap_or_default();
    let (name, version) = (from_cargo("CARGO_PKG_NAME"), from_cargo("CARGO_PKG_VERSION"));
    let about = from_cargo("CARGO_PKG_DESCRIPTION");
    let numbers = format!("{},0", version.replace('.', ","));
    let library = std::fs::read_to_string("plugin.toml").unwrap_or_default().contains("type = \"library\"");
    let (kind, ending, manifest) =
        if library { ("0x2", "dll", "") } else { ("0x1", "exe", "1 24 \"app.manifest\"") };
    let text = format!(
        r#"{manifest}
1 VERSIONINFO
FILEVERSION {numbers}
PRODUCTVERSION {numbers}
FILEOS 0x40004
FILETYPE {kind}
BEGIN
  BLOCK "StringFileInfo"
  BEGIN
    BLOCK "040904B0"
    BEGIN
      VALUE "CompanyName", "ExoImageBrowser"
      VALUE "FileDescription", "{about}"
      VALUE "FileVersion", "{version}"
      VALUE "InternalName", "{name}"
      VALUE "LegalCopyright", "Free software, GPL-3.0-or-later"
      VALUE "OriginalFilename", "{name}.{ending}"
      VALUE "ProductName", "ExoImageBrowser"
      VALUE "ProductVersion", "{version}"
    END
  END
  BLOCK "VarFileInfo"
  BEGIN
    VALUE "Translation", 0x409, 1200
  END
END
"#
    );
    let out = from_cargo("OUT_DIR");
    let out = Path::new(&out);
    let (script, object) = (out.join("about.rc"), out.join("about.o"));
    std::fs::write(out.join("app.manifest"), MANIFEST).expect("OUT_DIR");
    std::fs::write(&script, text).expect("OUT_DIR");
    println!("cargo:rerun-if-env-changed=WINDRES");
    let usual = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| usual.into());
    let mut command = std::process::Command::new(&windres);
    command
        .args(["--input-format=rc", "--output-format=coff", "-I"])
        .arg(out)
        .arg(&script)
        .arg("-o")
        .arg(&object);
    match command.status() {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg={}", object.display()),
        // That is no reason to fail the build.
        _ => println!("cargo:warning=windres ({windres}) not available: the plugin gets no description"),
    }
}

const MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3"><security><requestedPrivileges>
    <requestedExecutionLevel level="asInvoker" uiAccess="false"/>
  </requestedPrivileges></security></trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1"><application>
    <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}"/>
  </application></compatibility>
</assembly>
"#;
