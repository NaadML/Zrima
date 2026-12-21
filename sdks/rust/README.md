# Zrima Rust SDK

Rust SDK for the Zrima recommendation engine. The crate lives in `sdks/rust`
(`zrima`), not at the repository root; the root is a Cargo workspace that
includes it. The crate embeds the compiled ONNX scoring model
(`models/zrima-scoring.onnx`) and executes it through ONNX Runtime using `ort`.
No Python runtime or Python package is required.

## Install

The crate lives at `sdks/rust`. From another crate in this repository, such as
`examples/rust`:

```toml
[dependencies]
zrima = { path = "../../sdks/rust" }
```

From an application outside the repository, point `path` at the `sdks/rust`
directory of your checkout:

```toml
[dependencies]
zrima = { path = "/path/to/Zrima/sdks/rust" }
```

Or use a git dependency through the repository-root workspace:

```toml
[dependencies]
zrima = { git = "https://github.com/Fatuousnerd/Zrima.git", branch = "feat/python-core-onnx-sdks", package = "zrima" }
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
`Ranker::from_model_bytes`, and use the `try_*` methods (`try_new`,
`try_with_weights`, `try_score`, `try_rank`, `try_generate`) when you want
explicit `Result` error handling.

Model-load and inference errors are returned as `ZrimaError`.

## Runtime and session reuse

The embedded model's ONNX Runtime session is created lazily once per process and
shared by every `Ranker::new()`, `Ranker::with_weights()`, and
`FeedEngine::new()`. Custom weights are passed to the ONNX graph as the
`weights` input tensor, so changing weights does not rebuild a session.
`Ranker` and `FeedEngine` implement `Clone`; constructing them per request is
cheap after the first call, and reusing a long-lived instance avoids repeated
work at the engine layer too.

Only `Ranker::from_model_bytes` / `from_model_file` and the matching
`FeedEngine` constructors create a separate session for a custom model graph.

## Alpine Linux and musl

On Linux musl targets (`x86_64-unknown-linux-musl`,
`aarch64-unknown-linux-musl`, as used by Alpine Linux), `ort`'s default
prebuilt binaries are unavailable because they are glibc-only. For those
targets this crate enables `ort`'s `load-dynamic` feature and does not link
ONNX Runtime at build time. At runtime it loads the system shared library
(ONNX Runtime 1.30 or newer):

```bash
apk add onnxruntime
# Build the crate target if needed:
rustup target add x86_64-unknown-linux-musl
cargo build --target x86_64-unknown-linux-musl
```

Instead of an unversioned `libonnxruntime.so`, the runtime lookup tries:

1. `ZRIMA_ORT_DYLIB` (explicit path to the shared library)
2. `ORT_DYLIB_PATH` (standard `ort` override)
3. `libonnxruntime.so`
4. `libonnxruntime.so.1`

Set `ZRIMA_ORT_DYLIB` or `ORT_DYLIB_PATH` when the library lives in a
non-standard location, has a different filename, or your Alpine release ships an
older `onnxruntime` (a 1.30+ shared library is required). Library load failures
are returned as `ZrimaError::ModelLoad` by the fallible constructors and
methods. See `docs/app/docs/rust-sdk/page.mdx` in the repository for the
long-form guide.

## Test

```bash
cargo test
```

Or from the repository root: `cargo test -p zrima`.

Tests compare scores, ranking, diversity optimization, feed pages, indexing,
profile processing, and metrics against `../../models/conformance.json`, the
fixture generated from the original Rust engine.
