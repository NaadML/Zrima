//! Zrima Rust SDK.
//!
//! The scoring model is an embedded ONNX artifact (`models/zrima-scoring.onnx`)
//! executed with ONNX Runtime. No Python runtime is required. Indexing,
//! retrieval, ranking orchestration, diversity, pagination, profiling, and
//! metrics are implemented natively here and match the Python reference core
//! 1:1.

pub mod analytics;
pub mod domain;
pub mod error;
pub mod feed;
pub mod indexing;
pub mod optimization;
pub mod profiling;
pub mod ranking;
pub mod retrieval;

pub use error::{Result, ZrimaError};
