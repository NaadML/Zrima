# Zrima - זְרִימָה

A shared recommendation engine with a Python reference core, an ONNX scoring
model, and native Rust and TypeScript SDKs. SDK consumers install a package and
run the model directly with no Python runtime dependency.

## Architecture

```
models/zrima-scoring.onnx   compiled scoring graph (shared artifact)
        ^
        | exported by
core/zrima/                 Python reference core (1:1 port of legacy Rust)
        |
        +--> sdks/rust/     Rust SDK: embeds ONNX, runs ort + native engine logic
        +--> sdks/typescript/ TypeScript SDK: ships ONNX, runs onnxruntime-node + native engine logic
```

The numeric scoring function (`Ranker.score`) is exported to ONNX. Graph and
loop responsibilities that ONNX cannot express - string/tag indexing, candidate
retrieval, ranking orchestration, creator diversity, pagination, profile
updating, and metrics - live in each SDK natively with the same behaviour as the
Python core.

## Repository layout

| Path | Purpose |
| --- | --- |
| `Cargo.toml` | Cargo workspace containing `sdks/rust` and `examples/rust` |
| `models/` | Compiled ONNX scoring model, manifest, and legacy conformance fixture |
| `core/` | Python reference core and ONNX exporter |
| `sdks/rust/` | Rust SDK crate (`zrima`) with embedded ONNX model |
| `sdks/typescript/` | TypeScript SDK (`@zrima/sdk`) with bundled ONNX model |
| `examples/` | Runnable Python, Rust, and TypeScript demos |
| `docs/` | Documentation site built with Next.js and MDX |

## Quick start

### Python reference core

```bash
uv venv .venv
uv pip install --python .venv/bin/python -e "core[dev]"
.venv/bin/python -m pytest core/tests
.venv/bin/python examples/python/demo.py
```

### Rust SDK

The Rust crate lives in `sdks/rust` (`zrima`), not at the repository root. The
root is a Cargo workspace so `cargo` commands and git dependencies can resolve
the `zrima` member. From a crate inside this repository, such as
`examples/rust`, add:

```toml
[dependencies]
zrima = { path = "../../sdks/rust" }
```

From a crate outside the repository, point `path` at your checkout's `sdks/rust`
directory, or use the root workspace through git:

```toml
[dependencies]
zrima = { git = "https://github.com/Fatuousnerd/Zrima.git", branch = "feat/python-core-onnx-sdks", package = "zrima" }
```

```rust
use zrima::{
    domain::UserProfile,
    feed::FeedEngine,
    indexing::VideoIndex,
};

let engine = FeedEngine::new(); // shares the process-wide ONNX Runtime session
let index = VideoIndex::build(&videos);
let page = engine.generate(&user, &videos, &index, 20, 0, now);
```

```bash
cd examples/rust && cargo run
cd sdks/rust && cargo test
```

The SDK embeds `sdks/rust/models/zrima-scoring.onnx` at compile time and executes
it through ONNX Runtime (`ort`). No Python process or interpreter is involved.
The embedded model's ONNX session is created once per process and shared by
`Ranker` and `FeedEngine`; custom weights are a model input, so they do not
rebuild the session. Custom models can be loaded with `Ranker::from_model_file`
or `Ranker::from_model_bytes` (each opens its own session).

On Linux musl targets (for example Alpine), the crate builds `ort` with dynamic
loading and attaches to the system ONNX Runtime (`apk add onnxruntime`, version
1.30+). See `sdks/rust/README.md` for installation and runtime library lookup
details.

### TypeScript SDK

```ts
import { FeedEngine, UserProfile, VideoIndex } from "@zrima/sdk";

const engine = await FeedEngine.create();
const index = VideoIndex.build(videos);
const page = await engine.generate(user, videos, index, 20, 0, now);
```

```bash
cd examples/typescript && npm install && npm start
cd sdks/typescript && npm install && npm test
```

The package bundles `sdks/typescript/models/zrima-scoring.onnx` and uses
`onnxruntime-node` directly. Set `ZRIMA_MODEL_PATH` or pass `modelPath` to load a
different ONNX model. No Python process or interpreter is involved.

## Regenerate the ONNX model

```bash
.venv/bin/python core/scripts/export_onnx.py
```

The exporter builds the graph from the Python scoring definition, writes
`models/zrima-scoring.onnx` and `models/manifest.json`, then syncs the model into
both SDK packages and `docs/public/`.

## Documentation

```bash
cd docs && npm install && npm run dev
```

The docs site lives in `docs/` and covers the architecture, model contract, all
three implementations, and conformance testing. Build it with `npm run build`.

## Conformance

`models/conformance.json` was generated from the original Rust engine at commit
`88a250c` before the port. The Python core, ONNX model, Rust SDK, and TypeScript
SDK are all checked against the same fixture: scores (including float32 bit
patterns), ranked order, diversified order, feed pages and cursors, index
contents, profile updates, and metrics.
