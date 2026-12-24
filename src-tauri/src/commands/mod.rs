//! What the interface can ask the app to do.

pub mod alerts;
pub mod captures;
pub mod detection;
pub mod history;

/// Shown to the user as it is.
pub type Result<T> = std::result::Result<T, String>;

fn readable(error: impl std::fmt::Display) -> String {
    error.to_string()
}
