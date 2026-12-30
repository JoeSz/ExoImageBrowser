// The Ollama that was set up by us or by the viewer: started when it is needed, ended with this program. The plugin "local-ai" does it
// (plugins/local-ai/guard.rs): one order lasts as long as Ollama shall run, and if this program is gone, however that comes, it ends, too.

use crate::plugins::{self, LOCAL_AI};
use exoimage_core::setup::ollama::ADDRESS;
use exoimage_core::setup::running::answers;
use serde_json::Value;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::thread::JoinHandle;

/// The order that lasts.
struct Held {
    stop: Arc<AtomicBool>,
    order: JoinHandle<()>,
}

impl Held {
    fn end(self) {
        self.stop.store(true, Ordering::Relaxed);
        let _ = self.order.join();
    }
}

static HELD: Mutex<Option<Held>> = Mutex::new(None);

fn held() -> MutexGuard<'static, Option<Held>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Somebody answers at `ADDRESS`; if not, the one in `folder` is started, and it is waited for it. Not on the thread of the window.
pub fn make_sure(folder: &Path, models: &Path) -> Result<(), String> {
    // (Held until it answers: two that need it at the same moment start only one.)
    let mut now = held();
    if answers(ADDRESS) {
        return Ok(());
    }
    // (It has ended by itself.)
    now.take().into_iter().for_each(Held::end);
    let text = |path: &Path| path.to_string_lossy().into_owned();
    let set = vec![("folder", text(folder)), ("models", text(models))];
    let stop = Arc::new(AtomicBool::new(false));
    let (say, said) = channel::<Result<(), String>>();
    let (runs, cancelled) = (say.clone(), stop.clone());
    let other = move |message: &Value| {
        if message["type"] == "runs" {
            let _ = runs.send(Ok(()));
        }
    };
    let order = std::thread::spawn(move || {
        let went = plugins::order(LOCAL_AI, "ollama", set, cancelled, Some(Box::new(other)));
        let _ = say.send(went.map(|_| ()));
    });
    let went = said.recv().unwrap_or_else(|_| Err("the plugin has ended".into()));
    if went.is_ok() {
        *now = Some(Held { stop, order });
    }
    went
}

/// Ends what was started here; the Ollama of the user goes on.
pub fn end() {
    held().take().into_iter().for_each(Held::end);
}
