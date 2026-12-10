use thiserror::Error;

/// Errors returned by Android execution backends.
#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error("runtime '{0}' is not available on this system")]
    Unavailable(String),

    #[error("external tool '{tool}' failed: {message}")]
    CommandFailed { tool: String, message: String },

    #[error("I/O error executing runtime command: {0}")]
    Io(#[from] std::io::Error),

    #[error("no compatible Android runtime was detected")]
    NoRuntimeFound,

    #[error("operation not supported by this runtime: {0}")]
    Unsupported(String),
}
