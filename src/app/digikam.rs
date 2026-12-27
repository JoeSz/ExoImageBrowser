// digiKam gets the new descriptions and tags, too (src/describing/digikam.rs): some time after they were written, and only while
// it is closed. What is still to be done is kept in the settings, so it is not forgotten when this program is closed.

use super::work::News;
use super::App;
use crate::describe;
use crate::describing::digikam::{self, Changes, Why};
use slint::{ComponentHandle, TimerMode};
use std::rc::Rc;
use std::time::Duration;

/// So often is looked whether there is something to do.
const EVERY: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct Digikam {
    /// Texts written by this program, as counted when it was looked last.
    seen: u64,
    /// It is being written at the moment.
    working: bool,
    /// It has been said that digiKam has to be closed.
    told: bool,
}

/// How it went; None: photo-describe is writing.
pub type Went = Option<Result<Changes, Why>>;

impl App {
    pub(super) fn watch_digikam(self: &Rc<App>) {
        self.st.borrow_mut().digikam.seen = describe::written();
        let weak = Rc::downgrade(self);
        self.timers.digikam.start(TimerMode::Repeated, EVERY, move || {
            if let Some(app) = weak.upgrade() {
                app.look_after_digikam();
            }
        });
    }

    /// There are new texts.
    pub(super) fn for_digikam(&self) {
        let mut st = self.st.borrow_mut();
        if !st.settings.describe_digikam || st.settings.describe_digikam_left {
            return;
        }
        st.settings.describe_digikam_left = true;
        st.digikam.told = false;
        drop(st);
        self.save();
    }

    fn look_after_digikam(&self) {
        let written = describe::written();
        let quiet = std::mem::replace(&mut self.st.borrow_mut().digikam.seen, written) == written;
        if !quiet {
            // (The user is still at it: the next time.)
            return self.for_digikam();
        }
        let photos = {
            let mut st = self.st.borrow_mut();
            let wanted = st.settings.describe_digikam && st.settings.describe_digikam_left;
            if !wanted || st.digikam.working || st.describing.running.is_some() {
                return;
            }
            // (Only the usual one: a folder with a database of its own is not the business of digiKam.)
            let photos = super::search::describe_file(&st.settings);
            let photos = photos.unwrap_or_else(|| self.data.join("descriptions").join("photos.db"));
            st.digikam.working = true;
            photos
        };
        let tell = self.tell.clone();
        std::thread::spawn(move || {
            let go = || -> Went {
                let database = match digikam::find() {
                    Ok(Some(database)) if photos.is_file() => database,
                    Ok(_) => return Some(Ok(Changes::default())),
                    Err(why) => return Some(Err(why)),
                };
                let _alone = match describe::lock(&photos) {
                    Ok(alone) => alone?,
                    Err(error) => return Some(Err(Why::Other(error.to_string()))),
                };
                Some(digikam::sync(&database, &photos, &photos.with_file_name("digikam-backups")))
            };
            tell.tell(News::Digikam(go()));
        });
    }

    pub(super) fn digikam_told(&self, went: Went) {
        let text = {
            let mut st = self.st.borrow_mut();
            st.digikam.working = false;
            let (kind, detail) = match &went {
                None => return,
                Some(Err(Why::Running)) if st.digikam.told => return,
                Some(Err(Why::Running)) => (1, String::new()),
                Some(Ok(_)) => (0, String::new()),
                Some(Err(Why::Foreign)) => (2, String::new()),
                Some(Err(Why::Unknown(what))) => (3, what.clone()),
                Some(Err(Why::NotOurs)) => (4, String::new()),
                Some(Err(Why::Other(error))) => (5, error.clone()),
            };
            st.digikam.told = kind == 1;
            // (With another problem it would be the same again in half a minute; the next new text tries again.)
            st.settings.describe_digikam_left = kind == 1;
            (kind > 0).then_some((kind, detail))
        };
        self.save();
        if let Some((kind, detail)) = text {
            let ui = self.ui();
            let text = ui.global::<super::Tr>().invoke_digikam(kind, detail.into());
            self.toast(text, false);
        }
    }
}
