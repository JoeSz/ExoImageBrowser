// The mouse on the pictures: left chooses and drags, right selects what it crosses, a rectangle from an empty place.

use super::{grid::image_of, App};
use crate::dirs::name_of;
use crate::layout::Rect;
use slint::{ComponentHandle, DataTransfer, Image, TimerMode};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::time::Duration;

/// So far the mouse may move and it is still a click.
const STILL: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mouse {
    None,
    /// On a picture; a drag may come out of it.
    Left {
        i: usize,
    },
    /// `last`: where the way was looked at up to now.
    Right {
        i: Option<usize>,
        start: (f32, f32),
        last: (f32, f32),
        moved: bool,
    },
    Box {
        start: (f32, f32),
        now: (f32, f32),
        moved: bool,
    },
}

impl App {
    pub(super) fn pointer(self: &Rc<App>, kind: i32, button: i32, x: f32, y: f32, ctrl: bool, shift: bool) {
        match (kind, button) {
            (0, 1) => self.left_down(x, y, ctrl, shift),
            (0, 2) => self.right_down(x, y),
            (0, 3) => self.go(-1),
            (0, 4) => self.go(1),
            (1, _) => self.moved(x, y),
            (2, _) => self.released(x, y, ctrl, shift),
            (3, _) => {
                self.cancelled();
            }
            _ => {}
        }
    }

    fn at(&self, x: f32, y: f32) -> Option<usize> {
        self.st.borrow().grid.arranged().at(x, y)
    }

    fn left_down(self: &Rc<App>, x: f32, y: f32, ctrl: bool, shift: bool) {
        let Some(i) = self.at(x, y) else {
            {
                let mut st = self.st.borrow_mut();
                st.grid.pick.rectangle_start(ctrl || shift);
                st.mouse = Mouse::Box { start: (x, y), now: (x, y), moved: false };
            }
            // Beyond the edge of the window the pictures scroll.
            let weak = Rc::downgrade(self);
            self.timers.edge.start(TimerMode::Repeated, Duration::from_millis(30), move || {
                if let Some(app) = weak.upgrade() {
                    app.scroll_at_edge();
                }
            });
            return;
        };
        // What a drag would take: the selected ones, or only this one when it is not selected.
        let (files, what) = {
            let mut st = self.st.borrow_mut();
            st.mouse = Mouse::Left { i };
            let places = if st.grid.pick.is_selected(i) {
                st.grid.pick.selected().iter().copied().collect()
            } else {
                vec![i]
            };
            let files = st.grid.paths(&places);
            let what = self.ui().global::<super::Tr>().invoke_pictures(files.len() as i32);
            let files = st.grid.with_raw(files);
            st.dragged = files.clone();
            (files, what)
        };
        let mut from = files.iter().map(|file| file.parent().unwrap_or(file).to_path_buf());
        let first = from.next().unwrap_or_default();
        // (Out of a search they may come from everywhere.)
        let source = if from.all(|other| other == first) { first } else { PathBuf::new() };
        self.load_drag(files, what, self.drag_image(i), (&source, &source));
    }

    /// Slint takes these along when the mouse moves on. `source`: the row of the tree it begins at, and the folder it all
    /// comes from.
    fn load_drag(
        &self,
        files: Vec<PathBuf>,
        what: slint::SharedString,
        picture: Image,
        source: (&Path, &Path),
    ) {
        let ui = self.ui();
        let drops = ui.global::<super::Drops>();
        drops.set_what(what);
        drops.set_source(super::text_of(source.0));
        drops.set_folder(source.0 != source.1);
        drops.set_source_name(super::text_of(source.1));
        drops.set_copies(self.st.borrow().settings.drag_copies);
        drops.set_picture(picture);
        let mut data = DataTransfer::default();
        data.set_file_paths(files);
        drops.set_load(data);
    }

    pub(super) fn grab_folder(&self, folder: &Path) {
        self.st.borrow_mut().dragged = vec![folder.to_path_buf()];
        let above = folder.parent().unwrap_or(folder);
        self.load_drag(vec![folder.to_path_buf()], name_of(folder).into(), Image::default(), (folder, above));
    }

