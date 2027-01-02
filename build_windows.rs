// Used by build.rs and plugins/build.rs: what Windows shows in the properties of a file (name, version, license), its icons, and that it needs
// no special rights. windres makes an object file of it, which is linked into the program.

/// `about`: what it is; for the program itself this is its name in the task manager. `icons`: lines of the resource script, with the folder
/// in which their files lie. None: there is no windres, and that is no reason to fail the build.
fn describe_for_windows(name: &str, about: &str, icons: (&str, &str), library: bool) -> Option<std::path::PathBuf> {
    let from_cargo = |name: &str| std::env::var(name).unwrap_or_default();
    let version = from_cargo("CARGO_PKG_VERSION");
    let numbers = format!("{},0", version.replace('.', ","));
    let (icons, folder) = icons;
    let (kind, ending, manifest) =
        if library { ("0x2", "dll", "") } else { ("0x1", "exe", "1 24 \"app.manifest\"") };
    let text = format!(
        r#"{icons}
{manifest}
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
    let out = std::path::PathBuf::from(from_cargo("OUT_DIR"));
    let (script, object) = (out.join("about.rc"), out.join("about.o"));
    std::fs::write(out.join("app.manifest"), MANIFEST).expect("OUT_DIR");
    std::fs::write(&script, text).expect("OUT_DIR");
    // Cross-compiling from Linux: x86_64-w64-mingw32-windres; on Windows with MinGW: windres. WINDRES overrides.
    println!("cargo:rerun-if-env-changed=WINDRES");
    let usual = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| usual.into());
    let mut command = std::process::Command::new(&windres);
    command.args(["--input-format=rc", "--output-format=coff", "-I", folder, "-I"]).arg(&out);
    match command.arg(&script).arg("-o").arg(&object).status() {
        Ok(status) if status.success() => Some(object),
        _ => {
            println!("cargo:warning=windres ({windres}) not available: {name} gets no icon and no description");
            None
        }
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
