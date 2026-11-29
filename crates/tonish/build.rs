//! The commit tonish was built from, when and in which profile, for the
//! settings' About area.

use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

fn main() {
    let git = |args: &[&str]| {
        Command::new("git")
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_owned())
    };
    let commit = git(&["rev-parse", "--short=10", "HEAD"]).unwrap_or_default();
    let dirty =
        git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    let built = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    println!("cargo:rustc-env=TONISH_COMMIT={commit}");
    println!("cargo:rustc-env=TONISH_DIRTY={dirty}");
    println!("cargo:rustc-env=TONISH_BUILT={built}");
    println!(
        "cargo:rustc-env=TONISH_PROFILE={}",
        std::env::var("PROFILE").unwrap_or_default()
    );
    // Without this list, cargo runs the script again only for a change in
    // this crate, which would leave the time and the commit stale after a
    // change to the other crates, the assets or git's HEAD and index.
    for path in [
        "src",
        "../engine/src",
        "../renderer/src",
        "../../assets",
        "../../.git/HEAD",
        "../../.git/index",
        "../../.git/refs/heads",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
}