    /// Not into the folder they are in; a folder also not into itself.
    pub(super) fn takes(&self, target: &str) -> bool {
        let st = self.st.borrow();
        let target = Path::new(target);
        !st.dragged.iter().any(|file| file.parent() == Some(target) || target.starts_with(file))
    }

    /// The small picture, smaller.
    fn drag_image(&self, i: usize) -> Image {
        let picture = self.st.borrow().grid.picture(i).and_then(|p| p.to_rgba8());
        let Some(picture) = picture else { return Image::default() };
        let whole =
            image::RgbaImage::from_raw(picture.width(), picture.height(), picture.as_bytes().to_vec());
        whole.map_or_else(Image::default, |whole| {
            let side = |n: u32| (n * 72 / whole.width().max(whole.height()).max(1)).max(1);
            image_of(&image::imageops::thumbnail(&whole, side(whole.width()), side(whole.height())))
        })
    }

    pub(super) fn drag_started(&self) {
        let mouse = std::mem::replace(&mut self.st.borrow_mut().mouse, Mouse::None);
        if let Mouse::Left { i } = mouse {
            let mut st = self.st.borrow_mut();
            if !st.grid.pick.is_selected(i) {
                st.grid.pick.click(i, false, false);
            }
        }
        self.ui().set_hover(-1);
        self.show();
    }

    pub(super) fn drag_finished(&self) {
        self.timers.spring.stop();
        let sprung = {
            let mut st = self.st.borrow_mut();
            st.dragged.clear();
            std::mem::take(&mut st.sprung)
        };
        // Folders that only opened on the way close again.
        if !sprung.is_empty() {
            sprung.iter().for_each(|folder| self.st.borrow_mut().tree.close(folder));
            self.show_tree();
        }
    }

    /// Dropped on a folder, on the bin or on "New folder".
    pub(super) fn dropped(self: &Rc<App>, target: &str, data: &DataTransfer, copy: bool) {
        self.timers.spring.stop();
        // (What it was dropped into stays open.)
        self.st.borrow_mut().sprung.retain(|folder| !Path::new(target).starts_with(folder));
        let own = self.st.borrow().dragged.clone();
        let files: Vec<PathBuf> = if own.is_empty() {
            data.file_paths().map(|paths| paths.map(|p| p.to_path_buf()).collect()).unwrap_or_default()
        } else {
            own
        };
        self.send(files, target, copy);
    }

    fn right_down(self: &Rc<App>, x: f32, y: f32) {
        let i = self.at(x, y);
        let here = (x, y);
        self.st.borrow_mut().mouse = Mouse::Right { i, start: here, last: here, moved: false };
        // Held without moving: the menu.
        self.later(&self.timers.long_press, 500, move |app| {
            if matches!(app.st.borrow().mouse, Mouse::Right { moved: false, .. }) {
                app.menu_at(i, x, y);
            }
        });
    }

    pub(super) fn menu_at(&self, i: Option<usize>, x: f32, y: f32) {
        {
            let mut st = self.st.borrow_mut();
            st.mouse = Mouse::None;
            if let Some(i) = i {
                st.grid.pick.step(i, false);
            }
        }
        self.show();
        self.stop_playing();
        self.ui().invoke_show_menu(x, y, i.is_some());
    }

    fn moved(self: &Rc<App>, x: f32, y: f32) {
        let far = |(sx, sy): (f32, f32)| (x - sx).hypot(y - sy) > STILL;
        let mouse = self.st.borrow().mouse;
        match mouse {
            Mouse::Left { .. } => {}
            Mouse::Right { i, start, last, moved } => {
                if !moved && !far(start) {
                    return;
                }
                self.timers.long_press.stop();
                let mut st = self.st.borrow_mut();
                let mut painting = moved && i.is_some();
                let mut first = i;
                if let (false, Some(i)) = (moved, i) {
                    st.grid.pick.paint_start(i);
                    painting = true;
                }
                // Everything on the way, also when the mouse was fast.
                let steps = ((x - last.0).hypot(y - last.1) / 8.0).ceil().max(1.0);
                for n in 1..=steps as i32 {
                    let part = n as f32 / steps;
                    let at = (last.0 + (x - last.0) * part, last.1 + (y - last.1) * part);
                    if let Some(i) = st.grid.arranged().at(at.0, at.1) {
                        if painting {
                            st.grid.pick.paint_over(i);
                        } else {
                            st.grid.pick.paint_start(i);
                            painting = true;
                            first = Some(i);
                        }
                    }
                }
                st.mouse = Mouse::Right { i: first, start, last: (x, y), moved: true };
                drop(st);
                self.show();
            }
            Mouse::Box { start, moved, .. } => {
                let moved = moved || far(start);
                self.st.borrow_mut().mouse = Mouse::Box { start, now: (x, y), moved };
                if moved {
                    self.draw_box(start, (x, y));
                }
            }
            Mouse::None => {
                let ui = self.ui();
                let i = self.at(x, y);
                ui.set_over_tile(i.is_some());
                if ui.get_hover() != i.map_or(-1, |i| i as i32) {
                    let summary = i.map(|i| self.st.borrow().grid.summary(i)).unwrap_or_default();
                    ui.set_hover_text(summary.into());
                    ui.set_hover(i.map_or(-1, |i| i as i32));
                    self.rests_on(i);
                }
            }
        }
    }

