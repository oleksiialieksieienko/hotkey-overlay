//! Locking the screen, from the `ActiveChanged` signal of
//! `org.freedesktop.ScreenSaver`, which KDE's screen locker sends on the
//! session bus when the screen gets locked or unlocked. No polling: the signal
//! wakes the task.

use calloop::channel::Sender;
use futures_lite::StreamExt;

type Error = Box<dyn std::error::Error + Send + Sync>;

#[zbus::proxy(
    interface = "org.freedesktop.ScreenSaver",
    default_service = "org.freedesktop.ScreenSaver",
    default_path = "/org/freedesktop/ScreenSaver"
)]
trait ScreenSaver {
    #[zbus(signal)]
    fn active_changed(&self, active: bool) -> zbus::Result<()>;
}

/// Sends `()` every time the screen gets locked, until the signal stops.
/// Without the signal the program works on, but an Overlay toggled on stays
/// over the lock screen; that is logged.
pub async fn run(locked: Sender<()>) {
    if let Err(e) = listen(&locked).await {
        log::warn!("Locking the screen will not hide the Overlay: {e}");
    }
}

async fn listen(locked: &Sender<()>) -> Result<(), Error> {
    let connection = zbus::Connection::session().await?;
    let proxy = ScreenSaverProxy::new(&connection).await?;
    let mut changes = proxy.receive_active_changed().await?;
    while let Some(change) = changes.next().await {
        if change.args()?.active {
            log::debug!("Screen locked");
            if locked.send(()).is_err() {
                // The event loop is gone: the program is exiting.
                return Ok(());
            }
        }
    }
    Err("the screen locker stopped sending signals".into())
}
