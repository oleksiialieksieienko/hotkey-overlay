//! Hotkey Overlay: shows the cheat sheet of the current app while a key is held.

use std::process::ExitCode;

const USAGE: &str = "\
Usage: hotkey-overlay [--verbose]

Shows the cheat sheet of the current app while the Peek key is held.

Options:
  -v, --verbose  Log details, not only warnings and errors
  -h, --help     Show this help";

fn main() -> ExitCode {
    let mut verbose = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "-v" | "--verbose" => verbose = true,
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
    hotkey_overlay_platform_kde::run(hotkey_overlay_core::Core::new())
}

#[cfg(not(target_os = "linux"))]
fn run() -> Result<(), Box<dyn std::error::Error>> {
    Err("This platform is not supported yet".into())
}
