//! Records the git commit for `--version` and embeds the Windows manifest.

use std::process::Command;

fn main() {
    embed_windows_manifest();
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let commit = git(&["rev-parse", "--short=12", "HEAD"]).unwrap_or_else(|| "unknown".to_owned());
    println!("cargo:rustc-env=HOTKEY_OVERLAY_COMMIT={commit}");
    // A new commit or a checkout moves HEAD or the branch it points to. Only
    // files that exist are watched: Cargo reruns on every build for a missing one.
    if let Some(git_dir) = git(&["rev-parse", "--absolute-git-dir"]) {
        let branch = git(&["symbolic-ref", "-q", "HEAD"]);
        let watched = ["HEAD", "packed-refs"]
            .into_iter()
            .map(str::to_owned)
            .chain(branch);
        for file in watched {
            let path = std::path::Path::new(&git_dir).join(file);
            if path.exists() {
                println!("cargo:rerun-if-changed={}", path.display());
            }
        }
    }
}

/// The manifest makes Windows leave scaling to the program (Per-Monitor V2).
fn embed_windows_manifest() {
    println!("cargo:rerun-if-changed=windows");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        embed_resource::compile("windows/hotkey-overlay.rc", embed_resource::NONE)
            .manifest_required()
            .expect("the manifest is embedded; it needs windres from mingw-w64");
    }
}