    fn draw_box(&self, start: (f32, f32), now: (f32, f32)) {
        let rect = Rect {
            x: start.0.min(now.0).max(0.0),
            y: start.1.min(now.1),
            width: (start.0 - now.0).abs(),
            height: (start.1 - now.1).abs(),
        };
        let ui = self.ui();
        ui.set_box_x(rect.x);
        ui.set_box_y(rect.y);
        ui.set_box_width(rect.width.max(1.0));
        ui.set_box_height(rect.height.max(1.0));
        {
            let mut st = self.st.borrow_mut();
            let hit = st.grid.arranged().within(rect);
            st.grid.pick.rectangle(&hit);
        }
        self.show();
    }

    fn scroll_at_edge(&self) {
        let mouse = self.st.borrow().mouse;
        let Mouse::Box { start, now, moved: true } = mouse else { return };
        let ui = self.ui();
        let (top, height) = (ui.get_top(), ui.get_view_height());
        let by = match now.1 - top {
            y if y > height - 20.0 => 16.0,
            y if y < 20.0 => -16.0,
            _ => return,
        };
        ui.invoke_go_to(top + by);
        // The mouse stays where it is, the pictures go on below it.
        let now = (now.0, now.1 + ui.get_top() - top);
        self.st.borrow_mut().mouse = Mouse::Box { start, now, moved: true };
        self.draw_box(start, now);
    }

    fn released(self: &Rc<App>, x: f32, y: f32, ctrl: bool, shift: bool) {
        self.timers.long_press.stop();
        self.timers.edge.stop();
        let mouse = std::mem::replace(&mut self.st.borrow_mut().mouse, Mouse::None);
        match mouse {
            Mouse::Left { i } => {
                let mut st = self.st.borrow_mut();
                st.dragged.clear();
                st.grid.pick.click(i, shift, ctrl);
            }
            Mouse::Right { i: Some(i), moved: false, .. } => {
                self.st.borrow_mut().grid.pick.right_click(i, shift)
            }
            Mouse::Right { i: None, moved: false, .. } => self.menu_at(None, x, y),
            Mouse::Right { .. } => self.st.borrow_mut().grid.pick.paint_end(),
            Mouse::Box { moved, .. } => {
                self.ui().set_box_width(0.0);
                let mut st = self.st.borrow_mut();
                if !moved {
                    st.grid.pick.rectangle(&[]);
                }
                st.grid.pick.paint_end();
            }
            Mouse::None => return,
        }
        self.show();
    }

    /// Esc, or the system took the mouse away. True: there was something to stop.
    pub(super) fn cancelled(&self) -> bool {
        self.timers.long_press.stop();
        self.timers.edge.stop();
        let mouse = std::mem::replace(&mut self.st.borrow_mut().mouse, Mouse::None);
        let stopped = matches!(mouse, Mouse::Box { .. } | Mouse::Right { moved: true, .. });
        if stopped {
            self.ui().set_box_width(0.0);
            self.st.borrow_mut().grid.pick.paint_cancel();
            self.show();
        }
        stopped
    }

    pub(super) fn double_clicked(self: &Rc<App>, x: f32, y: f32) {
        if self.at(x, y).is_some() {
            self.act("open");
        }
    }
}
