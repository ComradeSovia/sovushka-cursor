#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(windows)]
#[path = "../../desktop.rs"]
mod services;

#[cfg(windows)]
mod platform;

#[cfg(windows)]
fn main() {
    platform::run();
}

#[cfg(not(windows))]
fn main() {
    eprintln!(
        "This companion uses the native Windows desktop. Run cargo test for portable checks."
    );
}
