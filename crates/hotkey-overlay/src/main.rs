//! Hotkey Overlay: shows the cheat sheet of the current app while a key is held.

// Without this Windows opens a console window with the program.
#![cfg_attr(windows, windows_subsystem = "windows")]

use std::process::ExitCode;

const USAGE: &str = "\
Usage: hotkey-overlay [--verbose] [COMMAND]

Shows the cheat sheet of the current app while the Peek key is held, and
the system cheat sheet while the System peek key is held.

Commands:
  install        Install this binary for the current user, start it now and
                 with every session, in place of the running copy; also
                 write the schemas, the skill for AI agents and, the first
                 time, the system cheat sheets to the configuration folder
  uninstall      Stop the running copy and remove the installed files;
                 settings and cheat sheets stay
  quit           Stop the running copy
  check          Check settings and cheat sheets without starting anything:
                 print each problem and exit with 1 if there are any
  apps           Print the App ids of the open apps, for `match` in a cheat
                 sheet

Options:
      --titles   With apps: also print the window titles, which may be private
  -v, --verbose  Log details, not only warnings and errors;
                 `check` keeps no log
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
    Check,
    Apps { titles: bool },
}

impl Command {
    /// For error messages.
    fn name(self) -> &'static str {
        match self {
            Self::Install => "Install",
            Self::Uninstall => "Uninstall",
            Self::Quit => "Quit",
            Self::Check => "Check",
            Self::Apps { .. } => "Apps",
        }
    }
}

fn main() -> ExitCode {
    // Anything but running the Overlay prints to the terminal.
    #[cfg(windows)]
    if std::env::args()
        .skip(1)
        .any(|arg| !matches!(arg.as_str(), "-v" | "--verbose"))
    {
        hotkey_overlay_platform_windows::attach_console();
    }
    let mut verbose = false;
    let mut command = None;
    let mut titles = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-v" | "--verbose" => verbose = true,
            "install" if command.is_none() => command = Some(Command::Install),
            "uninstall" if command.is_none() => command = Some(Command::Uninstall),
            "quit" if command.is_none() => command = Some(Command::Quit),
            "check" if command.is_none() => command = Some(Command::Check),
            "apps" if command.is_none() => command = Some(Command::Apps { titles: false }),
            "--titles" => titles = true,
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
    if titles {
        let Some(Command::Apps { titles }) = &mut command else {
            eprintln!("--titles works only with apps\n\n{USAGE}");
            return ExitCode::from(2);
        };
        *titles = true;
    }
    // `check` prints the problems itself; the log would repeat them.
    if !matches!(command, Some(Command::Check)) {
        init_log(verbose, command.is_none());
    }

    if let Some(command) = command {
        return match self::command(command) {
            Ok(code) => code,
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

/// Logs to stderr, or to a file on Windows while `running` the Overlay:
/// warnings and errors by default, details of this program with `--verbose`.
/// `RUST_LOG` overrides both.
fn init_log(verbose: bool, running: bool) {
    let mut builder = env_logger::Builder::new();
    builder.filter_level(log::LevelFilter::Warn);
    if verbose {
        for module in [
            "hotkey_overlay",
            "hotkey_overlay_core",
            "hotkey_overlay_platform_kde",
            "hotkey_overlay_platform_windows",
        ] {
            builder.filter_module(module, log::LevelFilter::Debug);
        }
    }
    #[cfg(windows)]
    if running {
        log_to_file(&mut builder);
    }
    #[cfg(not(windows))]
    let _ = running;
    builder.parse_default_env().init();
}

/// Sends the log and panics to the log file. Without the file the program still
/// works, and there is no other place to report that.
#[cfg(windows)]
fn log_to_file(builder: &mut env_logger::Builder) {
    use hotkey_overlay_platform_windows::{log_dir, log_file::LogFile};
    let Some(file) = log_dir().ok().and_then(|dir| LogFile::start(&dir).ok()) else {
        return;
    };
    builder.target(env_logger::Target::Pipe(Box::new(file)));
    std::panic::set_hook(Box::new(|panic| log::error!("{panic}")));
}

#[cfg(any(target_os = "linux", windows))]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    use hotkey_overlay_core::{ConfigFolder, Core, Event, System};
    let config_dir = config_dir()?;
    log::debug!(
        "Reading settings and cheat sheets from {}",
        config_dir.display()
    );
    let mut config = ConfigFolder::new(config_dir);
    let (settings, library) = config.read();
    #[cfg(windows)]
    let keys = settings.settings.windows;
    let mut core = Core::new(if cfg!(windows) {
        System::Windows
    } else {
        System::Kde
    });
    core.handle(Event::SettingsLoaded(settings));
    core.handle(Event::CheatSheetsLoaded(library));
    #[cfg(target_os = "linux")]
    return hotkey_overlay_platform_kde::run(core, config);
    #[cfg(windows)]
    return hotkey_overlay_platform_windows::run(core, config, keys);
}

/// Prints the problems in the configuration folder, one per line, or how many
/// files were checked if there are none.
fn check() -> Result<ExitCode, Box<dyn std::error::Error>> {
    let config_dir = config_dir()?;
    let checked = hotkey_overlay_core::check(&config_dir);
    for problem in &checked.problems {
        println!("{problem}");
    }
    if !checked.problems.is_empty() {
        return Ok(ExitCode::FAILURE);
    }
    let files = match checked.files {
        1 => "1 file".to_owned(),
        n => format!("{n} files"),
    };
    println!("No problems in {}: {files} checked", config_dir.display());
    Ok(ExitCode::SUCCESS)
}

#[cfg(target_os = "linux")]
use hotkey_overlay_platform_kde::config_dir;

#[cfg(windows)]
use hotkey_overlay_platform_windows::config_dir;

#[cfg(not(any(target_os = "linux", windows)))]
fn config_dir() -> Result<std::path::PathBuf, Box<dyn std::error::Error>> {
    Err("This platform is not supported yet".into())
}

#[cfg(target_os = "linux")]
fn command(command: Command) -> Result<ExitCode, Box<dyn std::error::Error>> {
    use hotkey_overlay_platform_kde as kde;
    match command {
        Command::Install => kde::install()?,
        Command::Uninstall => kde::uninstall()?,
        Command::Quit => kde::quit()?,
        Command::Check => return check(),
        Command::Apps { titles } => print!("{}", kde::apps(titles)?),
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(windows)]
fn command(command: Command) -> Result<ExitCode, Box<dyn std::error::Error>> {
    use hotkey_overlay_platform_windows as windows;
    match command {
        Command::Install => windows::install()?,
        Command::Uninstall => windows::uninstall()?,
        Command::Quit => windows::quit()?,
        Command::Check => return check(),
        Command::Apps { .. } => return Err("This command is not supported on Windows yet".into()),
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(not(any(target_os = "linux", windows)))]
fn command(command: Command) -> Result<ExitCode, Box<dyn std::error::Error>> {
    match command {
        Command::Check => check(),
        _ => Err("This platform is not supported yet".into()),
    }
}

#[cfg(not(any(target_os = "linux", windows)))]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    Err("This platform is not supported yet".into())
}
