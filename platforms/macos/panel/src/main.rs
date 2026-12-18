#[cfg(target_os = "macos")]
mod app;
#[cfg(target_os = "macos")]
mod model;
#[cfg(target_os = "macos")]
mod picker;
#[cfg(any(target_os = "macos", test))]
mod settings;
#[cfg(target_os = "macos")]
mod stats;
#[cfg(target_os = "macos")]
mod visual;

#[cfg(target_os = "macos")]
pub(crate) use app::{Controls, heading};

#[cfg(target_os = "macos")]
fn main() -> impl std::process::Termination {
    app::run()
}

#[cfg(not(target_os = "macos"))]
fn main() {}
