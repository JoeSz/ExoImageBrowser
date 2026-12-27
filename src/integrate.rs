// Optional: the menu entry of the program, for this user only (the program itself stays portable, nothing is installed). The
// same way as in ExoImageViewer (src/integrate.rs there):
// - Linux: a .desktop file and the icon in ~/.local/share: the start menu, "Open with" for folders, and on Wayland the
//   picture in the task bar.
// - Windows: a Start menu shortcut and a line in the menu of folders, in HKEY_CURRENT_USER (no administrator rights).
// Removing it deletes exactly these entries again.

// The Linux file functions are also compiled (and tested) elsewhere, but only used on Linux.
#![cfg_attr(not(target_os = "linux"), allow(dead_code))]

use std::fs;
use std::io;
use std::path::{Path, PathBuf};

const DESKTOP_FILE: &str = "applications/exoimagebrowser.desktop";
const ICONS: &str = "icons/hicolor/scalable/apps";
/// In the order of the settings. Each has a name of its own: the desktops keep pictures in memory by their name.
const PICTURES: [(&str, &[u8]); 5] = [
    ("exoimagebrowser", include_bytes!("../ui/icons/exoimagebrowser.svg")),
    ("exoimagebrowser-cards", include_bytes!("../ui/icons/program-cards.svg")),
    ("exoimagebrowser-folder", include_bytes!("../ui/icons/program-folder.svg")),
    ("exoimagebrowser-pile", include_bytes!("../ui/icons/program-pile.svg")),
    ("exoimagebrowser-tree", include_bytes!("../ui/icons/program-tree.svg")),
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum State {
    Missing,
    /// There for this program file.
    There,
    /// There, but for a program file at another place (moved, or another copy).
    Elsewhere(PathBuf),
}

/// The file that starts this program: normally itself. An AppImage unpacks the program into a folder that is gone when it
/// ends, there it is the AppImage file (its start part tells it in APPIMAGE and APPDIR).
pub fn program_file() -> PathBuf {
    let set = |name: &str| std::env::var_os(name).map(PathBuf::from).filter(|path| path.is_absolute());
    file_of(running_file(), set("APPIMAGE"), set("APPDIR"))
}

fn file_of(running: PathBuf, image: Option<PathBuf>, folder: Option<PathBuf>) -> PathBuf {
    match (image, folder) {
        // Both are also there in programs that were started by another AppImage.
        (Some(image), Some(folder)) if running.starts_with(&folder) => image,
        _ => running,
    }
}

/// The file of this process, also inside of an AppImage.
pub fn running_file() -> PathBuf {
    replaced(std::env::current_exe().unwrap_or_default())
}

/// Linux: after an update of the running program the system calls its file "… (deleted)"; the new one has the name.
fn replaced(exe: PathBuf) -> PathBuf {
    let new = exe.to_str().and_then(|exe| exe.strip_suffix(" (deleted)")).map(PathBuf::from);
    match new {
        Some(new) if !exe.exists() && new.is_file() => new,
        _ => exe,
    }
}

/// Linux and Windows. (A Mac shows every program that lies in its folder for programs.)
pub fn available() -> bool {
    cfg!(any(target_os = "linux", windows))
}

/// `~/.local/share`; None without a home folder.
fn data_home() -> Option<PathBuf> {
    let set = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from).filter(|path| path.is_absolute());
    set.or_else(|| Some(std::env::home_dir()?.join(".local/share")))
}

fn needed_home() -> io::Result<PathBuf> {
    data_home().ok_or_else(|| io::Error::other("no home folder"))
}

/// Whether there is an entry for this program file.
pub fn state(exe: &Path) -> State {
    #[cfg(windows)]
    return windows_impl::state(exe);
    #[cfg(not(windows))]
    data_home().map_or(State::Missing, |home| state_in(&home, exe))
}

/// Makes the entry for `exe`, or changes the one that is there. `icon`: the picture chosen in the settings; `label`: for the
/// menu of folders on Windows.
pub fn install(exe: &Path, icon: i32, label: &str) -> io::Result<()> {
    #[cfg(windows)]
    return windows_impl::install(exe, icon, label);
    #[cfg(not(windows))]
    {
        let _ = label;
        let home = needed_home()?;
        let before = folder_program();
        install_in(&home, exe, icon)?;
        // Folders go on opening with the file manager: this is only one more to choose from.
        let own = DESKTOP_FILE.rsplit('/').next();
        if let Some(before) = before.filter(|before| Some(before.as_str()) != own) {
            if folder_program().as_deref() == own {
                let _ = xdg_mime(&["default", &before, "inode/directory"]);
            }
        }
        Ok(())
    }
}

