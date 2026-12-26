// Brings the window to the front when the viewer sends a picture.

use super::MainWindow;
use slint::ComponentHandle;

pub fn bring(ui: &MainWindow) {
    ui.window().set_minimized(false);
    #[cfg(target_os = "linux")]
    std::thread::spawn(kwin::activate);
    #[cfg(not(target_os = "linux"))]
    {
        use slint::winit_030::WinitWindowAccessor;
        ui.window().with_winit_window(|window| window.focus_window());
    }
}

/// On Wayland a program cannot put itself in front; on KDE the window manager does it, with a small script (the same way
/// as in the viewer). Elsewhere the window only comes back when it was minimised, as far as the desktop allows it.
#[cfg(target_os = "linux")]
mod kwin {
    use std::time::Duration;
    use zbus::blocking::Connection;

    const KWIN: Option<&str> = Some("org.kde.KWin");
    const SCRIPTING: Option<&str> = Some("org.kde.kwin.Scripting");

    pub fn activate() {
        // (No KDE: nothing to do.)
        let _ = run();
    }

    fn run() -> Option<()> {
        // Plasma 6 first, then Plasma 5.
        let script = format!(
            r#"for (const w of (workspace.windowList ? workspace.windowList() : workspace.clientList())) {{
    if (w.pid === {} && w.normalWindow && w.caption.indexOf("ExoImageBrowser") >= 0) {{
        w.minimized = false;
        if (workspace.windowList) workspace.activeWindow = w; else workspace.activeClient = w;
        break;
    }}
}}
"#,
            std::process::id()
        );
        let bus = Connection::session().ok()?;
        let there = bus.call_method(
            Some("org.freedesktop.DBus"),
            "/org/freedesktop/DBus",
            Some("org.freedesktop.DBus"),
            "NameHasOwner",
            &("org.kde.KWin",),
        );
        if !there.ok()?.body().deserialize::<bool>().ok()? {
            return None;
        }
        let name = format!("exoimagebrowser-{}", std::process::id());
        let folder = std::env::var_os("XDG_RUNTIME_DIR").map_or_else(std::env::temp_dir, Into::into);
        let file = folder.join(format!("{name}.js"));
        std::fs::write(&file, script).ok()?;
        let load = (file.display().to_string(), name.as_str());
        let loaded = bus.call_method(KWIN, "/Scripting", SCRIPTING, "loadScript", &load);
        let number = loaded.ok().and_then(|reply| reply.body().deserialize::<i32>().ok()).filter(|n| *n >= 0);
        if let Some(number) = number {
            let run = |path: String| {
                bus.call_method(KWIN, path.as_str(), Some("org.kde.kwin.Script"), "run", &()).is_ok()
            };
            let _ = run(format!("/Scripting/Script{number}")) || run(format!("/{number}"));
            // (It runs when KWin has time: unloading it at once could be too early.)
            std::thread::sleep(Duration::from_millis(200));
            let _ = bus.call_method(KWIN, "/Scripting", SCRIPTING, "unloadScript", &(name.as_str(),));
        }
        std::fs::remove_file(file).ok()
    }
}
