//! Spawn the standalone sibling in a build or the installed Luma Terminal.
use std::process::Command;

pub fn run(args: &[&str]) {
    let program = std::env::current_exe()
        .map(|p| p.with_file_name("luma-terminal"))
        .ok()
        .filter(|p| p.is_file())
        .unwrap_or_else(|| "luma-terminal".into());
    if let Err(error) = Command::new(program).args(args).status() {
        eprintln!("Luma Terminal: {error}");
    }
}

pub fn update() {
    run(&[
        "--title",
        super::ui().software_update.trim_end_matches('…'),
        "--",
        super::UPDATER,
    ]);
}
