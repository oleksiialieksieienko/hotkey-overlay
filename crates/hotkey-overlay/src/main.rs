//! Hotkey Overlay: shows the cheat sheet of the current app while a key is held.

use std::process::ExitCode;

const USAGE: &str = "\
Usage: hotkey-overlay [--verbose] [install | uninstall | quit]

Shows the cheat sheet of the current app while the Peek key is held, and
the system cheat sheet while the System peek key is held.

Commands:
  install        Install this binary for the current user, start it now and
                 with every session, in place of the running copy; also
                 write the schemas and, the first time, the system cheat
                 sheets to the configuration folder
  uninstall      Stop the running copy and remove the installed files;
                 settings and cheat sheets stay
  quit           Stop the running copy

Options:
  -v, --verbose  Log details, not only warnings and errors
  -V, --version  Show the version and the git commit
  -h, --help     Show this help";

const VERSION: &str = concat!(
    "hotkey-overlay ",
    env!("CARGO_PKG_VERSION"),
    " (",
    env!("HOTKEY_OVERLAY_COMMIT"),
    ")"
);

/// What to do instead of running the Overlay.
#[derive(Clone, Copy)]
enum Command {
    Install,
    Uninstall,
    Quit,
}

impl Command {
    /// For error messages.
    fn name(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::Uninstall => "Uninstall",
            Self::Quit => "Quit",
        }
    }
}

fn main() -> ExitCode {
    let mut verbose = false;
    let mut command = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-v" | "--verbose" => verbose = true,
            "install" if command.is_none() => command = Some(Command::Install),
            "uninstall" if command.is_none() => command = Some(Command::Uninstall),
            "quit" if command.is_none() => command = Some(Command::Quit),
            "-V" | "--version" => {
                println!("{VERSION}");
                return ExitCode::SUCCESS;
            }
            "-h" | "--help" => {
                println!("{USAGE}");
                return ExitCode::SUCCESS;
            }
            other => {
                eprintln!("Unknown argument: {other}\n\n{USAGE}");
                return ExitCode::from(2);
            }
        }
    }
    init_log(verbose);

    if let Some(command) = command {
        return match self::command(command) {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("{} failed: {error}", command.name());
                ExitCode::FAILURE
            }
        };
    }
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            log::error!("{error}");
            ExitCode::FAILURE
        }
    }
}

/// Logs to stderr: warnings and errors by default, details of this program
/// with `--verbose`. `RUST_LOG` overrides both.
fn init_log(verbose: bool) {
    let mut builder = env_logger::Builder::new();
    builder.filter_level(log::LevelFilter::Warn);
    if verbose {
        for module in [
            "hotkey_overlay",
            "hotkey_overlay_core",
            "hotkey_overlay_platform_kde",
        ] {
            builder.filter_module(module, log::LevelFilter::Debug);
        }
    }
    builder.parse_default_env().init();
}

#[cfg(target_os = "linux")]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    use hotkey_overlay_core::{ConfigFolder, Core, Event, System};
    let config_dir = hotkey_overlay_platform_kde::config_dir()?;
    log::debug!(
        "Reading settings and cheat sheets from {}",
        config_dir.display()
    );
    let mut config = ConfigFolder::new(config_dir);
    let (settings, library) = config.read();
    let mut core = Core::new(System::Kde);
    core.handle(Event::SettingsLoaded(settings));
    core.handle(Event::CheatSheetsLoaded(library));
    hotkey_overlay_platform_kde::run(core, config)
}

#[cfg(target_os = "linux")]
fn command(command: Command) -> Result<(), Box<dyn std::error::Error>> {
    use hotkey_overlay_platform_kde as kde;
    match command {
        Command::Install => kde::install(),
        Command::Uninstall => kde::uninstall(),
        Command::Quit => kde::quit(),
    }
}

#[cfg(not(target_os = "linux"))]
fn command(_: Command) -> Result<(), Box<dyn std::error::Error>> {
    Err("This platform is not supported yet".into())
}

#[cfg(not(target_os = "linux"))]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    Err("This platform is not supported yet".into())
}