/// Takes the entry away (nothing there is fine).
pub fn remove() -> io::Result<()> {
    #[cfg(windows)]
    return windows_impl::remove();
    #[cfg(not(windows))]
    remove_in(&needed_home()?)
}

/// An AppImage has its version in its name: after an update the entry still names the old file. If it is for another
/// version in the same folder, it follows. (Not for a normal program: a second copy may be there on purpose.)
pub fn follow_update(icon: i32) {
    if let (Some(home), true) = (data_home(), cfg!(target_os = "linux")) {
        follow_update_in(&home, &program_file(), icon);
    }
}

fn follow_update_in(data_home: &Path, exe: &Path, icon: i32) {
    let is_image = |path: &Path| {
        let name = crate::dirs::name_of(path).to_lowercase();
        name.starts_with("exoimagebrowser") && name.ends_with(".appimage")
    };
    if let State::Elsewhere(old) = state_in(data_home, exe) {
        if is_image(exe) && is_image(&old) && old.parent() == exe.parent() {
            let _ = install_in(data_home, exe, icon);
        }
    }
}

/// What opens folders now ("org.kde.dolphin.desktop").
#[cfg(not(windows))]
fn folder_program() -> Option<String> {
    xdg_mime(&["query", "default", "inode/directory"]).filter(|name| !name.is_empty())
}

#[cfg(not(windows))]
fn xdg_mime(args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("xdg-mime").args(args).stderr(std::process::Stdio::null()).output();
    Some(String::from_utf8_lossy(&out.ok()?.stdout).trim().to_string())
}

fn state_in(data_home: &Path, exe: &Path) -> State {
    let Ok(text) = fs::read_to_string(data_home.join(DESKTOP_FILE)) else { return State::Missing };
    let known = text.lines().find_map(|line| line.strip_prefix("TryExec="));
    match known.map(|path| PathBuf::from(path.trim().replace("\\\\", "\\"))) {
        Some(path) if path == exe => State::There,
        other => State::Elsewhere(other.unwrap_or_default()),
    }
}

fn install_in(data_home: &Path, exe: &Path, icon: i32) -> io::Result<()> {
    let (name, picture) = PICTURES[(icon.max(0) as usize).min(PICTURES.len() - 1)];
    let (desktop, icons) = (data_home.join(DESKTOP_FILE), data_home.join(ICONS));
    fs::create_dir_all(&icons)?;
    fs::create_dir_all(desktop.parent().unwrap_or(data_home))?;
    fs::write(icons.join(format!("{name}.svg")), picture)?;
    fs::write(&desktop, desktop_entry(exe, name))?;
    // (The one that was chosen before.)
    for (other, _) in PICTURES.iter().filter(|(other, _)| *other != name) {
        gone(&icons.join(format!("{other}.svg")))?;
    }
    refresh_menus(data_home);
    Ok(())
}

fn remove_in(data_home: &Path) -> io::Result<()> {
    gone(&data_home.join(DESKTOP_FILE))?;
    for (name, _) in PICTURES {
        gone(&data_home.join(ICONS).join(format!("{name}.svg")))?;
    }
    refresh_menus(data_home);
    Ok(())
}

fn gone(file: &Path) -> io::Result<()> {
    match fs::remove_file(file) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// (The same as in tools/make-appimage.sh, but for its place and the picture.)
fn desktop_entry(exe: &Path, icon: &str) -> String {
    let exe = exe.display().to_string();
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name=ExoImageBrowser\n\
         GenericName=Image Browser\n\
         GenericName[de]=Bildverwaltung\n\
         GenericName[hu]=Képböngésző\n\
         Comment=Look through, sort and tidy up pictures\n\
         Comment[de]=Bilder ansehen, sortieren und aufräumen\n\
         Comment[hu]=Képek átnézése, válogatása és rendezése\n\
         TryExec={}\n\
         Exec={} %f\n\
         Icon={icon}\n\
         Terminal=false\n\
         StartupWMClass=exoimagebrowser\n\
         Categories=Graphics;Viewer;Photography;\n\
         MimeType=inode/directory;\n",
        exe.replace('\\', "\\\\"),
        quote(&exe),
    )
}

/// Desktop entry quoting for Exec (TryExec is a plain string): paths with spaces or special characters go into double quotes.
fn quote(text: &str) -> String {
    if text.chars().all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c)) {
        return text.to_string();
    }
    let escaped: String = text
        .chars()
        .flat_map(|c| match c {
            '"' | '`' | '$' | '\\' => vec!['\\', '\\', c],
            _ => vec![c],
        })
        .collect();
    format!("\"{escaped}\"")
}

