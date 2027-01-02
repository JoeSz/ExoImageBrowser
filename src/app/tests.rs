// The real window without a screen: the mouse and the keys go in, files and pictures come out.

use super::*;
use crate::ops::testing::{FolderBin, Temp};
use exocommon::{skin::Rgb, Event, Value};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, PhysicalSize, PlatformError};

struct NoScreen;

impl Platform for NoScreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(MinimalSoftwareWindow::new(RepaintBufferType::ReusedBuffer))
    }

    fn duration_since_start(&self) -> Duration {
        static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
        START.get_or_init(Instant::now).elapsed()
    }
}

struct Bench {
    dir: Temp,
    ui: MainWindow,
    app: Rc<App>,
}

/// Three folders: "from" with these pictures, "to" (empty) and "to/deep".
fn bench(pictures: usize) -> Bench {
    let dir = Temp::new();
    std::fs::create_dir_all(dir.path("to/deep")).unwrap();
    std::fs::create_dir_all(dir.path("from")).unwrap();
    for n in 0..pictures {
        let colour = image::Rgb([(n * 20) as u8, 90, 200]);
        image::RgbImage::from_pixel(30, 20, colour).save(dir.path(&format!("from/p{n}.png"))).unwrap();
    }
    let _ = slint::platform::set_platform(Box::new(NoScreen));
    let bench = window(dir);
    bench.app.set_picture_size(80.0);
    bench
}

fn window(dir: Temp) -> Bench {
    let ui = MainWindow::new().unwrap();
    let target = Target { folder: Some(dir.path("from")), picture: None };
    let bin = Arc::new(FolderBin(Temp::new()));
    let app = App::new(&ui, crate::keeps::in_one(&dir.path("data")), target, bin, None, Arc::new(|| {}));
    // (No test starts the one of this computer.)
    app.st.borrow_mut().settings.ollama_by_itself = false;
    app.drives_again(vec![dirs::Drive { path: dir.root().to_path_buf(), name: "disk".into() }]);
    for folder in app.st.borrow_mut().tree.reveal(&dir.path("from")) {
        work::read_folders(folder, app.tell.clone());
    }
    ui.window().set_size(PhysicalSize::new(1200, 800));
    ui.show().unwrap();
    ui.window().dispatch_event(WindowEvent::WindowActiveChanged(true));
    let bench = Bench { dir, ui, app };
    let count = std::fs::read_dir(bench.dir.path("from")).unwrap().count();
    bench.until("the folder is read", |b| {
        b.app.st.borrow().grid.files.len() == count && b.row("to").is_some()
    });
    bench
}

impl Bench {
    fn pump(&self) {
        slint::platform::update_timers_and_animations();
        self.app.take_news();
        // (Lays the window out, like painting it does.)
        let _ = self.ui.window().take_snapshot();
    }

