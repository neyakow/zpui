//! Rendering errors shared by all backends.

/// Errors reported by draw validation or a graphics backend.
#[derive(Debug, thiserror::Error)]
pub enum RenderError {
    /// A draw command is malformed.
    #[error("invalid draw command at index {index}: {reason}")]
    InvalidCommand {
        /// Position in the draw list.
        index: usize,
        /// Reason the command was rejected.
        reason: &'static str,
    },
    /// `PushClip` and `PopClip` calls are not balanced.
    #[error("unbalanced clip stack")]
    UnbalancedClipStack,
    /// The viewport or scale factor is invalid.
    #[error("invalid viewport: {0}")]
    InvalidViewport(&'static str),
    /// A resource handle is unknown or already destroyed.
    #[error("invalid resource: {0}")]
    InvalidResource(&'static str),
    /// Resource creation failed.
    #[error("resource creation failed: {0}")]
    ResourceCreationFailed(String),
    /// No frame is active for submission.
    #[error("no active frame")]
    FrameNotActive,
    /// The GPU device was lost or is unusable.
    #[error("device lost: {0}")]
    DeviceLost(String),
    /// Backend-specific failure, translated into a backend-neutral message.
    #[error("renderer backend error: {0}")]
    Backend(String),
}
