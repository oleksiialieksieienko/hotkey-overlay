//! One instance at a time: the running program owns the well-known name
//! [`BUS_NAME`] on the session bus and serves a `Quit` method there. A new
//! process asks the old one to quit, waits until the name is free and takes it.

use std::{
    future::Future,
    sync::{Arc, Mutex},
    task::{Poll, Waker},
    time::Duration,
};

use futures_lite::{FutureExt, StreamExt};
use zbus::{
    Connection,
    fdo::{DBusProxy, RequestNameFlags, RequestNameReply},
    names::BusName,
};

/// The name the running instance owns.
pub const BUS_NAME: &str = crate::PORTAL_APP_ID;
const PATH: &str = crate::OBJECT_PATH;
/// Must match the `#[zbus::interface]` name below.
const INTERFACE: &str = "io.github.oleksiialieksieienko.HotkeyOverlay";

/// How long a new process waits for the old one to quit. Exiting may wait up
/// to a second for the KWin script to finish loading.
pub const QUIT_WAIT: Duration = Duration::from_secs(5);

type Error = Box<dyn std::error::Error + Send + Sync>;

/// Serves `Quit`.
struct Service {
    on_quit: Box<dyn Fn() + Send + Sync>,
}

#[zbus::interface(name = "io.github.oleksiialieksieienko.HotkeyOverlay")]
impl Service {
    fn quit(&self) {
        log::debug!("Asked to quit over D-Bus");
        (self.on_quit)();
    }
}

/// Takes `name` for this process, first asking the instance that owns it to
/// quit, and serves `Quit` there: it calls `on_quit`. The name is held until
/// `connection` closes.
pub async fn take_over(
    connection: &Connection,
    name: &str,
    on_quit: impl Fn() + Send + Sync + 'static,
    wait: Duration,
) -> Result<(), Error> {
    let service = Service {
        on_quit: Box::new(on_quit),
    };
    connection.object_server().at(PATH, service).await?;
    if try_own(connection, name).await? {
        return Ok(());
    }
    stop_running(connection, name, wait).await?;
    log::info!("Replaced the instance that was running");
    if try_own(connection, name).await? {
        Ok(())
    } else {
        Err(format!("{name} was taken by another process again").into())
    }
}

/// Requests `name` without queueing; tells whether this connection owns it.
async fn try_own(connection: &Connection, name: &str) -> Result<bool, Error> {
    match connection
        .request_name_with_flags(name, RequestNameFlags::DO_NOT_QUEUE)
        .await
    {
        Ok(reply) => Ok(matches!(
            reply,
            RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner
        )),
        Err(zbus::Error::NameTaken) => Ok(false),
        Err(e) => Err(e.into()),
    }
}

/// Asks the instance that owns `name` to quit and waits up to `wait` until it
/// has released the name; tells whether one was running.
pub async fn stop_running(
    connection: &Connection,
    name: &str,
    wait: Duration,
) -> Result<bool, Error> {
    let bus = DBusProxy::new(connection).await?;
    let name = BusName::try_from(name)?;
    // Subscribe before looking, so that the release cannot be missed.
    let mut changes = bus
        .receive_name_owner_changed_with_args(&[(0, name.as_str())])
        .await?;
    if !bus.name_has_owner(name.clone()).await? {
        return Ok(false);
    }
    // An instance already on its way out may be gone before it answers.
    if let Err(e) = connection
        .call_method(Some(name.clone()), PATH, Some(INTERFACE), "Quit", &())
        .await
    {
        log::debug!("Quit: {e}");
    }
    let released = async {
        while let Some(change) = changes.next().await {
            if change.args().is_ok_and(|a| a.new_owner().is_none()) {
                return true;
            }
        }
        false
    };
    let timeout = async {
        sleep(wait).await;
        false
    };
    if released.or(timeout).await {
        Ok(true)
    } else {
        Err(format!("The running instance did not quit within {wait:?}").into())
    }
}

/// Asks the running instance to quit, on the session bus; tells whether one
/// was running. Blocks.
pub fn stop() -> Result<bool, Error> {
    zbus::block_on(async {
        let connection = Connection::session().await?;
        stop_running(&connection, BUS_NAME, QUIT_WAIT).await
    })
}