/// Tells the menus about the change (best effort: the tools may be missing, the files still work).
fn refresh_menus(data_home: &Path) {
    let _ = std::process::Command::new("update-desktop-database")
        .arg(data_home.join("applications"))
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .status();
}

#[cfg(windows)]
mod windows_impl {
    use super::State;
    use std::io;
    use std::path::{Path, PathBuf};
    use windows_sys::Win32::System::Registry::{
        RegCloseKey, RegCreateKeyExW, RegDeleteTreeW, RegGetValueW, RegSetValueExW, HKEY, HKEY_CURRENT_USER,
        KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    };

    /// The line in the menu of folders.
    const LINE: &str = "Directory\\shell\\ExoImageBrowser";

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(std::iter::once(0)).collect()
    }

    /// Sets a string value (`name` None = the default value) in HKCU\Software\Classes\`key`.
    fn set(key: &str, name: Option<&str>, value: &str) -> io::Result<()> {
        set_user_value(&format!("Software\\Classes\\{key}"), name, value)
    }

    /// Sets a string value (`name` None = the default value) in HKCU\`key_path` (created if missing).
    fn set_user_value(key_path: &str, name: Option<&str>, value: &str) -> io::Result<()> {
        let path = wide(key_path);
        let name = name.map(wide);
        let data = wide(value);
        // SAFETY: valid zero-terminated UTF-16 strings, out-parameter on the stack, key closed after use.
        unsafe {
            let mut hkey: HKEY = std::ptr::null_mut();
            let err = RegCreateKeyExW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                0,
                std::ptr::null(),
                REG_OPTION_NON_VOLATILE,
                KEY_WRITE,
                std::ptr::null(),
                &mut hkey,
                std::ptr::null_mut(),
            );
            if err != 0 {
                return Err(io::Error::from_raw_os_error(err as i32));
            }
            let err = RegSetValueExW(
                hkey,
                name.as_ref().map_or(std::ptr::null(), |n| n.as_ptr()),
                0,
                REG_SZ,
                data.as_ptr().cast(),
                (data.len() * 2) as u32,
            );
            RegCloseKey(hkey);
            if err != 0 {
                return Err(io::Error::from_raw_os_error(err as i32));
            }
        }
        Ok(())
    }

    /// The default value of HKCU\Software\Classes\`key`.
    fn get(key: &str) -> Option<String> {
        let path = wide(&format!("Software\\Classes\\{key}"));
        let mut buffer = vec![0u16; 2048];
        let mut size = (buffer.len() * 2) as u32;
        // SAFETY: the buffer is as large as `size` says.
        let err = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                path.as_ptr(),
                std::ptr::null(),
                RRF_RT_REG_SZ,
                std::ptr::null_mut(),
                buffer.as_mut_ptr().cast(),
                &mut size,
            )
        };
        if err != 0 {
            return None;
        }
        let len = (size as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&buffer[..len.min(buffer.len())]))
    }

    fn start_menu_link() -> Option<PathBuf> {
        let place = "Microsoft\\Windows\\Start Menu\\Programs\\ExoImageBrowser.lnk";
        Some(PathBuf::from(std::env::var_os("APPDATA")?).join(place))
    }

    /// Explorer reads the associations again.
    fn notify_explorer() {
        use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};
        // SAFETY: documented call with null items for SHCNE_ASSOCCHANGED.
        unsafe {
            SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, std::ptr::null(), std::ptr::null())
        };
    }

    pub fn state(exe: &Path) -> State {
        let Some(command) = get(&format!("{LINE}\\command")) else { return State::Missing };
        // "C:\path\exoimagebrowser.exe" "%1"
        let path = command.trim_start_matches('"').split('"').next().unwrap_or_default();
        if Path::new(path) == exe {
            State::There
        } else {
            State::Elsewhere(PathBuf::from(path))
        }
    }

    pub fn install(exe: &Path, icon: i32, label: &str) -> io::Result<()> {
        // (The five pictures lie in the program in the order of the settings: ui/icons/exoimagebrowser.rc.)
        let icon = icon.clamp(0, 4);
        set(LINE, None, label)?;
        set(LINE, Some("Icon"), &format!("\"{}\",{icon}", exe.display()))?;
        set(&format!("{LINE}\\command"), None, &format!("\"{}\" \"%1\"", exe.display()))?;
        if let Some(link) = start_menu_link() {
            create_shortcut(exe, icon, &link)?;
        }
        notify_explorer();
        Ok(())
    }

    pub fn remove() -> io::Result<()> {
        let path = wide(&format!("Software\\Classes\\{LINE}"));
        // SAFETY: a valid text with a zero at its end; a missing key is just an error code.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, path.as_ptr()) };
        if let Some(link) = start_menu_link() {
            super::gone(&link)?;
        }
        notify_explorer();
        Ok(())
    }

    /// A .lnk file through the shell's own COM object (the format is not meant to be written by hand).
    fn create_shortcut(exe: &Path, icon: i32, link: &Path) -> io::Result<()> {
        use windows::core::{Interface, HSTRING};
        use windows::Win32::System::Com::{
            CoCreateInstance, CoInitializeEx, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED,
        };
        use windows::Win32::UI::Shell::{IShellLinkW, ShellLink};
        let err = |e: windows::core::Error| io::Error::other(e.to_string());
        // SAFETY: COM calls on interfaces created right here; the UI thread may already have COM initialised,
        // then CoInitializeEx only reports that.
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let shell_link: IShellLinkW =
                CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER).map_err(err)?;
            shell_link.SetPath(&HSTRING::from(exe)).map_err(err)?;
            shell_link.SetIconLocation(&HSTRING::from(exe), icon).map_err(err)?;
            shell_link.SetDescription(&HSTRING::from("ExoImageBrowser")).map_err(err)?;
            if let Some(dir) = exe.parent() {
                shell_link.SetWorkingDirectory(&HSTRING::from(dir)).map_err(err)?;
            }
            let file: IPersistFile = shell_link.cast().map_err(err)?;
            if let Some(dir) = link.parent() {
                std::fs::create_dir_all(dir)?;
            }
            file.Save(&HSTRING::from(link), true).map_err(err)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn the_entry_comes_changes_and_goes() {
        let home = Temp::new();
        let there = |exe: &Path| state_in(home.root(), exe);
        let exe = PathBuf::from("/opt/Exo Browser/exoimagebrowser");
        assert_eq!(there(&exe), State::Missing);
        install_in(home.root(), &exe, 0).unwrap();
        assert_eq!(there(&exe), State::There);
        let text = || fs::read_to_string(home.path(DESKTOP_FILE)).unwrap();
        assert!(text().contains("\nExec=\"/opt/Exo Browser/exoimagebrowser\" %f\n"), "{}", text());
        // Another picture: the old one goes.
        install_in(home.root(), &exe, 3).unwrap();
        let icons =
            || fs::read_dir(home.path(ICONS)).unwrap().map(|f| f.unwrap().file_name()).collect::<Vec<_>>();
        assert!(text().contains("\nIcon=exoimagebrowser-pile\n"));
        assert_eq!(icons(), ["exoimagebrowser-pile.svg"]);

        // A new version of an AppImage takes the entry over; another program, folder or no entry: not.
        let moved = PathBuf::from("/home/user/bin/exoimagebrowser");
        follow_update_in(home.root(), &moved, 0);
        assert_eq!(there(&moved), State::Elsewhere(exe.clone()));
        let image = |folder: &str, version: &str| {
            Path::new(folder).join(format!("exoimagebrowser-{version}-linux-x86_64.AppImage"))
        };
        let (old, new) =
            (image("/home/user/Applications", "0.15.0"), image("/home/user/Applications", "0.16.0"));
        install_in(home.root(), &old, 0).unwrap();
        follow_update_in(home.root(), &image("/tmp", "0.16.0"), 0);
        assert_eq!(there(&old), State::There);
        follow_update_in(home.root(), &new, 0);
        assert_eq!(there(&new), State::There);

        remove_in(home.root()).unwrap();
        follow_update_in(home.root(), &new, 0);
        assert!(there(&exe) == State::Missing && icons().is_empty());
        remove_in(home.root()).unwrap();
    }

    #[test]
    fn signs_in_the_path_are_no_commands() {
        assert_eq!(quote("/usr/bin/exo-1.0_x"), "/usr/bin/exo-1.0_x");
        assert_eq!(quote("/a b/c\"d$e"), "\"/a b/c\\\\\"d\\\\$e\"");
    }

    #[test]
    fn in_an_appimage_the_program_is_its_file() {
        let path = |text: &str| PathBuf::from(text);
        let image = || Some(path("/apps/b.AppImage"));
        let inside = path("/tmp/.mount_b/usr/bin/exoimagebrowser");
        assert_eq!(file_of(inside, image(), Some(path("/tmp/.mount_b"))), path("/apps/b.AppImage"));
        // Started by the AppImage of another program.
        assert_eq!(file_of(path("/opt/b"), image(), Some(path("/tmp/.mount_x"))), path("/opt/b"));
        assert_eq!(file_of(path("/opt/b"), None, None), path("/opt/b"));
    }
}
