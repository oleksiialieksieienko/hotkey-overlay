//! Reads the configuration folder again after it changes: `notify` (inotify)
//! reports each change, and ~300 ms after the last one in a burst the whole
//! folder is read again. No polling: the inotify thread blocks on the kernel
//! and the pause is a `calloop` timer.

use std::cell::{Cell, RefCell};
use std::path::Path;
use std::rc::Rc;
use std::time::{Duration, Instant};

use calloop::{
    LoopHandle,
    channel::{self, Sender},
    timer::{TimeoutAction, Timer},
};
use hotkey_overlay_core::{ConfigFolder, Event};
use notify::{Config, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};
use smithay_client_toolkit::reexports::client::QueueHandle;

use crate::wayland::State;

/// How long the folder has to stay unchanged before it is read again, so that
/// an editor's save or a sync's partial writes are read once, complete.
const PAUSE: Duration = Duration::from_millis(300);

/// Watches the folder of `config`, subfolders and symbolic links included, and
/// feeds what it reads into the core. The watch lasts as long as the returned
/// watcher; `None` when the folder cannot be watched, which is logged.
pub fn watch(
    config: ConfigFolder,
    handle: &LoopHandle<'static, State>,
    qh: &QueueHandle<State>,
) -> Option<RecommendedWatcher> {
    let dir = config.dir().to_owned();
    let (sender, changes) = channel::channel::<()>();
    let watcher = match start(&dir, sender.clone()) {
        Ok(watcher) => {
            // A change made since the folder was first read, before the watch
            // began, would otherwise wait for the next one.
            let _ = sender.send(());
            watcher
        }
        Err(e) => {
            log::warn!(
                "Changes in {} are not picked up until a restart: {e}",
                dir.display()
            );
            return None;
        }
    };

    let config = Rc::new(RefCell::new(config));
    // When to read the folder again; `None` while no change is waiting.
    let deadline: Rc<Cell<Option<Instant>>> = Rc::default();
    let timers = handle.clone();
    let qh = qh.clone();
    let inserted = handle.insert_source(changes, move |event, _, _| {
        let channel::Event::Msg(()) = event else {
            return;
        };
        let waiting = deadline.replace(Some(Instant::now() + PAUSE)).is_some();
        if waiting {
            // The timer already running moves on to the new deadline.
            return;
        }
        let (config, deadline, qh) = (config.clone(), deadline.clone(), qh.clone());
        let timer = Timer::from_duration(PAUSE);
        let inserted = timers.insert_source(timer, move |_, _, state| {
            let due = deadline.get().expect("a waiting change has a deadline");
            if Instant::now() < due {
                return TimeoutAction::ToInstant(due);
            }
            deadline.set(None);
            log::debug!("Reading the configuration folder again");
            let (settings, library) = config.borrow_mut().read();
            state.handle(Event::SettingsLoaded(settings), &qh);
            state.handle(Event::CheatSheetsLoaded(library), &qh);
            TimeoutAction::Drop
        });
        if let Err(e) = inserted {
            log::error!("Cannot wait to read the configuration folder: {}", e.error);
        }
    });
    if let Err(e) = inserted {
        log::warn!(
            "Cannot listen to changes in the configuration folder: {}",
            e.error
        );
        return None;
    }
    Some(watcher)
}

/// Starts watching `dir` recursively; each change sends a message on `sender`.
fn start(dir: &Path, sender: Sender<()>) -> notify::Result<RecommendedWatcher> {
    // Without access events: reading the files again would report them and
    // start another read.
    let config = Config::default()
        .with_event_kinds(EventKindMask::CORE)
        .with_follow_symlinks(true);
    let mut watcher = RecommendedWatcher::new(
        move |event: notify::Result<notify::Event>| match event {
            Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
            Ok(event) => {
                log::debug!("Changed: {:?} {:?}", event.kind, event.paths);
                // Fails only when the event loop is gone, at exit.
                let _ = sender.send(());
            }
            // Includes a queue overflow: read everything again to be sure.
            Err(e) => {
                log::warn!("Watching the configuration folder: {e}");
                let _ = sender.send(());
            }
        },
        config,
    )?;
    watcher.watch(dir, RecursiveMode::Recursive)?;
    Ok(watcher)
}