/// Completes after `duration`, on a thread of its own: nothing else here has a timer.
fn sleep(duration: Duration) -> impl Future<Output = ()> {
    let shared = Arc::new(Mutex::new((false, None::<Waker>)));
    let timer = Arc::clone(&shared);
    std::thread::spawn(move || {
        std::thread::sleep(duration);
        let mut state = timer.lock().unwrap();
        state.0 = true;
        if let Some(waker) = state.1.take() {
            waker.wake();
        }
    });
    std::future::poll_fn(move |cx| {
        let mut state = shared.lock().unwrap();
        if state.0 {
            Poll::Ready(())
        } else {
            state.1 = Some(cx.waker().clone());
            Poll::Pending
        }
    })
}

#[cfg(test)]
mod tests {
    use std::{
        io::{BufRead, BufReader},
        process::{Child, Command, Stdio},
    };

    use super::*;

    const NAME: &str = "io.github.oleksiialieksieienko.HotkeyOverlay.Test";
    const WAIT: Duration = Duration::from_secs(2);

    /// A private session bus, so that the tests never reach the running program.
    struct Bus {
        daemon: Child,
        address: String,
    }

    impl Bus {
        fn start() -> Self {
            let mut daemon = Command::new("dbus-daemon")
                .args(["--session", "--nofork", "--print-address=1"])
                .stdout(Stdio::piped())
                .spawn()
                .expect("dbus-daemon");
            let mut address = String::new();
            BufReader::new(daemon.stdout.take().unwrap())
                .read_line(&mut address)
                .unwrap();
            Self {
                daemon,
                address: address.trim().to_owned(),
            }
        }

        fn connect(&self) -> Connection {
            zbus::block_on(zbus::connection::Builder::address(self.address.as_str()).build())
                .unwrap()
        }
    }

    impl Drop for Bus {
        fn drop(&mut self) {
            let _ = self.daemon.kill();
            let _ = self.daemon.wait();
        }
    }

    #[test]
    fn stopping_reports_that_nothing_runs() {
        let bus = Bus::start();
        let connection = bus.connect();

        let stopped = zbus::block_on(stop_running(&connection, NAME, WAIT)).unwrap();

        assert!(!stopped);
    }

    #[test]
    fn stopping_asks_the_running_instance_to_quit_and_waits_until_it_has() {
        let bus = Bus::start();
        let running = bus.connect();
        let (asked, quit) = std::sync::mpsc::channel();
        let on_quit = move || {
            let _ = asked.send(());
        };
        zbus::block_on(take_over(&running, NAME, on_quit, WAIT)).unwrap();
        // The running instance cleans up for a moment after it is asked.
        let exiting = std::thread::spawn(move || {
            quit.recv().unwrap();
            std::thread::sleep(Duration::from_millis(200));
            drop(running);
        });
        let other = bus.connect();

        let stopped = zbus::block_on(stop_running(&other, NAME, WAIT)).unwrap();

        assert!(stopped);
        exiting.join().unwrap();
        assert!(!zbus::block_on(stop_running(&other, NAME, WAIT)).unwrap());
    }

    #[test]
    fn a_new_instance_takes_the_place_of_the_running_one() {
        let bus = Bus::start();
        let old = bus.connect();
        let (asked, quit) = std::sync::mpsc::channel();
        let on_quit = move || {
            let _ = asked.send(());
        };
        zbus::block_on(take_over(&old, NAME, on_quit, WAIT)).unwrap();
        let exiting = std::thread::spawn(move || {
            quit.recv().unwrap();
            drop(old);
        });
        let new = bus.connect();

        zbus::block_on(take_over(&new, NAME, || {}, WAIT)).unwrap();

        exiting.join().unwrap();
        let owner = zbus::block_on(async {
            let bus = DBusProxy::new(&new).await.unwrap();
            bus.get_name_owner(NAME.try_into().unwrap()).await.unwrap()
        });
        assert_eq!(owner.as_str(), new.unique_name().unwrap().as_str());
    }

    #[test]
    fn an_instance_that_does_not_quit_in_time_is_an_error() {
        let bus = Bus::start();
        let stuck = bus.connect();
        zbus::block_on(take_over(&stuck, NAME, || {}, WAIT)).unwrap();

        let result = zbus::block_on(stop_running(
            &bus.connect(),
            NAME,
            Duration::from_millis(100),
        ));

        assert!(result.is_err());
    }
}
