# Zrima Rust SDK

Rust SDK for the Zrima recommendation engine. The crate embeds the compiled ONNX
scoring model (`models/zrima-scoring.onnx`) and executes it through ONNX Runtime
using `ort`. No Python runtime or Python package is required.

## Install

```toml
[dependencies]
zrima = { path = "../../sdks/rust" }
```

## Usage

```rust
use zrima::{
    domain::{UserProfile, Video},
    feed::FeedEngine,
    indexing::VideoIndex,
};

let engine = FeedEngine::new();
let index = VideoIndex::build(&videos);
let page = engine.generate(&user, &videos, &index, 20, 0, now);
```

Score directly with `Ranker::new()`, `Ranker::score`, and `Ranker::rank`. Pass
custom weights with `Ranker::with_weights(Weights { .. })` or
`FeedEngine::with_weights`. Load another graph with `Ranker::from_model_file` /
`Ranker::from_model_bytes`, and use the `try_*` methods (`try_score`,
`try_rank`, `try_generate`) when you want explicit `Result` error handling.

Model-load and inference errors are returned as `ZrimaError`.

## Test

```bash
cargo test
```

Tests compare scores, ranking, diversity optimization, feed pages, indexing,
profile processing, and metrics against `../../models/conformance.json`, the
fixture generated from the original Rust engine.
