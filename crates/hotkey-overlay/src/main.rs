//! Hotkey Overlay: shows the cheat sheet of the current app while a key is held.

use std::process::ExitCode;

const USAGE: &str = "\
Usage: hotkey-overlay [--verbose] [install]

Shows the cheat sheet of the current app while the Peek key is held, and
the system cheat sheet while the System peek key is held.

Commands:
  install        Install this binary for the current user and start it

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

fn main() -> ExitCode {
    let mut verbose = false;
    let mut install = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-v" | "--verbose" => verbose = true,
            "install" => install = true,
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

    if install {
        return match self::install() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("Install failed: {error}");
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
fn install() -> Result<(), Box<dyn std::error::Error>> {
    hotkey_overlay_platform_kde::install()
}

#[cfg(not(target_os = "linux"))]
fn install() -> Result<(), Box<dyn std::error::Error>> {
    Err("This platform is not supported yet".into())
}

#[cfg(not(target_os = "linux"))]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    Err("This platform is not supported yet".into())
}
