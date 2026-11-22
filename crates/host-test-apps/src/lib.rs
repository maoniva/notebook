//! Small apps that the hosts' tests run through each host's public interface.
//!
//! [`RecordingApp`] records every event its host sends it and answers with the requests a test gives;
//! [`DocumentApp`] holds one line of text as its text input document, for the hosts' text input.

mod document_app;
mod recording_app;

pub use document_app::DocumentApp;
pub use recording_app::RecordingApp;
