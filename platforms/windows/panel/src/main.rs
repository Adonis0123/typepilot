#![cfg_attr(not(test), windows_subsystem = "windows")]

#[cfg(windows)]
mod app;
#[cfg(windows)]
mod model;
#[cfg(any(windows, test))]
mod picker;
#[cfg(windows)]
mod settings;
#[cfg(windows)]
mod stats;
#[cfg(windows)]
mod visual;

#[cfg(windows)]
pub(crate) use app::{Controls, heading};

#[cfg(windows)]
fn main() -> impl std::process::Termination {
    app::run()
}

#[cfg(not(windows))]
fn main() {}
