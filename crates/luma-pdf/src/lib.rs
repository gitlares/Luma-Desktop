//! Shared document services. Export accepts only newly composed paragraphs.
//! No API in this crate writes back to an existing PDF.
#[cfg(feature = "export")]
pub mod export;
pub mod preview;
pub mod delivery;
mod protocol;
#[cfg(feature = "viewer")]
mod viewer;
#[cfg(feature = "viewer")]
pub use viewer::Viewer;