    fn until(&self, what: &str, done: impl Fn(&Bench) -> bool) {
        let start = Instant::now();
        loop {
            self.pump();
            if done(self) {
                return;
            }
            let index = || self.app.st.borrow().index.clone();
            assert!(
                // (Passwords are slow on purpose, and the computers of GitHub are not fast.)
                start.elapsed() < Duration::from_secs(60),
                "never came: {what}; {:?} {:?}",
                index(),
                self.files()
            );
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn wait(&self, milliseconds: u64) {
        let start = Instant::now();
        while start.elapsed() < Duration::from_millis(milliseconds) {
            self.pump();
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    fn send(&self, event: WindowEvent) {
        self.ui.window().dispatch_event(event);
        self.pump();
    }

    fn go(&self, (x, y): (f32, f32)) {
        self.send(WindowEvent::PointerMoved { position: LogicalPosition::new(x, y) });
    }

    fn down(&self, (x, y): (f32, f32), button: PointerEventButton) {
        self.go((x, y));
        self.send(WindowEvent::PointerPressed { position: LogicalPosition::new(x, y), button });
    }

    fn up(&self, (x, y): (f32, f32), button: PointerEventButton) {
        self.send(WindowEvent::PointerReleased { position: LogicalPosition::new(x, y), button });
    }

    fn click(&self, at: (f32, f32), button: PointerEventButton) {
        self.down(at, button);
        self.up(at, button);
    }

    fn slowly(&self, from: (f32, f32), to: (f32, f32)) {
        for n in 1..=8 {
            let part = n as f32 / 8.0;
            self.go((from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part));
        }
    }

    fn press(&self, key: Key) {
        self.send(WindowEvent::KeyPressed { text: key.into() });
    }

    fn release(&self, key: Key) {
        self.send(WindowEvent::KeyReleased { text: key.into() });
    }

    fn key(&self, key: Key) {
        self.press(key);
        self.release(key);
    }

    /// Where the middle of a picture is in the window: found by asking the grid at which place it answers.
    fn tile(&self, i: usize) -> (f32, f32) {
        let tile = self.app.st.borrow().grid.arranged().tile(i).unwrap();
        let (left, top) = self.grid_origin();
        (left + tile.x + tile.width / 2.0, top + tile.y + tile.height / 2.0 - self.ui.get_top())
    }

    /// Rail, tree and the bar above the grid have fixed sizes (ui/main.slint).
    fn grid_origin(&self) -> (f32, f32) {
        let tree = if self.ui.get_show_tree() { 248.0 } else { 0.0 };
        // (In the window of the tests the bar of the pictures that are alike has two lines.)
        let bar = if self.ui.get_alike() > 0 { 83.0 } else { 0.0 };
        (9.0 + 40.0 + 9.0 + tree + 9.0, 48.0 + bar)
    }

    /// The middle of a row of the tree.
    fn row(&self, name: &str) -> Option<(f32, f32)> {
        let i = self.app.tree_rows.iter().position(|row| row.name == name)?;
        Some((200.0, 48.0 + 34.0 + 4.0 + i as f32 * 30.0 + 15.0))
    }

    fn selected(&self) -> Vec<usize> {
        self.app.st.borrow().grid.pick.selected().iter().copied().collect()
    }

    fn drag(&self, i: usize, to: (f32, f32)) {
        let from = self.tile(i);
        self.down(from, PointerEventButton::Left);
        self.slowly(from, to);
    }

    fn with(&self, held: Key, text: &str) {
        self.press(held);
        self.send(WindowEvent::KeyPressed { text: text.into() });
        self.send(WindowEvent::KeyReleased { text: text.into() });
        self.release(held);
    }

    fn files(&self) -> Vec<String> {
        self.dir.all().into_iter().filter(|f| !f.starts_with("data")).collect()
    }
}

const LEFT: PointerEventButton = PointerEventButton::Left;
const RIGHT: PointerEventButton = PointerEventButton::Right;

#[test]
fn right_drag_selects_what_it_crosses() {
    let b = bench(8);
    let (from, to) = (b.tile(0), b.tile(2));
    b.down(from, RIGHT);
    // In one jump: the one between is selected, too.
    b.go(to);
    b.up(to, RIGHT);
    assert_eq!(b.selected(), [0, 1, 2]);
    b.click(b.tile(1), RIGHT);
    assert_eq!(b.selected(), [0, 2]);
    b.click(b.tile(1), LEFT);
    assert_eq!(b.selected(), [1]);
    b.key(Key::Escape);
    assert_eq!(b.selected(), [0; 0]);
}

#[test]
fn a_rectangle_from_an_empty_place() {
    let b = bench(8);
    let (left, top) = b.grid_origin();
    let start = (left + 3.0, top + b.app.st.borrow().grid.arranged().height() + 60.0);
    b.down(start, LEFT);
    b.slowly(start, (b.tile(1).0, top + 20.0));
    let touched = b.selected();
    assert!(touched.starts_with(&[0, 1]) && !touched.contains(&2), "{touched:?}");
    b.key(Key::Escape);
    assert_eq!(b.selected(), [0; 0]);
    b.up(start, LEFT);
}

#[test]
fn a_long_right_press_is_the_menu_and_selects_nothing() {
    let b = bench(3);
    b.down(b.tile(1), RIGHT);
    assert_ne!(b.app.st.borrow().mouse, mouse::Mouse::None);
    // (The menu ends the press.)
    b.until("the menu", |b| b.app.st.borrow().mouse == mouse::Mouse::None);
    b.up(b.tile(1), RIGHT);
    assert_eq!(b.selected(), [0; 0]);
    assert_eq!(b.app.st.borrow().grid.pick.focus(), Some(1));
}

#[test]
fn dropped_on_the_tree_it_moves_and_undo_brings_it_back() {
    let b = bench(5);
    b.click(b.tile(1), RIGHT);
    b.click(b.tile(3), RIGHT);
    let to = b.row("to").unwrap();
    b.drag(3, to);
    assert_eq!(b.ui.global::<Drops>().get_target_name(), "to");
    b.up(to, LEFT);
    b.until("moved", |b| b.app.st.borrow().grid.files.len() == 3);
    assert_eq!(b.files(), ["from/p0.png", "from/p2.png", "from/p4.png", "to/p1.png", "to/p3.png"]);
    b.press(Key::Control);
    b.send(WindowEvent::KeyPressed { text: "z".into() });
    b.release(Key::Control);
    b.until("undone", |b| b.app.st.borrow().grid.files.len() == 5);
    assert_eq!(b.files().len(), 5);
    assert!(b.files().iter().all(|f| f.starts_with("from/")));
}

#[test]
fn with_ctrl_it_copies_and_only_what_was_grabbed() {
    let b = bench(4);
    // Something else is selected: a drag of an unselected one takes only that.
    b.click(b.tile(0), LEFT);
    b.press(Key::Control);
    let to = b.row("to").unwrap();
    b.drag(2, to);
    b.up(to, LEFT);
    b.release(Key::Control);
    b.until("copied", |b| b.files().contains(&"to/p2.png".to_string()));
    assert_eq!(b.files().len(), 5);
}

#[test]
fn escape_ends_a_drag_and_changes_nothing() {
    let b = bench(3);
    let to = b.row("to").unwrap();
    b.drag(0, to);
    b.key(Key::Escape);
    b.up(to, LEFT);
    b.wait(100);
    assert_eq!(b.files(), ["from/p0.png", "from/p1.png", "from/p2.png"]);
}

#[test]
fn a_closed_folder_opens_while_dragging() {
    let b = bench(3);
    assert!(b.row("deep").is_none());
    let to = b.row("to").unwrap();
    b.drag(0, to);
    b.until("opened", |b| b.row("deep").is_some());
    // (Below "to" there is a place for what is dragged: the rows after it are lower by one now.)
    let deep = b.row("deep").unwrap();
    let deep = (deep.0, deep.1 + 30.0);
    b.slowly(to, deep);
    b.up(deep, LEFT);
    b.until("moved", |b| b.files().contains(&"to/deep/p0.png".to_string()));
}

#[test]
fn delete_and_the_next_one_is_current() {
    let b = bench(4);
    b.click(b.tile(1), LEFT);
    b.key(Key::Delete);
    b.until("gone", |b| b.app.st.borrow().grid.files.len() == 3);
    let st = b.app.st.borrow();
    assert_eq!(st.grid.files[st.grid.pick.focus().unwrap()].name(), "p2.png");
}

#[test]
fn a_taken_name_is_asked_for_once_for_all() {
    let b = bench(3);
    for n in 0..3 {
        b.dir.file(&format!("to/p{n}.png"), b"another file");
    }
    b.key(Key::Home);
    // The button in the bar above: all, and once more none.
    b.app.act("all-or-none");
    assert_eq!(b.selected().len(), b.app.st.borrow().grid.files.len());
    b.app.act("all-or-none");
    assert!(b.selected().is_empty());
    b.app.act("all");
    let to = b.row("to").unwrap();
    b.drag(0, to);
    b.up(to, LEFT);
    b.until("asked", |b| b.ui.get_conflict_open());
    b.ui.invoke_conflict_answered(1, true);
    b.until("moved", |b| b.app.st.borrow().grid.files.is_empty());
    assert!(!b.ui.get_conflict_open());
    assert_eq!(b.files().len(), 6);
}

#[test]
fn another_program_adds_and_removes_pictures() {
    let b = bench(3);
    b.click(b.tile(2), LEFT);
    std::fs::copy(b.dir.path("from/p0.png"), b.dir.path("from/a new one.png")).unwrap();
    std::fs::remove_file(b.dir.path("from/p1.png")).unwrap();
    b.until("seen", |b| b.app.st.borrow().grid.files.first().is_some_and(|f| f.name() == "a new one.png"));
    b.until("both", |b| b.app.st.borrow().grid.files.len() == 3);
    // Still the same picture, at another place.
    assert_eq!(b.selected(), [2]);
    assert_eq!(b.app.st.borrow().grid.files[2].name(), "p2.png");
}

#[test]
fn hidden_panels_stay_hidden_after_a_restart() {
    let b = bench(1);
    b.ui.set_show_tree(false);
    // The sidebar was made wider with the mouse; its own button brings back the usual width.
    b.ui.set_info_size(333.0);
    b.ui.invoke_panels_changed();
    b.app.set_view(true);
    b.app.set_picture_size(60.0);
    let Bench { dir, ui, app } = b;
    drop((ui, app));
    let b = window(dir);
    assert!(!b.ui.get_show_tree() && b.ui.get_show_info());
    assert_eq!((b.ui.get_view(), b.ui.get_picture_size()), (2, 60.0));
    assert_eq!((b.ui.get_tree_size(), b.ui.get_info_size()), (0.0, 333.0));
    b.app.act("usual-widths");
    assert_eq!((b.ui.get_info_size(), b.app.st.borrow().settings.info_width), (0.0, 0.0));
}

#[test]
fn larger_letters_make_more_room() {
    let b = bench(2);
    let height = || b.app.st.borrow().grid.arranged().height();
    let (before, look) = (height(), b.ui.global::<Look>());
    assert_eq!((look.get_size(), look.get_small(), look.get_by()), (14.0, 12.0, 1.0));
    let change = |key: &str, value: Value| {
        let old = b.app.st.borrow().settings.clone();
        assert!(options::take(&mut b.app.st.borrow_mut().settings, key, &value));
        b.app.settings_changed(&old);
    };
    change("letters", Value::Number(21));
    assert_eq!((look.get_size(), look.get_by()), (21.0, 1.5));
    assert!((height() - before - (26.0 + grid::LINE) * 0.5).abs() < 0.1, "{before} {}", height());
    // Smaller letters leave the room as it is; and there is an end.
    change("letters", Value::Number(3));
    assert_eq!((look.get_size(), look.get_by(), height()), (10.0, 1.0, before));
    change("tray-look", Value::At(3));
    assert_eq!(b.app.st.borrow().settings.tray_look, "colour");
}

#[test]
fn with_the_icon_beside_the_clock_there_is_only_one_instance() {
    let b = bench(0);
    b.app.open_settings("general");
    let options = b.app.options().unwrap();
    let line = |key: &str| {
        options.exo.read(|all| all.line(key).map(|line| (line.value.is_on(), line.enabled)).unwrap())
    };
    // Nothing of it as long as nobody wants it: closing the window ends the program.
    assert_eq!((line("tray"), line("one_instance")), ((false, true), (false, true)));
    assert!(!b.app.st.borrow().settings.is_alone() && !b.app.goes_into_the_tray());
    options.exo.enter("tray", true);
    assert_eq!((line("tray"), line("one_instance")), ((true, true), (true, false)));
    // Without the icon it is again as it was chosen.
    options.exo.enter("tray", false);
    assert_eq!(line("one_instance"), (false, true));
    options.exo.enter("one_instance", true);
    let settings = Settings::load(&b.dir.path("data"));
    assert!(settings.one_instance && settings.is_alone() && !settings.tray);
}

#[test]
fn rename_takes_the_current_one_and_keeps_it_current() {
    let b = bench(3);
    b.click(b.tile(0), RIGHT);
    b.app.menu_at(Some(2), 0.0, 0.0);
    assert_eq!((b.selected(), b.ui.get_chosen_count()), (vec![0], 1));
    b.app.act("rename");
    assert_eq!((b.ui.get_prompt_value(), b.ui.get_prompt_select()), ("p2.png".into(), 2));
    b.ui.invoke_prompt_done("a.png".into());
    b.until("renamed", |b| b.app.st.borrow().grid.files[0].name() == "a.png");
    b.until("current", |b| b.app.st.borrow().grid.pick.focus() == Some(0));
    assert_eq!(b.files(), ["from/a.png", "from/p0.png", "from/p1.png"]);
}

#[test]
fn the_preview_goes_on_and_comes_back_to_the_picture() {
    let b = bench(3);
    b.click(b.tile(0), LEFT);
    b.key(Key::F3);
    assert!(b.ui.get_preview_open());
    b.key(Key::RightArrow);
    b.until("large", |b| b.ui.get_preview_ready());
    assert_eq!(b.ui.get_preview_name(), "p1.png");
    b.key(Key::Insert);
    assert_eq!(b.ui.get_preview_name(), "p2.png");
    b.key(Key::Escape);
    assert!(!b.ui.get_preview_open());
    assert_eq!(b.app.st.borrow().grid.pick.focus(), Some(2));
    assert_eq!(b.selected(), [0, 1]);
}

#[test]
fn light_and_dark_are_kept() {
    let b = bench(1);
    b.click((1102.0, 24.0), LEFT);
    assert!(!b.ui.global::<Look>().get_dark());
    assert_eq!(Settings::load(&b.dir.path("data")).colours, 1);
}

#[test]
fn f6_offers_the_favourites_and_the_last_ones() {
    let b = bench(4);
    b.app.folder_act("favourite", &b.dir.path("to"));
    b.click(b.tile(0), LEFT);
    b.key(Key::F6);
    assert!(b.ui.get_targets_open());
    let row = b.ui.get_targets().row_data(0).unwrap();
    assert_eq!((row.key.as_str(), row.name.as_str()), ("1", "to"));
    b.send(WindowEvent::KeyPressed { text: "1".into() });
    b.until("moved", |b| b.files().contains(&"to/p0.png".to_string()));
    b.until("read", |b| b.app.st.borrow().grid.files.len() == 3);
    // Without a favourite: the folder it was last.
    b.app.st.borrow_mut().settings.favourites[0] = None;
    b.key(Key::F5);
    assert_eq!(b.ui.get_targets().row_data(0).unwrap().name, "to");
    b.key(Key::Return);
    b.until("copied", |b| b.files().contains(&"to/p1.png".to_string()));
    assert!(b.files().contains(&"from/p1.png".to_string()));
}

#[test]
fn numbers_send_to_the_favourites_like_in_the_viewer() {
    let b = bench(3);
    b.app.st.borrow_mut().settings.favourites[1] = Some(b.dir.path("to"));
    b.click(b.tile(0), LEFT);
    b.with(Key::Control, "2");
    b.until("copied", |b| b.files().contains(&"to/p0.png".to_string()));
    b.click(b.tile(1), LEFT);
    b.with(Key::Alt, "2");
    b.until("moved", |b| b.files().contains(&"to/p1.png".to_string()));
    assert!(
        b.files().contains(&"from/p0.png".to_string()) && !b.files().contains(&"from/p1.png".to_string())
    );
    b.with(Key::Alt, "7");
    assert!(b.ui.get_toast().contains('7'));
}

#[test]
fn ollama_is_set_up_with_one_question() {
    use super::ollama::Wanted;
    use exoimage_core::setup::{download::STOPPED, ollama::OFFERS};
    use slint::Model;
    let b = bench(1);
    let folder = b.dir.path("programs/ollama");
    let window = b.ui.global::<Ollama>();
    window.invoke_ask();
    assert_eq!(window.get_state(), 2);
    window.invoke_folders_edited(folder.to_string_lossy().as_ref().into(), "".into());
    assert_eq!(b.app.st.borrow().settings.ollama_folder.as_ref(), Some(&folder));
    assert_eq!(b.app.st.borrow().settings.ollama_models, None);
    let models = b.dir.path("models");
    b.app.ollama_folder_chosen(true, &models);
    assert_eq!(window.get_models().as_str(), models.to_string_lossy());
    // More is loaded with the better model than with the smaller one, and the least without any.
    let sizes: Vec<i32> = window.get_download().iter().collect();
    assert!(sizes.len() == 3 && sizes[0] > sizes[1] && sizes[1] > sizes[2], "{sizes:?}");
    assert_eq!(window.get_translator_size(), 23);
    window.invoke_refuse();
    assert_ne!(window.get_state(), 2);

    // The work: how far it is, and what is used afterwards.
    let see = OFFERS[0].model;
    let (go, wait) = std::sync::mpsc::channel::<()>();
    b.app.ollama_works(move |report, _| {
        report(2, 1, 4);
        let _ = wait.recv();
        (vec![Wanted::Describes(see.into())], Err("the disk is full".into()))
    });
    b.until("a quarter", |_| window.get_state() == 3 && window.get_step() == 2 && window.get_share() == 0.25);
    go.send(()).unwrap();
    // The second model has failed, the first one is there.
    b.until("the end", |_| window.get_state() != 3);
    assert!(window.get_problem().contains("the disk is full"));
    assert_eq!(Settings::load(&b.dir.path("data")).describe_model, see);

    // Stopped by the user: nothing has gone wrong.
    b.app.ollama_works(|_, stop| {
        while !stop.load(std::sync::atomic::Ordering::Relaxed) {
            std::thread::sleep(Duration::from_millis(5));
        }
        (vec![], Err(STOPPED.into()))
    });
    window.invoke_halt();
    assert!(window.get_stopping());
    b.until("stopped", |_| window.get_state() != 3);
    assert_eq!(window.get_problem(), "");
    window.invoke_load_model("no name".into());
    assert!(window.get_problem().contains("no name") && window.get_state() != 3);
}

#[test]
fn many_pictures_in_one_program_are_a_question() {
    use slint::Model;
    let b = bench(12);
    let key = crate::programs::key(Path::new("a.png"));
    // (Nothing is there to be started: only who would be.)
    let program = |name: &str| crate::programs::named(name, &[]);
    b.click(b.tile(0), LEFT);
    b.app.programs_found(key, vec![program("/nobody/one"), program("/nobody/two")]);
    // (The menu gets them when it opens, never while it is open.)
    b.ui.invoke_menu_opens();
    let names: Vec<String> = b.ui.get_viewers().iter().map(|name| name.to_string()).collect();
    assert!(names == ["/nobody/one", "/nobody/two"] && b.ui.get_editors().row_count() == 0);
    // One picture: it is tried at once, and the window says that it did not work.
    b.app.open_with(1, false);
    assert!(b.ui.get_toast().contains("/nobody/two") && !b.ui.get_confirm_open());
    b.app.act("all");
    b.app.open_with(0, false);
    assert!(b.ui.get_confirm_open() && b.ui.get_confirm_title().contains("12"));
    b.app.confirmed(false);
    assert!(!b.ui.get_confirm_open());
    // The next question is another one.
    assert!(!b.app.many_answered(true));
}

#[test]
fn an_encrypted_picture_is_seen_with_its_password() {
    use crate::sealed::{self, tests::encrypted};
    let _alone = sealed::tests::ALONE.lock();
    sealed::forget();
    let dir = Temp::new();
    std::fs::create_dir_all(dir.path("from")).unwrap();
    std::fs::create_dir_all(dir.path("to/deep")).unwrap();
    let picture = |r: u8| {
        let mut png = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(40, 30, image::Rgb([r, 0, 0]))
            .write_to(&mut png, image::ImageFormat::Png)
            .unwrap();
        png.into_inner()
    };
    dir.file("from/a.png", &picture(10));
    dir.file("from/b.png.age", &encrypted(&picture(200), b"one"));
    dir.file("from/c.png.age", &encrypted(&picture(250), b"one"));
    let _ = slint::platform::set_platform(Box::new(NoScreen));
    let b = window(dir);
    let tile = |b: &Bench, i: i32| {
        use slint::Model;
        b.ui.get_tiles().iter().find(|tile| tile.index == i).unwrap()
    };
    b.until("locks", |b| (tile(b, 0).state, tile(b, 1).state, tile(b, 2).state) == (1, 4, 4));
    assert!(tile(&b, 1).sealed && !tile(&b, 0).sealed && tile(&b, 1).kind == "PNG");
    // Opening one asks for the password; a wrong one is said.
    b.click(b.tile(1), LEFT);
    b.app.act("open");
    assert!(b.ui.get_password_open() && b.ui.get_password_name() == "b.png.age");
    let type_it = |text: &str| {
        b.ui.set_password(text.into());
        b.ui.invoke_password_done();
        b.until("tried", |b| !b.ui.get_password_busy() || !b.ui.get_password_open());
    };
    type_it("two");
    assert!(b.ui.get_password_open() && !b.ui.get_password_problem().is_empty());
    type_it("one");
    assert!(!b.ui.get_password_open() && b.ui.get_password().is_empty());
    // It opens the other one, too, and both have their lock still.
    b.until("both", |b| (tile(b, 1).state, tile(b, 2).state) == (1, 1));
    assert!(tile(&b, 2).sealed && tile(&b, 2).pixels.contains("40"));
    // Stars are written into it like into every other one.
    let (first, second) = (b.dir.path("from/b.png.age"), b.dir.path("from/c.png.age"));
    let stars = |path: &std::path::Path| sealed::details(path).rating;
    b.app.rate(5);
    b.until("stars", |_| stars(&first) == 5);
    assert_eq!(stars(&second), 0);
    assert!(std::fs::read(&first).unwrap().starts_with(b"age-encryption.org/v1\n"));
    b.app.act("forget-passwords");
    b.until("locked again", |b| (tile(b, 0).state, tile(b, 1).state, tile(b, 2).state) == (1, 4, 4));
    assert!(!b.ui.get_has_passwords());
    // Now the password is asked for first.
    b.app.rate(3);
    assert!(b.ui.get_password_open() && b.ui.get_password_name() == "b.png.age");
}

#[test]
fn an_ollama_that_was_set_up_is_known_and_can_go() {
    let b = bench(1);
    let program = if cfg!(windows) {
        "ollama.exe"
    } else if cfg!(target_os = "macos") {
        "ollama"
    } else {
        "bin/ollama"
    };
    b.dir.file(&format!("set/app/{program}"), b"x");
    b.dir.file("set/set-up-by-exoimage.txt", b"x");
    let folder = b.dir.path("set");
    b.app.st.borrow_mut().settings.ollama_folder = Some(folder.clone());
    b.app.open_ollama();
    let window = b.ui.global::<Ollama>();
    assert!(window.get_state() == 4 && !window.get_by_itself());
    // It starts only if the user wants that.
    let needed = |b: &Bench| super::ollama::needed(&b.app.st.borrow().settings, &b.dir.path("data"));
    assert_eq!(needed(&b), None);
    window.invoke_turned(true);
    assert_eq!(needed(&b).map(|all| all.0), Some(folder.clone()));
    window.invoke_remove();
    b.until("removed", |_| window.get_state() != 4 && !folder.exists());
    assert_eq!(window.get_problem(), "");
}

#[test]
fn the_data_for_names_of_places_is_loaded_by_one_button() {
    let b = bench(1);
    let own = b.dir.path("data/geo/geo.db");
    // (Not on a computer that has the script: there it would go to the script.)
    if crate::describing::geo_load::target(&b.dir.path("data/geo")) != own {
        return;
    }
    let places = b.ui.global::<Places>();
    assert_eq!((places.get_state(), places.get_file().as_str()), (1, own.to_string_lossy().as_ref()));
    // Nobody answers there: the button is there again, and says why.
    b.app.load_places("http://127.0.0.1:9");
    assert_eq!(places.get_state(), 2);
    b.until("failed", |_| places.get_state() == 4);
    assert!(places.get_problem().contains("127.0.0.1:9") && !own.exists());
    b.dir.file("data/geo/geo.db", b"x");
    b.app.places_told(crate::describing::geo_load::Step::Ready(2));
    assert!(places.get_state() == 0 && b.ui.get_toast().contains("2 pictures"));
}

#[test]
fn a_folder_is_dragged_into_another_one_and_the_window_follows() {
    let b = bench(2);
    // "from" is open and goes into "to": afterwards it is open at its new place.
    let (from, to) = (b.row("from").unwrap(), b.row("to").unwrap());
    b.down(from, LEFT);
    b.slowly(from, to);
    let drops = b.ui.global::<Drops>();
    assert_eq!(drops.get_what(), "from");
    assert_eq!(drops.get_source(), b.dir.path("from").to_string_lossy().as_ref());
    assert_eq!(drops.get_source_name(), b.dir.root().to_string_lossy().as_ref());
    b.up(to, LEFT);
    b.until("moved", |b| b.files() == ["to/from/p0.png", "to/from/p1.png"]);
    b.until("followed", |b| b.app.st.borrow().folder == b.dir.path("to/from"));
    b.app.act("undo");
    b.until("back", |b| b.app.st.borrow().folder == b.dir.path("from"));
    b.until("read", |b| b.app.st.borrow().grid.files.len() == 2);
    // Let go above the pictures, or where it was: nothing happens.
    b.app.open_folder(&b.dir.path("to"), folders::Way::New);
    b.until("the other one", |b| b.app.st.borrow().folder == b.dir.path("to"));
    let from = b.row("from").unwrap();
    let before = b.files();
    for place in [(700.0, 500.0), from] {
        b.down(from, LEFT);
        b.slowly(from, (from.0 + 20.0, from.1 + 40.0));
        b.slowly((from.0 + 20.0, from.1 + 40.0), place);
        assert_eq!(b.ui.global::<Drops>().get_target(), "");
        b.up(place, LEFT);
    }
    let start = std::time::Instant::now();
    b.until("a moment", |_| start.elapsed().as_millis() > 300);
    assert_eq!(b.files(), before);
    // Not into itself, and a drive does not move at all.
    b.app.grab_folder(&b.dir.path("to"));
    assert!(!b.app.takes(&b.dir.path("to/deep").to_string_lossy()));
    assert!(b.app.takes(&b.dir.path("from").to_string_lossy()));
    assert!(!b.app.folder_moves(b.dir.root()) && b.app.folder_moves(&b.dir.path("to")));
}

#[test]
fn the_open_folder_goes_into_the_bin_and_the_one_above_opens() {
    let b = bench(1);
    b.app.folder_act("bin", &b.dir.path("from"));
    b.until("above", |b| b.app.st.borrow().folder == b.dir.root());
    b.app.act("undo");
    b.until("back", |b| b.files() == ["from/p0.png"]);
}

#[test]
fn for_good_only_after_a_yes() {
    let b = bench(3);
    b.click(b.tile(0), LEFT);
    b.press(Key::Shift);
    b.key(Key::Delete);
    b.release(Key::Shift);
    assert!(b.ui.get_confirm_open());
    // Enter is the safe answer.
    b.key(Key::Return);
    b.wait(50);
    assert!(!b.ui.get_confirm_open() && b.files().len() == 3);
    b.app.act("erase");
    b.ui.invoke_confirmed(true);
    b.until("gone", |b| b.app.st.borrow().grid.files.len() == 2);
    assert!(!b.ui.get_can_undo());
}

#[test]
fn masonry_from_the_settings() {
    let b = bench(12);
    b.app.open_settings("view");
    let options = b.app.options().unwrap_or_else(|| panic!("no settings: {}", b.ui.get_toast()));
    let exo = &options.exo;
    assert_eq!(
        exo.read(|all| (all.page_key().to_string(), all.get("pictures").cloned())),
        ("view".into(), Some(Value::At(0)))
    );
    // As the window does it: each of them counts at once.
    exo.enter("pictures", 1usize);
    exo.enter("favourite-9", b.dir.path("to").to_string_lossy().as_ref());
    exo.enter("editor", " gimp ");
    exo.enter("icon", 3usize);
    assert!(!exo.read(|all| all.line("whole").unwrap().enabled), "only a grid cuts pictures");
    b.until("it counts", |b| b.ui.get_pictures() == 3);
    assert_eq!((b.ui.get_view(), b.ui.get_pictures()), (3, 3));
    let kept = Settings::load(&b.dir.path("data"));
    assert_eq!((kept.pictures, kept.editor.as_deref()), (3, Some("gimp")));
    assert_eq!((kept.icon, b.ui.global::<ProgramIcon>().get_choice()), (3, 3));
    assert_eq!(kept.favourites[9], Some(b.dir.path("to")));
    // Up and down stay in the column.
    b.click(b.tile(1), LEFT);
    b.key(Key::DownArrow);
    let st = b.app.st.borrow();
    let x = |i| st.grid.arranged().tile(i).unwrap().x;
    assert!(st.grid.pick.focus().unwrap() > 1 && x(st.grid.pick.focus().unwrap()) == x(1));
}

#[test]
fn a_skin_is_tried_and_kept() {
    let b = bench(2);
    let skins = b.dir.path("data/skins");
    for (name, text) in [
        ("sea", "api = 1\nname = \"Sea\"\n[light]\nwindow = \"#102030\"\ntext = \"#ffffff\"\ncanvas = \"#ffffff\"\n"),
        ("later", "api = 9\nname = \"Later\"\n"),
    ] {
        std::fs::create_dir_all(skins.join(name)).unwrap();
        std::fs::write(skins.join(name).join("skin.toml"), text).unwrap();
    }
    let open = || {
        b.app.open_settings("appearance");
        b.app.options().unwrap()
    };
    let colour = |r, g, bl| slint::Color::from_rgb_u8(r, g, bl);
    let look = b.ui.global::<Look>();
    let usual = look.get_back();
    let options = open();
    let (window, exo) = (&options.window, &options.exo);
    let choose = |at: usize| exo.enter("skin", at);
    let chosen = || exo.read(|all| all.get("skin").unwrap().at());
    let accent = |value: Option<&str>| {
        let event = Event::Colour { part: Some(4), value: value.and_then(Rgb::typed), done: true };
        b.app.setting_event(&event);
    };
    let own = |part: usize| exo.read(|all| (all.colours[part].value.text(), all.colours[part].own));
    assert_eq!(exo.read(|all| (all.skins.len(), all.line("skins-bad").unwrap().shown)), (3, true));
    // Seen at once, also in the settings; always light, although the setting says dark.
    choose(2);
    assert_eq!((look.get_back(), look.get_dark(), chosen()), (colour(16, 32, 48), false, 2));
    assert_eq!(window.global::<Look>().get_back(), colour(16, 32, 48));
    // What is not in the skin is as usual, and the texts of the preview can be read on its canvas.
    assert_eq!((look.get_accent(), look.get_canvas_text()), (colour(0x45, 0x6d, 0xa7), colour(0, 0, 0)));
    assert_eq!(Settings::load(&b.dir.path("data")).skin, "sea");
    // A colour of the user's own, only for this skin; also one that the skin leaves out.
    assert_eq!(own(4), ("#456da7".into(), false));
    accent(Some("#203040"));
    assert_eq!((look.get_accent(), look.get_back()), (colour(32, 48, 64), colour(16, 32, 48)));
    assert_eq!(own(4), ("#203040".into(), true));
    choose(0);
    assert_eq!((look.get_back(), look.get_dark(), own(4).1), (usual, true, false));
    choose(2);
    assert_eq!(look.get_accent(), colour(32, 48, 64));
    accent(None);
    assert!(
        look.get_accent() == colour(0x45, 0x6d, 0xa7)
            && Settings::load(&b.dir.path("data")).own_colors.is_empty()
    );
    // One colour without a skin: the others are as usual.
    choose(0);
    accent(Some("#ff0000"));
    assert_eq!((look.get_accent(), look.get_back()), (colour(255, 0, 0), usual));
    accent(None);
    // The colours of the system: others than ours, light and dark as it is set.
    choose(1);
    assert!(look.get_back() != usual && look.get_dark());
    choose(2);
    assert_eq!(Settings::load(&b.dir.path("data")).skin, "sea");
    // Gone from the disk: as without.
    std::fs::remove_dir_all(skins.join("sea")).unwrap();
    open();
    assert_eq!((look.get_back(), chosen()), (usual, 0));
}

/// Another place for the data is only noted down, and the change is made when the program starts again.
#[test]
fn the_places_are_chosen_in_the_settings() {
    let b = bench(1);
    b.app.open_settings("storage");
    let options = b.app.options().unwrap();
    let there = |key: &str| options.exo.read(|all| all.line(key).is_some());
    assert!(there("storage:settings") && there("storage:data") && !there("storage-take:data"));
    let press = |key: &str| b.app.setting_event(&Event::Pressed { key: key.into(), button: 0 });
    b.app.setting_event(&Event::Changed { key: "storage:data".into(), value: Value::At(0) });
    assert!(there("storage-take:data") && !there("storage-wait:data"));
    press("storage-take:data");
    assert!(there("storage-wait:data") && !there("storage-take:data"));
    assert!(b.dir.path("data/places.toml").is_file());
    assert!(b.app.own("index.db") == b.dir.path("data/index.db") && !b.app.again.get());
    press("storage-wait:data");
    assert!(b.app.again.get());
}

/// The disk with the data is not there: nothing is begun elsewhere before the user has said so.
#[test]
fn a_missing_folder_is_a_question() {
    let Bench { dir, ui, app } = bench(1);
    drop((ui, app));
    let ui = MainWindow::new().unwrap();
    let mut keeps = crate::keeps::in_one(&dir.path("new"));
    keeps.told.push(Told::Away(Kind::Data, dir.path("disk")));
    let target = Target { folder: Some(dir.path("from")), picture: None };
    let app = App::new(&ui, keeps, target, Arc::new(FolderBin(Temp::new())), None, Arc::new(|| {}));
    assert!(ui.get_confirm_open() && app.waits.get());
    assert!(ui.get_confirm_help().contains(&*dir.path("disk").to_string_lossy()));
    app.confirmed(true);
    assert!(!ui.get_confirm_open() && !app.waits.get());
}

/// Every line of the window goes into the settings, and stands there again.
#[test]
fn every_setting_has_its_line() {
    let b = bench(1);
    b.app.open_settings("general");
    let options = b.app.options().unwrap();
    let exo = &options.exo;
    let unknown = ["scheme", "skin", "icons", "index_file", "viewer-list", "editor-list", "cloud-key"];
    let lines = exo.read(|all| {
        let pages = ["general", "appearance", "view", "favourites", "programs", "index", "alike", "ai"];
        let mut all = all.clone();
        let mut lines = vec![];
        for page in pages {
            assert!(all.open(page), "{page}");
            lines.extend(
                all.current().unwrap().lines.iter().map(|line| (line.key.clone(), line.value.clone())),
            );
        }
        lines
    });
    let mut known = 0;
    for (key, value) in lines {
        let other = match value {
            Value::On(on) => Value::On(!on),
            Value::At(at) => Value::At(usize::from(at == 0)),
            Value::Text(_) => Value::Text("/x/y".into()),
            Value::Many(_) => Value::Many(vec!["/x/y".into()]),
            _ => continue,
        };
        if unknown.contains(&key.as_str()) {
            continue;
        }
        let mut settings = Settings::default();
        assert!(super::options::take(&mut settings, &key, &other), "{key}");
        assert_ne!(settings, Settings::default(), "{key} changes nothing");
        known += 1;
    }
    assert!(known > 35, "{known}");
    // Another language, at once in all lines.
    exo.enter("language", 2usize);
    let name = exo.read(|all| all.line("names").unwrap().name.clone());
    assert_eq!(name, "Nevek a képek alatt");
    exo.enter("language", 1usize);
}

#[test]
fn a_folder_is_described_by_a_model() {
    use crate::ai::server::tests::serve;
    let b = bench(0);
    for n in 0..2u32 {
        let noise = |x: u32, y: u32| ((x * 7919 + y * 104_729 + n * 31) % 251) as u8;
        let picture = image::RgbImage::from_fn(200, 200, |x, y| image::Rgb([noise(x, y), noise(y, x), 90]));
        picture.save(b.dir.path(&format!("from/{n}.png"))).unwrap();
    }
    b.until("the pictures", |b| b.names().len() == 2);
    let list = r#"{"models":[{"name":"eyes:1b","capabilities":["vision"]},{"name":"blind:1b","capabilities":["completion"]}]}"#;
    let said = r#"{"message":{"content":"{\"title\":\"A dog\",\"description\":\"It runs.\",\"tags\":[\"dog\"]}"},"done":true}"#;
    let (url, _) = serve(vec![("/api/tags", list.into()), ("/api/chat", said.into())]);
    {
        let settings = &mut b.app.st.borrow_mut().settings;
        settings.describe_server = url;
        settings.describe_file = Some(b.dir.path("data/pd/photos.db"));
    }
    b.app.folder_act("describe", &b.dir.path("from"));
    b.until("counted", |b| b.ui.get_describe_state().todo == 2);
    b.until("the model", |b| b.ui.get_describe_models().iter().any(|name| name.starts_with("eyes:1b")));
    assert!(b.ui.get_describe_models().iter().all(|name| !name.starts_with("blind")));
    let first = b.ui.get_describe_models().iter().position(|name| name.starts_with("eyes:1b")).unwrap();
    b.ui.set_describe_form(DescribeForm { scope: 2, model: first as i32, ..DescribeForm::default() });
    b.ui.invoke_describe_start();
    b.until("described", |b| b.ui.get_describe_state().ended);
    let state = b.ui.get_describe_state();
    assert_eq!((state.done, state.failed, state.title.as_str(), state.error.as_str()), (2, 0, "A dog", ""));
    // Finished: there is nothing to go on with.
    let kept = Settings::load(&b.dir.path("data"));
    assert_eq!((kept.describe_model.as_str(), kept.describe_left), ("eyes:1b", None));
    assert_eq!(b.ui.get_describe_left(), "");
    b.ui.invoke_describe_closed();
    b.app.folder_act("describe", &b.dir.path("from"));
    b.until("nothing left", |b| b.ui.get_describe_state().todo == 0);
}

/// One click in the sidebar: the model that was used before looks at this picture only.
#[test]
fn one_picture_is_described_from_the_sidebar() {
    use crate::ai::server::tests::serve;
    let b = bench(2);
    let picture =
        image::RgbImage::from_fn(200, 200, |x, y| image::Rgb([(x * 7) as u8, y as u8, (x * y) as u8]));
    for n in 0..2 {
        picture.save(b.dir.path(&format!("from/p{n}.png"))).unwrap();
    }
    let list = r#"{"models":[{"name":"eyes:1b","capabilities":["vision"]}]}"#;
    let said = r#"{"message":{"content":"{\"title\":\"A dog\",\"description\":\"It runs.\",\"tags\":[\"dog\"]}"},"done":true}"#;
    let (url, _) = serve(vec![("/api/tags", list.into()), ("/api/chat", said.into())]);
    let left = Some((b.dir.path("some"), true));
    {
        let settings = &mut b.app.st.borrow_mut().settings;
        settings.describe_server = url;
        settings.describe_file = Some(b.dir.path("data/pd/photos.db"));
        settings.describe_left.clone_from(&left);
    }
    b.click(b.tile(1), LEFT);
    b.until("the button", |b| b.ui.get_about().ai_ask && b.ui.get_about().ai_state == 2);
    // No model was used before: the user chooses one, for this picture.
    b.app.act("describe-this");
    b.until("the window", |b| b.ui.get_describe_open() && b.ui.get_describe_state().todo == 1);
    assert_eq!((b.ui.get_describe_form().scope, b.ui.get_describe_state().running), (0, false));
    b.ui.invoke_describe_closed();
    b.app.st.borrow_mut().settings.describe_model = "eyes:1b".into();
    b.app.act("describe-this");
    b.until("described", |b| b.ui.get_about().ai_state == 1);
    b.until("ended", |b| b.ui.get_describe_state().ended);
    assert_eq!((b.ui.get_about().ai_title.as_str(), b.ui.get_describe_state().done), ("A dog", 1));
    assert!(!b.ui.get_describe_open());
    // What was left of a folder is still left.
    assert_eq!(b.app.st.borrow().settings.describe_left, left);
}

#[test]
fn two_models_are_compared_and_one_is_taken() {
    use crate::ai::server::tests::serve;
    let b = bench(1);
    let list = r#"{"models":[{"name":"one:1b","capabilities":["vision"]},{"name":"two:1b","capabilities":["vision"]}]}"#;
    let said = |title: &str| {
        let text = format!(r#"{{\"title\":\"{title}\",\"description\":\"It runs.\",\"tags\":[\"dog\"]}}"#);
        format!(r#"{{"message":{{"content":"{text}"}},"done":true}}"#)
    };
    let (url, _) =
        serve(vec![("/api/tags", list.into()), ("/api/chat", said("First")), ("/api/chat", said("Second"))]);
    let mut noise = image::RgbImage::new(200, 200);
    noise.enumerate_pixels_mut().for_each(|(x, y, p)| p.0 = [((x * 7919 + y * 104_729) % 251) as u8, 9, 90]);
    std::fs::create_dir_all(b.dir.path("some")).unwrap();
    noise.save(b.dir.path("some/a.png")).unwrap();
    b.app.st.borrow_mut().settings.describe_server = url;
    b.app.folder_act("describe", &b.dir.path("some"));
    b.until("counted", |b| b.ui.get_describe_state().todo == 1);
    b.until("the models", |b| b.ui.get_describe_models().iter().any(|name| name.starts_with("two:1b")));
    b.app.act("describe-compare");
    // (Another server may really be there on this computer.)
    let ours = |one: &MatrixChoice| one.text.starts_with("one:1b") || one.text.starts_with("two:1b");
    for (n, one) in b.ui.get_matrix_models().iter().enumerate() {
        if one.on != ours(&one) {
            b.ui.invoke_matrix_turned(0, n as i32);
        }
    }
    assert_eq!(b.ui.get_matrix_state().planned, 2 * 5);
    b.ui.invoke_matrix_act("begin".into());
    b.until("compared", |b| !b.ui.get_matrix_state().running && b.ui.get_matrix_rows().row_count() == 1);
    let said = b.ui.get_matrix_rows().row_data(0).unwrap().said;
    let titles: Vec<String> = said.iter().map(|one| one.title.to_string()).collect();
    assert_eq!((titles, b.ui.get_matrix_state().all), (vec!["First".to_string(), "Second".to_string()], 2));
    assert!(b.ui.get_matrix_columns().iter().all(|column| !column.used));
    b.ui.invoke_matrix_take(1);
    assert!(b.ui.get_matrix_columns().row_data(1).unwrap().used);
    assert_eq!(Settings::load(&b.dir.path("data")).describe_model, "two:1b");
    // It is still there the next time.
    b.ui.invoke_matrix_act("close".into());
    assert!(b.ui.get_describe_open() && !b.ui.get_matrix_open());
    b.app.act("describe-compare");
    assert!(!b.ui.get_matrix_state().last.is_empty() && !b.ui.get_matrix_state().answers);
    b.ui.invoke_matrix_act("last".into());
    assert_eq!(b.ui.get_matrix_columns().row_count(), 2);
}

#[test]
fn the_journal_tells_what_was_done() {
    let b = bench(2);
    b.click(b.tile(0), LEFT);
    b.key(Key::Delete);
    b.until("gone", |b| b.app.st.borrow().grid.files.len() == 1);
    b.app.act("journal");
    assert_eq!(b.ui.get_journal().row_count(), 1);
    b.app.act("undo");
    b.until("empty", |b| b.ui.get_journal().row_count() == 0);
}

/// Sorting, with "to" as favourite 1.
fn sorting(pictures: usize) -> Bench {
    let b = bench(pictures);
    b.app.st.borrow_mut().settings.favourites[0] = Some(b.dir.path("to"));
    b.app.act("sorting");
    b
}

impl Bench {
    fn text(&self, text: &str) {
        self.send(WindowEvent::KeyPressed { text: text.into() });
        self.send(WindowEvent::KeyReleased { text: text.into() });
    }

    /// The picture that is shown large.
    fn large(&self) -> String {
        self.ui.get_preview_name().to_string()
    }
}

#[test]
fn a_number_sends_it_and_the_next_one_is_there_at_once() {
    let b = sorting(5);
    assert!(b.ui.get_sorting());
    assert_eq!(b.large(), "p0.png");
    b.text("1");
    // Without waiting for the file.
    assert_eq!((b.large().as_str(), b.ui.get_preview_place().as_str()), ("p1.png", "1 / 4"));
    b.text(" ");
    b.text("1");
    b.text("1");
    assert_eq!(b.large(), "p4.png");
    b.until("moved", |b| b.files() == ["from/p1.png", "from/p4.png", "to/p0.png", "to/p2.png", "to/p3.png"]);
    // They do not come back with the next listing.
    b.wait(500);
    assert_eq!(b.app.st.borrow().grid.files.len(), 2);
    assert_eq!(b.large(), "p4.png");
    // Undo brings the last one back, large.
    b.with(Key::Control, "z");
    b.until("back", |b| b.large() == "p3.png");
    b.key(Key::Escape);
    assert!(!b.ui.get_sorting());
    assert_eq!(b.app.st.borrow().grid.files[b.app.st.borrow().grid.pick.focus().unwrap()].name(), "p3.png");
}

#[test]
fn once_more_copies_and_the_bin() {
    let b = sorting(4);
    b.text("r");
    assert_eq!(b.large(), "p0.png", "there is no last folder yet");
    b.with(Key::Control, "1");
    assert_eq!(b.large(), "p1.png");
    b.text("r");
    b.key(Key::Delete);
    assert_eq!(b.large(), "p3.png");
    b.until("all done", |b| b.files() == ["from/p0.png", "from/p3.png", "to/p0.png", "to/p1.png"]);
    b.text("1");
    b.key(Key::LeftArrow);
    assert_eq!(b.large(), "p0.png");
}

#[test]
fn rejects_are_kept_and_go_together() {
    let b = sorting(4);
    b.text("x");
    b.text(" ");
    b.text("x");
    assert_eq!((b.large().as_str(), b.ui.get_reject_count()), ("p3.png", 2));
    b.key(Key::LeftArrow);
    assert!(b.ui.get_sort_rejected());
    // Once more: the mark goes, and one sees it.
    b.text("x");
    assert_eq!((b.large().as_str(), b.ui.get_reject_count()), ("p2.png", 1));
    b.text("x");
    assert!(marks::Marks::open(&b.dir.path("data/rejected.json")).has(&b.dir.path("from/p2.png")));
    b.key(Key::Escape);
    let tiles: Vec<bool> = b.ui.get_tiles().iter().filter(|t| t.index >= 0).map(|t| t.rejected).collect();
    assert_eq!(tiles, [true, false, true, false]);
    b.app.act("bin-rejects");
    b.until("gone", |b| b.files() == ["from/p1.png", "from/p3.png"]);
    b.until("counted", |b| b.ui.get_reject_count() == 0);
    assert!(!marks::Marks::open(&b.dir.path("data/rejected.json")).has(&b.dir.path("from/p0.png")));
}

#[test]
fn a_picture_that_could_not_go_comes_back() {
    let b = sorting(3);
    b.dir.file("to/p0.png", b"another file");
    b.text("1");
    assert_eq!(b.large(), "p1.png");
    b.until("asked", |b| b.ui.get_conflict_open());
    b.ui.invoke_conflict_answered(0, false);
    b.until("back", |b| b.app.st.borrow().grid.files.len() == 3);
    // The one that is looked at stays.
    assert_eq!(b.large(), "p1.png");
}

#[test]
fn sorting_to_the_end() {
    let b = sorting(2);
    b.text("1");
    b.text("1");
    assert_eq!(b.app.st.borrow().grid.files.len(), 0);
    b.text("1");
    b.text("x");
    b.until("moved", |b| b.files() == ["to/p0.png", "to/p1.png"]);
    b.until("empty", |b| b.ui.get_count() == 0);
}

/// The formats of the shared code: seen in the grid and large.
#[test]
fn raw_heic_and_drawings_are_seen() {
    let dir = Temp::new();
    std::fs::create_dir_all(dir.path("to")).unwrap();
    let shared =
        concat!(env!("CARGO_MANIFEST_DIR"), "/../ExoImageViewer/crates/exoimage-core/tests/fixtures");
    for (from, name) in
        [("heic/photo.heic", "a.heic"), ("jxl/photo.jxl", "b.jxl"), ("heic/rgb.avif", "c.avif")]
    {
        dir.file(&format!("from/{name}"), &std::fs::read(format!("{shared}/{from}")).unwrap());
    }
    let raw = exoimage_core::test_fixtures::raw_sample(120, 80, 6, None, |_, _| [0.3; 3]);
    dir.file("from/d.dng", &raw);
    dir.file("from/e.svg", b"<svg xmlns='http://www.w3.org/2000/svg' width='80' height='40'><rect width='80' height='40'/></svg>");
    let _ = slint::platform::set_platform(Box::new(NoScreen));
    let b = window(dir);
    b.app.set_picture_size(100.0);
    let states = |b: &Bench| -> Vec<i32> {
        b.ui.get_tiles().iter().filter(|t| t.index >= 0).map(|t| t.state).collect()
    };
    b.until("all pictures", |b| states(b) == [1; 5]);
    b.until("all sizes", |b| (0..5).all(|i| !b.app.st.borrow().grid.pixels_text(i).is_empty()));
    // The raw file is turned by its orientation.
    assert_eq!(b.app.st.borrow().grid.pixels_text(3), "80 × 120");
    b.click(b.tile(3), LEFT);
    b.key(Key::F3);
    b.until("large", |b| b.ui.get_preview_ready());
    assert!(!b.ui.get_preview_broken());
}

/// "from" on the left, "to" on the right; the left one is active.
fn panes(pictures: usize) -> Bench {
    let b = bench(pictures);
    b.with_key(Key::Control, Key::F4);
    assert!(b.ui.get_panes());
    b.app.folder_act("open-other", &b.dir.path("to"));
    b.until("both", |b| {
        b.ui.get_other_folder_name() == "to"
            && b.ui.get_view_width() < 500.0
            && b.app.st.borrow().subfolders.is_empty()
    });
    b
}

impl Bench {
    fn with_key(&self, held: Key, key: Key) {
        self.press(held);
        self.key(key);
        self.release(held);
    }

    fn names(&self) -> Vec<String> {
        self.app.st.borrow().grid.files.iter().map(|f| f.name()).collect()
    }

    fn other_names(&self) -> Vec<String> {
        self.app.st.borrow().other.grid.files.iter().map(|f| f.name()).collect()
    }

    /// The middle of the first tile of a list in the left or the right pane.
    fn first_in_pane(&self, right: bool) -> (f32, f32) {
        let left = self.grid_origin().0;
        let half = (1200.0 - 9.0 - left - 8.0) / 2.0;
        // (Its path, the head of the list, half a line; on the right the folder "deep" is above the pictures.)
        let (x, y) = if right { (half + 8.0, 51.0) } else { (0.0, 0.0) };
        (left + 100.0 + x, 48.0 + 2.0 + 34.0 + 28.0 + 14.0 + y)
    }
}

#[test]
fn f6_sends_to_the_other_pane_and_tab_goes_there() {
    let b = panes(3);
    assert_eq!((b.names().len(), b.other_names().len(), b.ui.get_view()), (3, 0, 2));
    b.key(Key::Home);
    b.key(Key::F6);
    b.until("over there", |b| b.other_names() == ["p0.png"] && b.names() == ["p1.png", "p2.png"]);
    b.key(Key::Home);
    b.key(Key::F5);
    b.until("a copy", |b| b.other_names() == ["p0.png", "p1.png"]);
    assert_eq!(b.names().len(), 2);
    // Its own small pictures come, too.
    b.until("small pictures", |b| {
        b.ui.get_other_tiles().iter().filter(|t| t.index >= 0).map(|t| t.state).collect::<Vec<_>>() == [1, 1]
    });
    b.key(Key::Tab);
    assert!(b.ui.get_right_active());
    assert_eq!((b.ui.get_folder_name(), b.names().len()), ("to".into(), 2));
    assert_eq!(b.app.tree_rows.iter().find(|row| row.chosen).unwrap().name, "to");
    // An order of its own.
    b.app.sort_by(0);
    assert_eq!((b.names(), b.ui.get_reversed()), (vec!["p1.png".into(), "p0.png".into()], true));
    b.key(Key::Tab);
    assert_eq!((b.names(), b.ui.get_reversed()), (vec!["p1.png".into(), "p2.png".into()], false));
}

#[test]
fn a_click_makes_a_pane_active_and_a_drag_goes_across() {
    let b = panes(3);
    b.app.st.borrow_mut().settings.panes_list = true;
    let (from, to) = (b.first_in_pane(false), b.first_in_pane(true));
    b.down(from, LEFT);
    b.slowly(from, to);
    assert_eq!(b.ui.global::<Drops>().get_target_name(), "to");
    b.up(to, LEFT);
    b.until("moved", |b| b.other_names() == ["p0.png"]);
    assert!(!b.ui.get_right_active());
    b.click(to, LEFT);
    assert!(b.ui.get_right_active());
    assert_eq!((b.selected(), b.names()), (vec![0], vec!["p0.png".into()]));
    // Files from outside go to the pane they were dropped on.
    let at = |x| b.app.folder_at(x);
    assert_eq!(
        (at(Some(from.0)), at(Some(to.0)), at(None)),
        (b.dir.path("from"), b.dir.path("to"), b.dir.path("to"))
    );
    // The folder of the other one goes away: that pane follows.
    std::fs::create_dir(b.dir.path("else")).unwrap();
    b.app.send(vec![b.dir.path("from")], &b.dir.path("else").to_string_lossy(), false);
    b.until("followed", |b| b.app.st.borrow().other.folder == b.dir.path("else/from"));
    assert_eq!(b.app.st.borrow().folder, b.dir.path("to"));
    b.until("read", |b| b.other_names().len() == 2);
}

#[test]
fn both_panes_are_there_again_after_a_restart() {
    let b = panes(2);
    b.key(Key::Tab);
    let Bench { dir, ui, app } = b;
    drop((ui, app));
    let ui = MainWindow::new().unwrap();
    let bin = Arc::new(FolderBin(Temp::new()));
    let app =
        App::new(&ui, crate::keeps::in_one(&dir.path("data")), Target::default(), bin, None, Arc::new(|| {}));
    ui.window().set_size(PhysicalSize::new(1200, 800));
    ui.show().unwrap();
    let b = Bench { dir, ui, app };
    b.until("both", |b| b.other_names().len() == 2);
    assert!(b.ui.get_panes() && b.ui.get_right_active());
    assert_eq!((b.ui.get_folder_name(), b.ui.get_other_folder_name()), ("to".into(), "from".into()));
    // One pane again: the active one stays, with the whole width.
    b.app.act("browsing");
    b.until("wide", |b| b.ui.get_view_width() > 500.0);
    assert_eq!((b.ui.get_folder_name(), b.ui.get_view()), ("to".into(), 1));
}

#[test]
fn a_mark_goes_along_and_only_the_marked_ones_can_be_shown() {
    let b = bench(4);
    b.click(b.tile(1), LEFT);
    b.text("q");
    b.click(b.tile(3), LEFT);
    b.text("q");
    let marked: Vec<bool> = b.ui.get_tiles().iter().filter(|t| t.index >= 0).map(|t| t.marked).collect();
    assert_eq!(marked, [false, true, false, true]);
    b.with(Key::Shift, "Q");
    b.until("only two", |b| b.names() == ["p1.png", "p3.png"]);
    b.app.act("all");
    b.app.send(b.app.targets(), &b.dir.path("to").to_string_lossy(), false);
    b.until("gone", |b| b.names().is_empty());
    b.app.open_folder(&b.dir.path("to"), folders::Way::New);
    b.until("still marked", |b| b.names() == ["p1.png", "p3.png"]);
    b.app.act("undo");
    b.app.open_folder(&b.dir.path("from"), folders::Way::New);
    b.until("back, marked", |b| b.names() == ["p1.png", "p3.png"]);
    b.with(Key::Shift, "Q");
    b.until("all", |b| b.names().len() == 4);
}

#[test]
fn raw_and_jpeg_are_one_tile_and_go_together() {
    let b = bench(2);
    let picture = image::RgbImage::from_pixel(30, 20, image::Rgb([9, 90, 200]));
    picture.save(b.dir.path("from/a.jpg")).unwrap();
    b.dir.file("from/a.nef", b"raw");
    b.until("one", |b| b.names() == ["a.jpg", "p0.png", "p1.png"]);
    let kind = |b: &Bench| b.ui.get_tiles().iter().find(|t| t.index == 0).unwrap().kind;
    b.until("both kinds", |b| kind(b) == "JPG + NEF");
    b.until("counted as one", |b| b.app.tree_rows.iter().any(|row| row.name == "from" && row.count == "3"));
    b.click(b.tile(0), LEFT);
    b.key(Key::Delete);
    b.until("both gone", |b| b.files() == ["from/p0.png", "from/p1.png"]);
    b.app.act("undo");
    // (The two files come back one after the other.)
    b.until("back", |b| b.names().len() == 3 && kind(b) == "JPG + NEF");
    // While sorting, too; and the RAW file does not come up alone in between.
    b.app.st.borrow_mut().settings.favourites[0] = Some(b.dir.path("to"));
    b.app.act("sorting");
    b.key(Key::Home);
    b.text("1");
    b.until("moved", |b| b.files() == ["from/p0.png", "from/p1.png", "to/a.jpg", "to/a.nef"]);
    b.wait(400);
    assert_eq!(b.names(), ["p0.png", "p1.png"]);
}

#[test]
fn a_folder_as_the_root_of_the_tree() {
    let b = bench(1);
    b.app.folder_act("root", &b.dir.path("to"));
    b.until("only this", |b| {
        b.app.tree_rows.iter().map(|row| row.name.to_string()).collect::<Vec<_>>() == ["to", "deep"]
    });
    assert!(b.ui.get_tree_rooted() && !b.app.folder_moves(&b.dir.path("to")));
    assert_eq!(Settings::load(&b.dir.path("data")).tree_root, Some(b.dir.path("to")));
    b.app.folder_act("all-roots", Path::new(""));
    assert!(!b.ui.get_tree_rooted() && b.app.tree_rows.row_count() >= 1);
    assert_eq!(Settings::load(&b.dir.path("data")).tree_root, None);
}

#[test]
fn after_the_last_picture_the_next_folder() {
    let b = bench(2);
    std::fs::create_dir(b.dir.path("here nothing")).unwrap();
    std::fs::create_dir(b.dir.path("into")).unwrap();
    std::fs::copy(b.dir.path("from/p0.png"), b.dir.path("into/z.png")).unwrap();
    b.click(b.tile(1), LEFT);
    b.key(Key::F3);
    b.key(Key::RightArrow);
    b.wait(100);
    assert_eq!(b.large(), "p1.png", "only with the setting");
    b.app.st.borrow_mut().settings.next_folder = true;
    b.key(Key::RightArrow);
    b.until("the next one", |b| b.large() == "z.png");
    assert!(b.ui.get_preview_open());
    b.key(Key::RightArrow);
    b.until("told", |b| b.ui.get_toast().contains("last picture"));
    assert_eq!(b.app.st.borrow().folder, b.dir.path("into"));
}

#[test]
fn the_running_window_jumps_to_the_picture() {
    let b = bench(3);
    std::fs::copy(b.dir.path("from/p0.png"), b.dir.path("to/x.png")).unwrap();
    b.with(Key::Shift, "Q");
    b.until("nothing is marked", |b| b.names().is_empty());
    // The same folder, and the picture was hidden.
    b.app.tell.tell(News::Jump(b.dir.path("from/p2.png")));
    b.until("there", |b| b.selected() == [2] && b.names().len() == 3);
    // Another folder, out of the large preview.
    b.key(Key::F3);
    b.app.tell.tell(News::Jump(b.dir.path("to/x.png")));
    b.until("over there", |b| b.names() == ["x.png"] && b.selected() == [0]);
    assert!(!b.ui.get_preview_open());
    b.app.go(-1);
    assert_eq!(b.app.st.borrow().folder, b.dir.path("from"));
    // While sorting it is the large one.
    b.until("read", |b| b.names().len() == 3);
    b.app.act("sorting");
    b.app.tell.tell(News::Jump(b.dir.path("from/p1.png")));
    b.until("large", |b| b.large() == "p1.png");
}

/// "from" with these pictures, "to/deep/x.png"; both are in the index.
fn indexed(pictures: usize) -> Bench {
    let b = bench(pictures);
    std::fs::copy(b.dir.path("from/p0.png"), b.dir.path("to/deep/x.png")).unwrap();
    b.app.st.borrow_mut().settings.exclude = vec!["data".into()];
    b.app.watch_folder(b.dir.root(), true);
    b.until("the index", |b| {
        let st = b.app.st.borrow();
        st.index.phase == crate::index::keeper::Phase::Idle
            && (st.index.done, st.index.all) == (pictures + 1, pictures + 1)
    });
    b
}

impl Bench {
    fn write(&self, text: &str) {
        text.chars().for_each(|c| self.text(&c.to_string()));
    }
}

#[test]
fn a_search_finds_below_and_everywhere() {
    let b = indexed(3);
    b.with(Key::Control, "f");
    b.write("p1");
    b.until("found", |b| b.names() == ["p1.png"]);
    assert!(b.ui.get_searching() && b.ui.get_folder_name() == "from");
    // The same field again: everything is selected, the new text takes its place.
    b.with(Key::Control, "f");
    b.write("x.png");
    b.until("not here", |b| b.names().is_empty() && !b.ui.get_message().is_empty());
    assert!(!b.ui.get_message_button(), "the folder is in the index");
    b.ui.invoke_search_switch("here".into());
    b.until("everywhere", |b| b.names() == ["x.png"]);
    // Down goes to the pictures; from there to the folder of the picture.
    b.key(Key::DownArrow);
    b.key(Key::Home);
    assert_eq!(b.app.st.borrow().grid.pick.focus(), Some(0));
    b.app.act("its-folder");
    b.until("its folder", |b| b.app.st.borrow().folder == b.dir.path("to/deep") && b.selected() == [0]);
    assert!(!b.ui.get_searching() && b.ui.get_search_text().is_empty());
    // Esc in the field ends the search.
    b.app.open_folder(&b.dir.path("from"), folders::Way::New);
    b.with(Key::Control, "f");
    b.write("p2");
    b.until("found", |b| b.names() == ["p2.png"]);
    b.key(Key::Escape);
    b.until("the folder", |b| b.names().len() == 3);
    assert!(!b.ui.get_searching());
}

#[test]
fn the_folder_with_all_below_follows_what_is_done() {
    let b = indexed(3);
    b.app.open_folder(b.dir.root(), folders::Way::New);
    b.ui.invoke_search_switch("below".into());
    b.until("all", |b| b.names() == ["p0.png", "p1.png", "p2.png", "x.png"]);
    b.click(b.tile(0), LEFT);
    b.key(Key::Delete);
    b.until("without it", |b| b.names() == ["p1.png", "p2.png", "x.png"]);
    b.app.act("undo");
    b.until("back", |b| b.names().len() == 4);
    b.app.send(vec![b.dir.path("from/p1.png")], &b.dir.path("to").to_string_lossy(), false);
    b.until("at its new place", |b| {
        b.app.st.borrow().grid.place_of(&b.dir.path("to/p1.png")).is_some() && b.names().len() == 4
    });
    // Into another folder: it stays that way.
    b.app.open_folder(&b.dir.path("to"), folders::Way::New);
    b.until("below there", |b| b.names() == ["p1.png", "x.png"]);
    b.ui.invoke_search_switch("below".into());
    b.until("only the folder", |b| b.names() == ["p1.png"] && !b.app.st.borrow().subfolders.is_empty());
}

#[test]
fn a_folder_outside_is_taken_into_the_index() {
    let b = bench(2);
    // Names are found anyway, also with a mistake; what is written about the pictures is not.
    b.app.search_for("p1");
    b.until("by its name", |b| b.names() == ["p1.png"] && b.ui.get_toast().contains("file name"));
    b.app.search_for("p1 stars:4");
    b.until("told", |b| b.ui.get_message_button());
    b.app.open_folder(b.dir.root(), folders::Way::New);
    std::fs::copy(b.dir.path("from/p0.png"), b.dir.path("to/In the park.png")).unwrap();
    b.app.search_for("prak");
    b.until("similar", |b| b.names() == ["In the park.png"] && b.ui.get_toast().contains("similar"));
    std::fs::remove_file(b.dir.path("to/In the park.png")).unwrap();
    b.app.open_folder(&b.dir.path("from"), folders::Way::New);
    b.app.search_for("p1 -stars:4 -media:video");
    b.until("found without it", |b| b.names() == ["p1.png"]);
    b.app.search_for("p1");
    assert_eq!(b.app.watch_state(&b.dir.path("from")), 0);
    b.app.act("watch");
    b.until("found", |b| b.names() == ["p1.png"] && b.app.st.borrow().index.all == 2);
    assert!(!b.ui.get_message_button());
    assert_eq!((b.app.watch_state(&b.dir.path("from")), b.app.watch_state(b.dir.root())), (1, 0));
    let watched = Settings::load(&b.dir.path("data")).watched.unwrap();
    assert!(watched.contains(&b.dir.path("from")));
    b.app.folder_act("unwatch", &b.dir.path("from"));
    b.until("gone", |b| b.app.st.borrow().index.all == 0);
    // (Its name is still found; and not any more when the file is gone.)
    b.until("by its name", |b| b.names() == ["p1.png"]);
    b.click(b.tile(0), LEFT);
    b.key(Key::Delete);
    b.until("nothing", |b| b.names().is_empty() && b.ui.get_message_button());
}

#[test]
fn filters_go_into_the_search() {
    let b = indexed(3);
    let notes = exoimage_core::image_io::NotesEdit { rating: Some(4), ..Default::default() };
    exoimage_core::image_io::write_notes(&b.dir.path("from/p1.png"), &notes).unwrap();
    b.app.show_filters(true);
    let row =
        |b: &Bench, name: &str| b.app.filter_rows.iter().position(|row| row.name == name).map(|i| i as i32);
    b.until("counted", |b| row(b, "★★★★").is_some());
    b.app.filter_clicked(row(&b, "★★★★").unwrap(), false, false);
    assert_eq!(b.ui.get_search_text(), "stars:4");
    b.until("found", |b| b.names() == ["p1.png"] && b.app.filter_rows.iter().any(|row| row.state == 1));
    // Once more takes it out; with Ctrl it is left out.
    b.app.filter_clicked(row(&b, "★★★★").unwrap(), false, false);
    b.until("all", |b| b.names().len() == 3 && row(b, "★★★★").is_some());
    b.app.filter_clicked(row(&b, "★★★★").unwrap(), true, false);
    assert_eq!(b.ui.get_search_text(), "-stars:4");
    b.until("the others", |b| {
        b.names() == ["p0.png", "p2.png"] && b.app.filter_rows.iter().any(|row| row.kind == 2)
    });
    b.app.filter_clicked(0, false, false);
    b.until("no filter", |b| b.ui.get_search_text().is_empty() && b.names().len() == 3);
    // The sidebar tells what is written in the file.
    b.click(b.tile(1), LEFT);
    b.until("the stars", |b| b.ui.get_about().stars == 4);
}

#[test]
fn each_pane_has_its_own_search() {
    let b = indexed(3);
    b.with_key(Key::Control, Key::F4);
    b.until("both", |b| b.other_names().len() == 3);
    b.app.search_for("p2");
    b.until("found", |b| b.names() == ["p2.png"]);
    assert_eq!(b.other_names().len(), 3);
    b.key(Key::Tab);
    assert!(b.ui.get_search_text().is_empty() && b.names().len() == 3);
    b.key(Key::Tab);
    assert_eq!((b.ui.get_search_text().as_str(), b.names().len()), ("p2", 1));
}

#[test]
fn the_index_moves_with_its_file() {
    let b = indexed(2);
    std::fs::create_dir(b.dir.path("elsewhere")).unwrap();
    b.app.move_index(&b.dir.path("elsewhere"));
    b.until("moved", |b| b.app.st.borrow().settings.index_file == Some(b.dir.path("elsewhere/index.db")));
    b.app.search_for("p1");
    b.until("found", |b| b.names() == ["p1.png"]);
}

/// A drawn picture; every number is another one.
fn drawing(number: u32, width: u32) -> image::RgbImage {
    let wave = |n: u32| ((number * 37 + n * 101) % 17) as f32 / 17.0 * 6.0 + 1.0;
    image::RgbImage::from_fn(width, width * 2 / 3, |x, y| {
        let (x, y) = (x as f32 / width as f32, y as f32 / width as f32);
        let hills = (x * wave(1) * 3.0 + number as f32).sin() + (y * wave(2) * 4.0 + x * wave(3)).cos();
        let light = ((hills + (x * wave(4) * 5.0).sin()) / 3.0 * 100.0 + 128.0) as u8;
        image::Rgb([light, light / 2, 255 - light])
    })
}

/// "from": two pictures with a smaller copy each, one of them also twice as the same file; and one that is alone.
fn similar() -> Bench {
    let dir = Temp::new();
    std::fs::create_dir_all(dir.path("to/deep")).unwrap();
    std::fs::create_dir_all(dir.path("from")).unwrap();
    for (name, number, width) in [
        ("a.png", 1, 300),
        ("a small.png", 1, 150),
        ("b.png", 2, 300),
        ("b small.jpg", 2, 200),
        ("alone.png", 5, 300),
    ] {
        drawing(number, width).save(dir.path("from").join(name)).unwrap();
    }
    std::fs::copy(dir.path("from/a.png"), dir.path("to/a again.png")).unwrap();
    let _ = slint::platform::set_platform(Box::new(NoScreen));
    let b = window(dir);
    b.app.set_picture_size(80.0);
    b.app.st.borrow_mut().settings.exclude = vec!["data".into()];
    b.app.watch_folder(b.dir.root(), true);
    b.until("the prints", |b| b.app.st.borrow().index.printed == 6);
    b
}

impl Bench {
    fn notes(&self) -> Vec<(String, String)> {
        let mut tiles: Vec<Tile> = self.ui.get_tiles().iter().filter(|tile| tile.index >= 0).collect();
        tiles.sort_by_key(|tile| tile.index);
        tiles.into_iter().map(|tile| (tile.name.to_string(), tile.note.to_string())).collect()
    }
}

#[test]
fn pictures_that_are_alike_come_in_groups() {
    let b = similar();
    b.with_key(Key::Control, Key::F5);
    b.until("groups", |b| b.names().len() == 4);
    assert_eq!(b.names(), ["a.png", "a small.png", "b.png", "b small.jpg"]);
    // One star in each group, and the size of the file and of the picture on every one.
    {
        use slint::Model;
        let tiles: Vec<_> = b.ui.get_tiles().iter().filter(|tile| tile.index >= 0).collect();
        assert!(tiles.iter().all(|tile| tile.best == (tile.note == "Best")), "{:?}", b.notes());
        assert!(tiles.iter().any(|tile| tile.best) && tiles.iter().all(|tile| !tile.size.is_empty()));
    }
    // Below them their folder; the pixels can be left out, what the note says stays.
    let first = |b: &Bench| b.ui.get_tiles().iter().find(|tile| tile.index == 1).unwrap();
    let label = b.ui.get_label();
    assert!(first(&b).folder.ends_with("from") && first(&b).place.ends_with("from"), "{}", first(&b).folder);
    assert!(first(&b).below.contains(" % · ") && first(&b).below.contains(" × "), "{}", first(&b).below);
    let old = b.app.st.borrow().settings.clone();
    assert!(options::take(&mut b.app.st.borrow_mut().settings, "dims", &Value::On(false)));
    b.app.settings_changed(&old);
    assert_eq!((first(&b).below, b.ui.get_label()), (first(&b).note, label));
    let notes = b.notes();
    assert_eq!((notes[0].1.as_str(), notes[2].1.as_str()), ("Best", "Best"));
    assert!(notes[1].1.ends_with(" %") && b.ui.get_alike() == 1, "{notes:?}");
    // Every group is a row of its own.
    let y = |i: usize| b.app.st.borrow().grid.arranged().tile(i).unwrap().y;
    assert!(y(0) == y(1) && y(2) > y(1));
    b.app.act("alike-others");
    assert_eq!(b.selected(), [1, 3]);
    b.key(Key::Delete);
    b.until("nothing alike is left", |b| {
        b.names().is_empty() && !b.files().contains(&"from/a small.png".into())
    });
    b.app.act("undo");
    b.until("back", |b| b.names().len() == 4);
    // Other folders are looked at in the same way; the button ends it.
    b.app.open_folder(b.dir.root(), folders::Way::New);
    b.until("with the one below", |b| b.names().len() == 5);
    b.app.act("alike-exact");
    b.until("the same files", |b| b.names().len() == 2);
    assert_eq!(b.notes()[1].1, "Same file");
    b.app.act("alike");
    b.until("the folder", |b| b.names().is_empty() && b.ui.get_alike() == 0);
    // (One line less for the folder, and now one for the pixels.)
    assert!((label - b.ui.get_label() - 2.0 * grid::LINE).abs() < 0.1, "{label} {}", b.ui.get_label());
}

#[test]
fn the_user_says_which_one_is_the_best() {
    let b = similar();
    b.with(Key::Control, "b");
    assert!(b.ui.get_toast().contains("Ctrl+F5"), "there are no groups yet");
    b.with_key(Key::Control, Key::F5);
    b.until("groups", |b| b.names().len() == 4);
    assert_eq!(b.names()[..2], ["a.png", "a small.png"]);
    b.click(b.tile(1), LEFT);
    b.with(Key::Control, "b");
    b.until("it is the first one", |b| b.names()[..2] == ["a small.png", "a.png"]);
    assert_eq!(b.notes()[0].1, "Chosen by you");
    b.until("and still the current one", |b| b.selected() == [0]);
    b.app.act("alike-others");
    assert_eq!(b.selected(), [1, 3]);
    // It is remembered, and goes along with a new name.
    let known = || marks::Marks::open(&b.dir.path("data/best.json")).all().clone();
    assert!(known().contains(&b.dir.path("from/a small.png")));
    let (was, now) = (b.dir.path("from/a small.png"), b.dir.path("from/a tiny.png"));
    b.app.marks_follow(&[crate::ops::Back::Move { now: now.clone(), was: was.clone() }], false);
    assert!(known().contains(&now) && !known().contains(&was));
    b.app.marks_follow(&[crate::ops::Back::Move { now, was }], true);
    // While comparing another one takes its place, and once more takes the choice back.
    b.click(b.tile(0), LEFT);
    b.key(Key::F8);
    let shown = |b: &Bench, name: &str| b.ui.get_compared().iter().find(|one| one.name == name).unwrap();
    assert!(!shown(&b, "a small.png").can_be_best && shown(&b, "a.png").can_be_best);
    let place = b.ui.get_compared().iter().position(|one| one.name == "a.png").unwrap();
    b.app.compare_best(place as i32);
    b.until("the other one", |b| shown(b, "a.png").note == "Chosen by you");
    assert_eq!(known().len(), 1);
    b.app.compare_activate(place as i32);
    b.text("b");
    b.until("the program decides again", |b| shown(b, "a.png").note == "Best");
    assert!(known().is_empty());
}

#[test]
fn a_turned_copy_and_a_search_from_outside() {
    let b = similar();
    let copy = image::DynamicImage::ImageRgb8(drawing(2, 200)).rotate90();
    copy.save(b.dir.path("from/b turned.jpg")).unwrap();
    b.app.plan_index();
    b.until("one more", |b| b.app.st.borrow().index.printed == 7);
    b.with_key(Key::Control, Key::F5);
    // (The folder itself has five pictures, too, as long as the new one is not noticed.)
    b.until("groups", |b| {
        b.names().len() == 5
            && b.names().contains(&"b turned.jpg".into())
            && !b.names().contains(&"alone.png".into())
    });
    let notes = b.notes();
    let note = |name: &str| notes.iter().find(|(known, _)| known == name).unwrap().1.clone();
    assert!(note("b turned.jpg").ends_with(" %, turned"), "{notes:?}");
    assert!(note("b small.jpg").ends_with(" %"), "{notes:?}");
    // Compared, it lies like the best one; its file is not touched.
    let before = std::fs::read(b.dir.path("from/b turned.jpg")).unwrap();
    let place = b.names().iter().position(|name| name == "b turned.jpg").unwrap();
    b.click(b.tile(place), LEFT);
    b.key(Key::F8);
    let shown = |b: &Bench, name: &str| b.ui.get_compared().iter().find(|one| one.name == name);
    b.until("turned back", |b| shown(b, "b turned.jpg").is_some_and(|one| one.turned == 90));
    let size = shown(&b, "b turned.jpg").unwrap().picture.size();
    assert!(size.width > size.height, "{size:?}");
    b.until("the others as they are", |b| {
        b.ui.get_compared().iter().all(|one| one.picture.size().width >= 200)
    });
    assert!(b.ui.get_compared().iter().all(|one| one.turned == 0 || one.name == "b turned.jpg"));
    assert_eq!(std::fs::read(b.dir.path("from/b turned.jpg")).unwrap(), before);
    b.key(Key::Escape);
    // From the command line, in one folder and everywhere.
    let search = |folder: Option<&str>, text: &str| {
        let folder = folder.map(|folder| b.dir.path(folder));
        b.app.tell.tell(News::Search(Search { folder, text: text.into() }));
    };
    search(Some("to"), "again");
    b.until("in this folder", |b| b.names() == ["a again.png"]);
    assert_eq!((b.ui.get_search_text().as_str(), b.ui.get_alike()), ("again", 0));
    assert_eq!(b.app.st.borrow().folder, b.dir.path("to"));
    // (After a moment "Reading the folder" would come.)
    let start = std::time::Instant::now();
    b.until("a moment", |_| start.elapsed().as_millis() > 400);
    assert_eq!(b.ui.get_message(), "");
    search(None, "small");
    b.until("everywhere", |b| b.names().len() == 2 && b.ui.get_search_everywhere());
}

#[test]
fn like_this_one_and_what_the_settings_keep() {
    let b = similar();
    b.app.open_folder(b.dir.root(), folders::Way::New);
    b.app.act("alike");
    b.until("groups", |b| b.names().len() == 5);
    let place = b.app.st.borrow().grid.place_of(&b.dir.path("from/a small.png")).unwrap();
    b.click(b.tile(place), LEFT);
    b.with_key(Key::Control, Key::F6);
    b.until("like it", |b| b.ui.get_alike() == 2 && b.names().len() == 3);
    assert_eq!((b.names()[0].as_str(), b.notes()[0].1.as_str()), ("a small.png", "This one"));
    b.until("still current", |b| b.app.st.borrow().grid.pick.focus() == Some(0));
    b.app.act("alike-end");
    // One stays, and nothing goes out of a protected folder.
    {
        let settings = &mut b.app.st.borrow_mut().settings;
        settings.keep_one = true;
        settings.protected = vec![b.dir.path("to")];
    }
    b.app.act("alike");
    b.until("groups", |b| b.names().len() == 5);
    let files: Vec<PathBuf> = b.app.st.borrow().grid.files.iter().map(|f| f.path.clone()).collect();
    let left = b.app.guarded(files);
    assert!(
        !left.contains(&b.dir.path("to/a again.png")) && !left.contains(&b.dir.path("from/b.png")),
        "{left:?}"
    );
    assert_eq!(left.len(), 3);
}

#[test]
fn comparing_and_the_worse_one_goes() {
    let b = similar();
    b.key(Key::F8);
    assert_eq!(b.ui.get_compared().row_count(), 0, "nothing is chosen");
    b.app.act("alike");
    b.until("groups", |b| b.names().len() == 4);
    b.click(b.tile(3), LEFT);
    b.key(Key::F8);
    assert_eq!(
        b.ui.get_compared().iter().map(|p| p.name.to_string()).collect::<Vec<_>>(),
        ["b.png", "b small.jpg"]
    );
    b.until("large", |b| b.ui.get_compared().iter().all(|p| p.picture.size().width >= 200));
    b.key(Key::RightArrow);
    assert_eq!(b.ui.get_compare_active(), 1);
    b.key(Key::Delete);
    b.until("gone", |b| !b.files().contains(&"from/b small.jpg".into()));
    assert_eq!(b.ui.get_compared().row_count(), 0);
    // Out of a folder: the selected ones.
    b.app.act("alike-end");
    b.until("the folder", |b| b.names().len() == 4);
    b.app.act("all");
    b.key(Key::F8);
    assert_eq!(b.ui.get_compared().row_count(), 4);
    b.key(Key::Escape);
    assert_eq!(b.ui.get_compared().row_count(), 0);
}

/// Three photos of a camera, the first one is known to photo-describe.
fn photos() -> (Bench, PathBuf) {
    let b = bench(0);
    let photo = exoimage_core::test_fixtures::camera_file(image::ImageFormat::Jpeg, 1);
    for name in ["a", "b", "c"] {
        b.dir.file(&format!("from/{name}.jpg"), &photo);
    }
    b.until("the photos", |b| b.names().len() == 3);
    let db = crate::describe::tests::database(&b.dir.path("pd"), &b.dir.path("from/a.jpg"));
    b.app.st.borrow_mut().settings.describe_file = Some(db.clone());
    b.app.plan_describe();
    (b, db)
}

impl Bench {
    fn values(&self, name: &str) -> crate::notes::Values {
        crate::notes::Values::of_file(&self.dir.path(name))
    }

    /// Like typing it into the window.
    fn fill(&self, change: impl FnOnce(&mut NotesForm)) {
        let mut form = self.ui.get_notes_form();
        change(&mut form);
        self.ui.set_notes_form(form);
        self.app.notes_edited();
    }
}

#[test]
fn stars_by_one_click_for_all_that_are_selected() {
    let (b, _) = photos();
    b.click(b.tile(0), LEFT);
    b.app.act("all");
    b.ui.invoke_rated(4);
    b.until("written", |b| {
        ["a", "b", "c"].iter().all(|n| b.values(&format!("from/{n}.jpg")).rating == Some(4))
    });
    b.until("seen in the sidebar", |b| b.ui.get_about().stars == 4);
    b.until("said", |b| b.ui.get_can_undo() && b.ui.get_work() == 0);
    b.app.act("undo");
    b.until("undone", |b| b.values("from/c.jpg").rating != Some(4));
}

#[test]
fn what_the_ai_wrote_stands_in_the_sidebar() {
    let (b, db) = photos();
    let more = rusqlite::Connection::open(&db).unwrap();
    more.execute_batch(
        "ALTER TABLE photos ADD COLUMN description2 TEXT; ALTER TABLE photos ADD COLUMN cats TEXT;
         ALTER TABLE photos ADD COLUMN kind TEXT; ALTER TABLE photos ADD COLUMN people INTEGER;
         ALTER TABLE photos ADD COLUMN quality TEXT; ALTER TABLE photos ADD COLUMN issues TEXT;
         ALTER TABLE photos ADD COLUMN sensitive TEXT; ALTER TABLE photos ADD COLUMN ocr_text TEXT;
         ALTER TABLE photos ADD COLUMN burst_seq INTEGER; ALTER TABLE photos ADD COLUMN burst_best INTEGER;
         UPDATE photos SET lang2 = 'en', description2 = 'A dog runs', tags2 = 'dog;running', cats = 'beach;day',
             kind = 'photo', people = 2, quality = 'poor', issues = 'tilted', sensitive = 'bank_card', place_src = 'model',
             ocr_text = 'STRAND', burst_seq = 3, burst_best = 1;",
    )
    .unwrap();
    b.click(b.tile(1), LEFT);
    b.until("nothing about this one", |b| b.ui.get_about().ai_state == 2);
    b.click(b.tile(0), LEFT);
    b.until("read", |b| b.ui.get_about().ai_state == 1);
    let about = b.ui.get_about();
    assert_eq!((about.ai_title.as_str(), about.ai_description2.as_str()), ("Vizsla", "A dog runs"));
    let line = |name: &str| {
        let line = about.ai.iter().find(|line| line.name == name).unwrap_or_else(|| panic!("no {name}"));
        line.words.iter().map(|word| word.text.to_string()).collect::<Vec<_>>().join(" ")
    };
    assert_eq!(line("Tags"), "kutya futás 2024 július nyár");
    assert_eq!((line("Tags (en)"), line("Category")), ("dog running".into(), "beach day".into()));
    assert_eq!((line("Kind"), line("People")), ("photo".into(), "2".into()));
    assert_eq!((line("Quality"), line("Place")), ("poor tilted".into(), "Siófok (estimated)".into()));
    assert_eq!(
        (line("Personal data"), line("Series")),
        ("bank card".into(), "#7 picture 3 ★ the best one".into())
    );
    assert!(about.ai.iter().any(|line| line.text == "STRAND"));
    // Each of these words looks for the pictures that have the same.
    let queries: Vec<_> = about
        .ai
        .iter()
        .flat_map(|line| line.words.iter().map(|word| word.query).collect::<Vec<_>>())
        .collect();
    for query in ["tag:dog", "cat:beach", "quality:poor", "issue:tilted", "place:Siófok", "burst:7"] {
        assert!(queries.iter().any(|known| known == query), "{query}: {queries:?}");
    }
    assert_eq!(about.ai_from, 1, "only the database has it");
    // Without the database only what stands in the picture counts.
    b.app.st.borrow_mut().settings.describe_show = false;
    b.app.look_again();
    b.until("nothing without it", |b| b.ui.get_about().is_read && b.ui.get_about().ai_state != 1);
    b.ui.invoke_word_clicked("tag:dog".into());
    assert_eq!(b.ui.get_search_text(), "tag:dog");
}

#[test]
fn what_is_written_about_one_picture() {
    use crate::describe::tests::ask;
    let (b, db) = photos();
    b.click(b.tile(0), LEFT);
    b.press(Key::Control);
    b.send(WindowEvent::KeyPressed { text: "i".into() });
    b.release(Key::Control);
    assert!(b.ui.get_notes_open() && b.ui.get_notes_database() && b.ui.get_notes_differs());
    let form = b.ui.get_notes_form();
    assert_eq!((form.title.as_str(), form.place.as_str()), ("Vizsla", "46.9076, 18.0465"));
    assert!(form.tags.contains("kutya") && form.tags.contains("Siófok"), "{}", form.tags);
    b.fill(|form| form.taken = "tegnap".into());
    assert!(b.ui.get_notes_problem().contains("tegnap"));
    // (With a mistake in it nothing is saved.)
    b.ui.invoke_notes_save(0);
    assert!(b.ui.get_notes_open());
    b.fill(|form| {
        form.taken = "2024-07-16 08:00".into();
        form.title = "A vizsla".into();
    });
    let changes = b.ui.get_notes_changes();
    assert!(changes.contains("Vizsla → A vizsla") && b.ui.get_notes_problem().is_empty(), "{changes}");
    b.ui.invoke_notes_save(0);
    assert!(!b.ui.get_notes_open());
    b.until("in both", |b| b.values("from/a.jpg").title.as_deref() == Some("A vizsla"));
    b.until("done", |b| b.ui.get_work() == 0 && b.ui.get_about().ai_title == "A vizsla");
    let has = |b: &Bench, text: &str| b.ui.get_about().details.iter().any(|row| row.value == text);
    b.until("it stands in the file, too", |b| has(b, "A vizsla"));
    assert_eq!(ask(&db, "SELECT title || taken FROM photos"), "A vizsla2024:07:16 08:00:00");
    // Only into the picture.
    b.app.act("notes");
    b.wait(30);
    b.key(Key::Return);
    assert!(!b.ui.get_notes_open(), "Enter saves (here nothing changes)");
    b.until("done", |b| b.ui.get_work() == 0);
    b.app.act("notes");
    b.wait(30);
    b.send(WindowEvent::KeyPressed { text: "!".into() });
    assert_eq!(b.ui.get_notes_form().title, "A vizsla!");
    b.fill(|form| form.title = "Csak itt".into());
    b.ui.invoke_notes_save(2);
    b.until("written", |b| b.values("from/a.jpg").title.as_deref() == Some("Csak itt"));
    b.until("done", |b| b.ui.get_work() == 0);
    assert_eq!(ask(&db, "SELECT title FROM photos"), "A vizsla");
    // The fields of the file, if that is the right one.
    b.app.act("notes");
    assert_eq!(b.ui.get_notes_form().title, "A vizsla");
    b.ui.invoke_notes_from_file();
    assert_eq!(b.ui.get_notes_form().title, "Csak itt");
    b.key(Key::Escape);
    assert!(!b.ui.get_notes_open());
    b.app.act("undo");
    b.app.act("undo");
    b.until("both undone", |b| b.values("from/a.jpg").title.as_deref() == Some(""));
    b.until("done", |b| b.ui.get_work() == 0);
    assert_eq!(ask(&db, "SELECT title || taken FROM photos"), "Vizsla2024:07:15 14:03:22");
    // Where it goes, what is known goes, too.
    b.app.send(vec![b.dir.path("from/a.jpg")], &b.dir.path("to").to_string_lossy(), false);
    b.until("moved", |b| b.names().len() == 2);
    b.until("followed", |b| ask(&db, "SELECT path FROM photos") == b.dir.path("to/a.jpg").to_string_lossy());
}

#[test]
fn many_pictures_at_once() {
    let (b, _) = photos();
    b.app.act("all");
    b.app.act("notes");
    assert_eq!(b.ui.get_notes_count(), 3);
    let old = b.values("from/b.jpg").taken.unwrap();
    b.fill(|form| form.hours = "x".into());
    assert!(!b.ui.get_notes_problem().is_empty());
    b.fill(|form| {
        form.hours = "-1".into();
        form.add = "nyaralás, tó".into();
        form.artist = "not set".into();
        form.file_time = true;
    });
    let changes = b.ui.get_notes_changes();
    assert!(changes.contains("+nyaralás, +tó") && changes.contains("−1:00") && !changes.contains("not set"));
    b.ui.invoke_notes_save(0);
    b.until("written", |b| {
        ["a", "b", "c"]
            .iter()
            .all(|n| b.values(&format!("from/{n}.jpg")).tags.unwrap().contains(&"tó".into()))
    });
    b.until("done", |b| b.ui.get_work() == 0);
    let new = b.values("from/b.jpg");
    let hour = |text: &str| crate::notes::parsed(text).unwrap();
    assert_eq!(hour(&old) - hour(new.taken.as_deref().unwrap()), chrono::Duration::try_hours(1).unwrap());
    assert_eq!(work::file_day(&b.dir.path("from/b.jpg")), hour(new.taken.as_deref().unwrap()));
    // A search finds it without reading the folder again.
    b.app.watch_folder(b.dir.root(), true);
    b.app.search_for("tag:nyaralás");
    b.until("found", |b| b.names().len() == 3);
}

#[test]
fn new_names_and_folders_by_date() {
    let (b, _) = photos();
    b.click(b.tile(1), LEFT);
    b.app.act("all");
    b.key(Key::F2);
    assert!(b.ui.get_names_open());
    let ready = |b: &Bench| b.app.knows_all_dates();
    b.until("the dates", ready);
    let day = b.values("from/a.jpg").taken.unwrap()[..10].to_string();
    let form =
        NamesForm { pattern: "{date}_{hely}_{number}".into(), first: "5".into(), ..NamesForm::default() };
    b.ui.set_names_form(form);
    b.app.names_edited();
    let new: Vec<String> = b.ui.get_names_rows().iter().map(|row| row.new.to_string()).collect();
    assert_eq!(new, [format!("{day}_Siófok_005.jpg"), format!("{day}_006.jpg"), format!("{day}_007.jpg")]);
    b.ui.invoke_names_done();
    b.until("renamed", |b| b.names().first() == Some(&format!("{day}_006.jpg")));
    b.until("done", |b| b.ui.get_work() == 0);
    b.app.act("all");
    b.app.act("by-date");
    b.until("the dates", ready);
    let month = format!("{}/{}", &day[..4], &day[..7]);
    assert_eq!(b.ui.get_by_date_ways().row_data(0).unwrap(), month.as_str());
    assert_eq!(b.ui.get_by_date_rows().row_count(), 1);
    b.ui.set_by_date_folder(text_of(&b.dir.path("to")));
    b.ui.invoke_by_date_done(false);
    let there = |b: &Bench| b.files().iter().filter(|name| name.starts_with(&format!("to/{month}/"))).count();
    b.until("sorted", |b| there(b) == 3 && b.ui.get_work() == 0);
    b.app.act("undo");
    b.app.act("undo");
    b.until("all as it was", |b| {
        b.files().contains(&"from/a.jpg".into()) && b.names() == ["a.jpg", "b.jpg", "c.jpg"]
    });
    assert!(!b.dir.path(&format!("to/{}", &day[..4])).exists());
}

#[test]
fn all_fields_of_the_camera() {
    let (b, _) = photos();
    b.click(b.tile(1), LEFT);
    b.app.act("fields");
    assert!(b.ui.get_fields_open());
    let all = b.ui.get_fields_rows().row_count();
    b.ui.set_fields_filter("make".into());
    b.ui.invoke_fields_filtered();
    let rows = b.ui.get_fields_rows();
    assert!(rows.row_count() >= 1 && rows.row_count() < all);
    let make = rows.iter().find(|row| row.name == "Make").unwrap();
    b.ui.invoke_field_typed(make.field, "Exakta".into());
    b.ui.set_fields_filter("day".into());
    b.ui.set_fields_filter("".into());
    b.ui.invoke_fields_filtered();
    let taken = b.ui.get_fields_rows().iter().find(|row| row.name == "Taken").unwrap();
    b.ui.invoke_field_typed(taken.field, "2020.02.03 04:05".into());
    assert!(b.ui.get_fields_state().contains('2'), "{}", b.ui.get_fields_state());
    b.ui.invoke_fields_done();
    b.until("written", |b| b.values("from/b.jpg").taken.as_deref() == Some("2020-02-03 04:05:00"));
    b.until("done", |b| b.ui.get_work() == 0);
    let maker = || crate::index::details::read(&b.dir.path("from/b.jpg")).camera.unwrap_or_default();
    assert!(maker().contains("Exakta"), "{}", maker());
    b.app.act("undo");
    b.until("undone", |b| b.values("from/b.jpg").taken.as_deref() != Some("2020-02-03 04:05:00"));
    assert!(!maker().contains("Exakta"));
}

#[test]
fn without_extra_data() {
    let (b, _) = photos();
    b.app.act("all");
    b.app.act("clean");
    b.ui.invoke_clean_done(false, false);
    let empty = |b: &Bench, n: &str| b.values(&format!("from/{n}.jpg")).taken.as_deref() == Some("");
    b.until("cleaned", |b| ["a", "b", "c"].iter().all(|n| empty(b, n)) && b.ui.get_work() == 0);
    b.app.act("undo");
    b.until("undone", |b| ["a", "b", "c"].iter().all(|n| !empty(b, n)));
    // (A file that is just being put back is not empty either: only when the window has heard of it, all of them are there.)
    b.until("told", |b| !b.ui.get_can_undo() && b.ui.get_work() == 0 && b.names().len() == 3);
    // Copies: as if the folder was chosen in the dialog of the system.
    b.app.act("all");
    b.app.act("clean");
    b.ui.set_clean_open(false);
    b.app.clean_folder_chosen(&b.dir.path("to"));
    b.until("copies", |b| b.files().contains(&"to/c.jpg".into()) && b.ui.get_work() == 0);
    assert!(b.values("to/c.jpg").taken.as_deref() == Some("") && !empty(&b, "c"));
}

#[test]
fn smaller_files_and_the_originals_for_good() {
    let b = bench(1);
    let noise = |x: u32, y: u32| ((x * 7919 + y * 104_729) % 23) as u8;
    for name in ["x", "y"] {
        let picture = image::RgbImage::from_fn(400, 300, |x, y| {
            image::Rgb([(x / 2) as u8 + noise(x, y), (y / 2) as u8 + noise(y, x), 90 + noise(x, y)])
        });
        let file = std::fs::File::create(b.dir.path(&format!("from/{name}.jpg"))).unwrap();
        image::codecs::jpeg::JpegEncoder::new_with_quality(file, 97).encode_image(&picture).unwrap();
    }
    b.until("the pictures", |b| b.names().len() == 3);
    b.click(b.tile(1), LEFT);
    let size = |b: &Bench, name: &str| std::fs::metadata(b.dir.path(name)).unwrap().len();
    let old = size(&b, "from/x.jpg");
    b.app.act("shrink");
    assert_eq!(b.ui.get_shrink_selected(), 1);
    b.ui.set_shrink_form(ShrinkForm { scope: 1, lossy: true, quality: 70.0, ..ShrinkForm::default() });
    b.ui.invoke_shrink_scoped();
    b.until("counted", |b| b.ui.get_shrink_state().starts_with('2'));
    // The trial is only for looking at it.
    b.ui.invoke_shrink_trial();
    b.until("compared", |b| b.ui.get_compared().row_count() == 2);
    assert!(b.ui.get_compare_trial() && b.ui.get_compared().row_data(1).unwrap().note == "Trial");
    b.key(Key::Delete);
    b.key(Key::Escape);
    assert!(b.ui.get_shrink_open() && b.ui.get_compared().row_count() == 0);
    assert_eq!(size(&b, "from/x.jpg"), old);
    b.ui.invoke_shrink_done();
    b.until("smaller", |b| b.ui.get_report_open());
    assert!(size(&b, "from/x.jpg") < old * 9 / 10 && size(&b, "from/y.jpg") < old);
    assert!(b.ui.get_report_title().starts_with('2') && b.ui.get_report_rows().row_count() == 0);
    b.until("seen in the sidebar", |b| b.ui.get_about().smaller.contains("70"));
    b.ui.set_report_open(false);
    b.app.act("undo");
    b.until("undone", |b| size(b, "from/x.jpg") == old && size(b, "from/y.jpg") == old);
    // Once more, and the originals go for good. (When the window has heard of it, too.)
    b.until("told", |b| !b.ui.get_can_undo() && b.names().len() == 3);
    b.click(b.tile(1), LEFT);
    b.app.act("shrink");
    b.until("counted", |b| b.ui.get_shrink_state().starts_with('1'));
    b.ui.invoke_shrink_done();
    b.until("smaller", |b| b.ui.get_report_open());
    b.ui.invoke_purge();
    assert!(b.ui.get_confirm_open());
    b.ui.invoke_confirmed(true);
    b.until("gone", |b| b.ui.get_toast().contains("deleted for good"));
    assert!(size(&b, "from/x.jpg") < old && b.app.journal.lock().unwrap().last().is_none());
}

/// Two pictures of a day at Lake Balaton, one of the winter in Erfurt, and two that know nothing.
fn dated() -> Bench {
    let b = indexed(4);
    let index = rusqlite::Connection::open(b.dir.path("data/index.db")).unwrap();
    for (name, taken, lat, lon) in [
        ("p0", "2024:07:15 14:03:22", 46.9, 18.05),
        ("p1", "2024:07:15 09:00:00", 46.9001, 18.0501),
        ("p2", "2023:12:24 18:00:00", 50.98, 11.03),
    ] {
        let change =
            "UPDATE images SET taken = ?1, lat = ?2, lon = ?3 WHERE path LIKE '%from/' || ?4 || '.png'";
        assert_eq!(index.execute(change, rusqlite::params![taken, lat, lon, name]).unwrap(), 1);
    }
    b
}

#[test]
fn the_calendar_shows_days_and_leads_to_their_pictures() {
    let b = dated();
    assert!(b.ui.get_has_calendar() && b.ui.get_page() == 0);
    b.app.act("calendar");
    b.until("counted", |b| b.ui.get_calendar_year_count() == 2);
    // It opens where the newest pictures are: July 2024 began on a Monday.
    assert_eq!(
        (b.ui.get_calendar_title().as_str(), b.ui.get_calendar_cells().row_count()),
        ("July 2024", 31)
    );
    let cell = b.ui.get_calendar_cells().row_data(14).unwrap();
    assert_eq!((cell.number, cell.count), (15, 2));
    b.until("its picture", |b| b.ui.get_calendar_cells().row_data(14).unwrap().picture.size().width > 0);
    // Nothing happens to pictures that nobody sees.
    b.key(Key::Delete);
    b.key(Key::F2);
    assert!(!b.ui.get_confirm_open() && b.names().len() == 4 && b.ui.get_page() == 1);
    b.key(Key::LeftArrow);
    assert_eq!(b.ui.get_calendar_title(), "June 2024");
    b.app.act("calendar-year");
    assert_eq!((b.ui.get_calendar_title().as_str(), b.ui.get_calendar_cells().row_count()), ("2024", 12));
    b.app.act("calendar-back");
    b.ui.invoke_calendar_cell_clicked(12);
    assert_eq!(b.ui.get_calendar_chosen_title(), "December 2023");
    assert_eq!(b.ui.get_calendar_strip().row_count(), 1);
    b.app.act("calendar-open");
    b.until("the picture of the winter", |b| b.names() == ["p2.png"]);
    assert_eq!((b.ui.get_page(), b.ui.get_search_text().as_str()), (0, "date:2023-12"));
    // The day once more, now with all that it has; Esc leads back without a search.
    b.app.act("calendar");
    b.ui.invoke_calendar_month_clicked(7);
    b.key(Key::Escape);
    assert_eq!(b.ui.get_page(), 0);
}

#[test]
fn the_map_gathers_pictures_and_leads_to_them() {
    let b = dated();
    crate::describing::geo::tests::small(&b.dir);
    std::fs::create_dir_all(b.dir.path("data/geo")).unwrap();
    std::fs::rename(b.dir.path("geo.db"), b.dir.path("data/geo/geo.db")).unwrap();
    b.app.act("map");
    b.until("drawn", |b| b.ui.get_map_picture().size().width > 0 && b.ui.get_map_bubbles().row_count() == 2);
    let bubble = b.ui.get_map_bubbles().row_data(0).unwrap();
    assert_eq!((bubble.count, b.ui.get_map_without()), (2, 2));
    b.ui.invoke_map_bubble_clicked(0);
    assert_eq!(b.ui.get_map_chosen_name(), "Siófok");
    assert_eq!(b.ui.get_map_chosen_about(), "2 pictures, 2024");
    // Dragged, the bubbles go with the map; the wheel makes it larger.
    b.ui.invoke_map_dragged(40.0, 0.0, false);
    assert_eq!(b.ui.get_map_drag_x(), 40.0);
    b.ui.invoke_map_dragged(40.0, 0.0, true);
    let moved = b.ui.get_map_bubbles().row_data(0).unwrap();
    assert!((moved.x - bubble.x - 40.0).abs() < 1.0 && b.ui.get_map_drag_x() == 0.0);
    b.ui.invoke_map_zoomed(1.0, moved.x, moved.y);
    let nearer = b.ui.get_map_bubbles().row_data(0).unwrap();
    assert!((nearer.x - moved.x).abs() < 1.0, "the place below the mouse stays");
    b.app.act("map-open");
    b.until("the pictures of the bubble", |b| b.names() == ["p0.png", "p1.png"]);
    assert!(b.ui.get_page() == 0 && b.ui.get_search_text().starts_with("map:"));
    // Without its extension there is no button, and the view closes.
    b.app.act("map");
    assert_eq!(b.ui.get_page(), 2);
    // (Which plugins are on belongs to all tests together: one that starts just now switches it on again.)
    let closed = (0..20).any(|_| {
        b.app.switch_plugin(crate::plugins::MAP, false);
        b.ui.get_page() == 0 && !b.ui.get_has_map() && b.ui.get_has_calendar()
    });
    assert!(closed);
    b.app.switch_plugin(crate::plugins::MAP, true);
    assert!(b.ui.get_has_map());
}

#[cfg(target_os = "linux")]
#[test]
fn an_extension_of_somebody_else_makes_a_new_picture() {
    let b = bench(2);
    let actions = crate::ops::offered(vec![crate::ops::action::tests::somebody(&b.dir)], "en");
    let send = |b: &Bench, n: usize, files: &[&str]| {
        let files = files.iter().map(|name| b.dir.path(name)).collect();
        b.app.worker.jobs.send(work::Job::Action { files, action: actions[n].clone() }).unwrap();
    };
    send(&b, 0, &["from/p0.png"]);
    b.until("the new one", |b| b.names() == ["p0 - Negative.png", "p0.png", "p1.png"]);
    b.until("told", |b| b.ui.get_toast() == "1 new picture beside the original");
    b.app.act("undo");
    b.until("undone", |b| b.names() == ["p0.png", "p1.png"]);
    // A text stands in a window of its own, for several pictures with their names.
    send(&b, 1, &["from/p0.png", "from/p1.png"]);
    b.until("the text", |b| b.ui.get_said_open());
    assert_eq!(b.ui.get_said_text(), "p0.png\n30 x 20\n\np1.png\n30 x 20");
    b.key(Key::Escape);
    assert!(!b.ui.get_said_open());
    // What did not work is said.
    send(&b, 2, &["from/p0.png"]);
    b.until("the reason", |b| b.ui.get_report_open());
    assert_eq!(b.ui.get_report_rows().row_data(0).unwrap().new, "no: p0.png");
}

/// How long a folder takes. Not part of the normal run:
/// `BENCH_FOLDER=... cargo test --release -- --ignored --nocapture how_fast`
#[test]
#[ignore]
fn how_fast() {
    let Some(folder) = std::env::var_os("BENCH_FOLDER").map(PathBuf::from) else { return };
    let _ = slint::platform::set_platform(Box::new(NoScreen));
    for again in ["first time", "second time"] {
        let data = Temp::new();
        let cache = shared_store_for_tests();
        let start = Instant::now();
        let ui = MainWindow::new().unwrap();
        let target = Target { folder: Some(folder.clone()), picture: None };
        let bin = Arc::new(FolderBin(Temp::new()));
        let app = App::new(&ui, crate::keeps::in_one(data.root()), target, bin, Some(cache), Arc::new(|| {}));
        ui.window().set_size(PhysicalSize::new(1500, 900));
        ui.show().unwrap();
        let b = Bench { dir: data, ui, app };
        let seen = |b: &Bench| {
            let tiles: Vec<Tile> = b.ui.get_tiles().iter().filter(|t| t.index >= 0).collect();
            !tiles.is_empty() && tiles.iter().all(|t| t.state != 0)
        };
        let until = |what: &str, done: &dyn Fn(&Bench) -> bool| {
            while !done(&b) {
                slint::platform::update_timers_and_animations();
                b.app.take_news();
                std::thread::sleep(Duration::from_millis(2));
            }
            println!("{again}: {what} after {} ms", start.elapsed().as_millis());
        };
        let _ = b.ui.window().take_snapshot();
        until("names", &|b| !b.app.st.borrow().grid.files.is_empty());
        until("the first screen", &seen);
        until("all", &|b| {
            let (done, all) = b.app.loader().progress();
            all > 0 && done == all
        });
    }
}

fn shared_store_for_tests() -> Arc<dyn Cache> {
    Arc::new(SharedStore::at(std::env::temp_dir().join("exoimagebrowser-bench-thumbs")))
}

/// A picture that moves plays while the mouse rests on it, and stops when the mouse goes.
#[test]
fn a_moving_picture_plays_under_the_mouse() {
    let b = bench(2);
    // (Two pictures of one pixel, 0.1 seconds each.)
    let mut gif: Vec<u8> = b"GIF89a\x01\x00\x01\x00\x80\x00\x00\x00\x00\x00\xff\xff\xff".to_vec();
    for colour in [0x44, 0x4c] {
        gif.extend(b"!\xf9\x04\x00\x0a\x00\x00\x00,\x00\x00\x00\x00\x01\x00\x01\x00\x00\x02\x02");
        gif.extend([colour, 0x01, 0x00]);
    }
    gif.push(b';');
    std::fs::write(b.dir.path("from/a.gif"), gif).unwrap();
    b.until("it is there", |b| b.app.st.borrow().grid.files.iter().any(|file| file.name() == "a.gif"));
    let at = |b: &Bench| b.app.st.borrow().grid.files.iter().position(|file| file.name() == "a.gif").unwrap();
    let playing = |b: &Bench| b.ui.global::<Playing>().get_index();
    let place = b.tile(at(&b));
    b.go(place);
    b.until("it plays", |b| playing(b) == at(b) as i32);
    let pixel = |b: &Bench| b.ui.global::<Playing>().get_picture().to_rgba8().unwrap().as_slice()[0].r;
    let first = pixel(&b);
    b.until("the other picture", |b| pixel(b) != first);
    b.until("and again", |b| pixel(b) == first);
    b.go(b.tile((at(&b) + 1) % 3));
    assert_eq!(playing(&b), -1);
    b.app.st.borrow_mut().settings.hover_play = false;
    b.go(place);
    b.wait(900);
    assert_eq!(playing(&b), -1, "switched off");
}
