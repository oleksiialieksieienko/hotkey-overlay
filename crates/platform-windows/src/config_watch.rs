//! Reports changes in the configuration folder, found by `notify`
//! (`ReadDirectoryChangesW`). No polling: its thread sleeps until a change.

use std::path::Path;

use notify::{Config, EventKind, EventKindMask, RecommendedWatcher, RecursiveMode, Watcher};
use windows_sys::Win32::Foundation::HWND;
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

/// Watches `dir`, subfolders included, and posts `message` to `window` at each
/// change and once at the start. The watch lasts as long as the returned
/// watcher; `None` when the folder cannot be watched, which is logged.
pub fn watch(dir: &Path, window: HWND, message: u32) -> Option<RecommendedWatcher> {
    // A window handle is just a number, valid on every thread.
    let window = window as usize;
    let changed = move || {
        unsafe { PostMessageW(window as HWND, message, 0, 0) };
    };
    match start(dir, changed) {
        Ok(watcher) => {
            // A change made since the folder was first read, before the watch
            // began, would otherwise wait for the next one.
            changed();
            Some(watcher)
        }
        Err(e) => {
            log::warn!(
                "Changes in {} are not picked up until a restart: {e}",
                dir.display()
            );
            None
        }
    }
}

fn start(dir: &Path, changed: impl Fn() + Send + 'static) -> notify::Result<RecommendedWatcher> {
    let mut watcher = RecommendedWatcher::new(
        move |event: notify::Result<notify::Event>| match event {
            Ok(event) if matches!(event.kind, EventKind::Access(_)) => {}
            Ok(event) => {
                log::debug!("Changed: {:?} {:?}", event.kind, event.paths);
                changed();
            }
            // Read everything again to be sure.
            Err(e) => {
                log::warn!("Watching the configuration folder: {e}");
                changed();
            }
        },
        Config::default().with_event_kinds(EventKindMask::CORE),
    )?;
    // Windows opens the folder a junction leads to.
    watcher.watch(dir, RecursiveMode::Recursive)?;
    // But it does not follow junctions further down. Sharing only the Cheat
    // sheets is the likely case.
    let sheets = dir.join("cheat-sheets");
    if sheets.is_symlink()
        && let Err(e) = watcher.watch(&sheets, RecursiveMode::Recursive)
    {
        log::warn!(
            "Changes in {} are not picked up until a restart: {e}",
            sheets.display()
        );
    }
    Ok(watcher)
}
