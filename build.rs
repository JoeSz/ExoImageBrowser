// Turns the .slint files into Rust code and puts the translations into the program.

fn main() {
    let config = slint_build::CompilerConfiguration::new()
        // The window draws its own look everywhere; from this style comes only the list of folders.
        .with_style("fluent".into())
        // The settings window that all Exo programs share: "@exo/settings.slint".
        .with_library_paths(exocommon_build::library())
        // Their menus, too, instead of those of the style.
        .with_include_paths(exocommon_build::menus())
        // lang/<language>/LC_MESSAGES/exoimagebrowser.po
        .with_bundled_translations("lang")
        .with_default_translation_context(slint_build::DefaultTranslationContext::None);
    slint_build::compile_with_config("ui/main.slint", config).expect("Slint UI build failed");

    match std::env::var("CARGO_CFG_TARGET_OS").as_deref() {
        Ok("windows") => embed_windows_icon(),
        // In an AppImage the libraries lie beside the program (tools/make-appimage.sh). DT_RPATH, not DT_RUNPATH: it also counts
        // for the libraries that those libraries need.
        Ok("linux") => {
            println!("cargo:rustc-link-arg-cdylib=-Wl,--disable-new-dtags,-rpath,$ORIGIN");
            // What Qt loads itself (its parts for Wayland and X11) only asks the program that was started, not the library above. Those of Debian
            // do not say themselves where their libraries are: without this they took the Qt of the system, and no window came.
            println!("cargo:rustc-link-arg-bins=-Wl,--disable-new-dtags,-rpath,$ORIGIN/../lib/exoimagebrowser");
        }
        _ => {}
    }
}

/// The program icon into the Windows exe (Explorer, taskbar), the same way as in the viewer: windres makes an object
/// file of the resource script, and it is linked into the program.
fn embed_windows_icon() {
    println!("cargo:rerun-if-changed=ui/icons/exoimagebrowser.rc");
    println!("cargo:rerun-if-changed=ui/icons");
    let out = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR")).join("icon.o");
    // Cross-compiling from Linux: x86_64-w64-mingw32-windres; on Windows with MinGW: windres. WINDRES overrides.
    let usual = if cfg!(windows) { "windres" } else { "x86_64-w64-mingw32-windres" };
    let windres = std::env::var("WINDRES").unwrap_or_else(|_| usual.into());
    let status = std::process::Command::new(&windres)
        .args(["--input-format=rc", "--output-format=coff", "-I", "ui/icons", "ui/icons/exoimagebrowser.rc", "-o"])
        .arg(&out)
        .status();
    match status {
        Ok(status) if status.success() => println!("cargo:rustc-link-arg-bins={}", out.display()),
        // No icon is no reason to fail the build.
        _ => println!("cargo:warning=windres ({windres}) not available: the exe gets no icon"),
    }
}
