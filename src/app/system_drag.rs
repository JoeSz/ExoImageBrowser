// Windows and macOS: Slint keeps a drag inside its window. When the pointer leaves the window, the system's own drag
// takes over; and files that come from outside are told by the system, without a place.

use super::{App, MainWindow};
use slint::platform::WindowEvent as SlintEvent;
use slint::winit_030::{winit::event::WindowEvent, EventResult, WinitWindowAccessor};
use slint::{ComponentHandle, Timer};
use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;
use std::time::Duration;

/// The system does not say where the files were let go: how far the mouse is from the left edge of the window.
#[cfg(windows)]
fn mouse_in(window: &slint::Window) -> Option<f32> {
    use windows_sys::Win32::{Foundation::POINT, UI::WindowsAndMessaging::GetCursorPos};
    let mut mouse = POINT { x: 0, y: 0 };
    // SAFETY: `mouse` is there until the call is over.
    let known = unsafe { GetCursorPos(&mut mouse) } != 0;
    let left = window.with_winit_window(|window| window.inner_position())?.ok()?.x;
    known.then(|| (mouse.x - left) as f32 / window.scale_factor())
}

#[cfg(not(windows))]
fn mouse_in(_: &slint::Window) -> Option<f32> {
    None
}

pub fn install(ui: &MainWindow, app: &Rc<App>) {
    let app = Rc::downgrade(app);
    let busy = Rc::new(Cell::new(false));
    let coming: Rc<RefCell<Vec<PathBuf>>> = Rc::default();
    let weak = ui.as_weak();
    ui.window().on_winit_window_event(move |window, event| {
        let Some(app) = app.upgrade() else { return EventResult::Propagate };
        match event {
            WindowEvent::DroppedFile(path) => {
                // One event for each file; together they are one copy.
                coming.borrow_mut().push(path.clone());
                if coming.borrow().len() == 1 && !busy.get() {
                    let (app, coming) = (app.clone(), coming.clone());
                    let place = mouse_in(window);
                    Timer::single_shot(Duration::from_millis(50), move || {
                        let folder = app.folder_at(place).to_string_lossy().into_owned();
                        app.send(coming.take(), &folder, true);
                    });
                }
            }
            WindowEvent::CursorMoved { .. } | WindowEvent::CursorLeft { .. } => {
                let size = window.size();
                let outside = match event {
                    WindowEvent::CursorMoved { position, .. } => {
                        position.x < 0.0
                            || position.y < 0.0
                            || position.x >= f64::from(size.width)
                            || position.y >= f64::from(size.height)
                    }
                    _ => true,
                };
                let own = weak.upgrade().is_some_and(|ui| ui.global::<super::Drops>().get_own());
                let files = app.st.borrow().dragged.clone();
                if outside && own && !busy.get() && !files.is_empty() {
                    busy.set(true);
                    let (weak, busy, coming) = (weak.clone(), busy.clone(), coming.clone());
                    // Not inside of the event: the system's drag runs a loop of its own.
                    Timer::single_shot(Duration::ZERO, move || {
                        if let Some(ui) = weak.upgrade() {
                            hand_over(&ui, files);
                        }
                        // (Dropped back onto our own window: nothing to do.)
                        coming.borrow_mut().clear();
                        busy.set(false);
                    });
                }
            }
            _ => {}
        }
        EventResult::Propagate
    });
}

/// Outwards it is always a copy.
fn hand_over(ui: &MainWindow, files: Vec<PathBuf>) {
    // Ends Slint's own drag.
    ui.window().dispatch_event(SlintEvent::PointerExited);
    ui.window().with_winit_window(|window| {
        let item = drag::DragItem::Files(files);
        let result =
            drag::start_drag(window, item, drag::Image::Raw(vec![]), |_, _| {}, drag::Options::default());
        if let Err(error) = result {
            eprintln!("exoimagebrowser: dragging out does not work: {error}");
        }
    });
}
