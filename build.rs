// Turns the .slint files into Rust code and puts the translations into the program.

include!("build_windows.rs");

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
        Ok("windows") => describe_program(),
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

/// Its icons (Explorer, taskbar), name and version.
fn describe_program() {
    println!("cargo:rerun-if-changed=build_windows.rs");
    println!("cargo:rerun-if-changed=ui/icons");
    let icons = std::fs::read_to_string("ui/icons/exoimagebrowser.rc").expect("the icons");
    if let Some(object) = describe_for_windows("exoimagebrowser", "ExoImageBrowser", (&icons, "ui/icons"), false) {
        println!("cargo:rustc-link-arg-bins={}", object.display());
    }
}
