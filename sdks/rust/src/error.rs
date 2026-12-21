use std::fmt;

/// Errors surfaced by the Zrima SDK.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ZrimaError {
    /// The ONNX model or ONNX Runtime environment could not be loaded.
    ModelLoad(String),
    /// ONNX Runtime inference failed.
    Inference(String),
    /// A model file could not be read.
    Io(String),
}

impl fmt::Display for ZrimaError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ModelLoad(message) => write!(f, "zrima model load error: {message}"),
            Self::Inference(message) => write!(f, "zrima inference error: {message}"),
            Self::Io(message) => write!(f, "zrima io error: {message}"),
        }
    }
}

impl std::error::Error for ZrimaError {}

pub type Result<T> = std::result::Result<T, ZrimaError>;
