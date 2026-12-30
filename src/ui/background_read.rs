//! What a menu lists, read off the UI thread each time the menu opens: git takes tens of
//! milliseconds, more on a busy machine, and the window would stand still meanwhile.

use std::sync::{Arc, Mutex};
use std::thread;

use eframe::egui::{Id, Ui};

/// Where the last thing read is kept, for the menu and the thread reading the next.
type Slot<T> = Arc<Mutex<Option<Arc<T>>>>;

/// What `read` last returned for `id`, for a menu that is open. The first call since it opened
/// reads anew in the background; until that is in, the last time's, or `None` at first.
pub fn latest<T: Send + Sync + 'static>(
    ui: &Ui,
    id: Id,
    read: impl FnOnce() -> T + Send + 'static,
) -> Option<Arc<T>> {
    let (slot, asked) = ui.data_mut(|d| {
        let slot = d.get_temp_mut_or_default::<Slot<T>>(id).clone();
        (slot, std::mem::replace(d.get_temp_mut_or_default::<bool>(asked_id(id)), true))
    });
    if !asked {
        let (slot, ctx) = (slot.clone(), ui.ctx().clone());
        let spawned = thread::Builder::new().name("menu-read".into()).spawn(move || {
            let value = Arc::new(read());
            if let Ok(mut slot) = slot.lock() {
                *slot = Some(value);
            }
            ctx.request_repaint();
        });
        if let Err(err) = spawned {
            log::error!("Failed to read a menu's contents: {err}");
        }
    }
    slot.lock().ok()?.clone()
}

/// Call while the menu is closed, so that it reads anew when it opens.
pub fn closed(ui: &Ui, id: Id) {
    ui.data_mut(|d| d.remove::<bool>(asked_id(id)));
}

fn asked_id(id: Id) -> Id {
    id.with("asked")
}
