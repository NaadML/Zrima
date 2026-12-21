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

```rust
use zrima::{
    domain::UserProfile,
    feed::FeedEngine,
    indexing::VideoIndex,
};

let engine = FeedEngine::new();
let index = VideoIndex::build(&videos);
let page = engine.generate(&user, &videos, &index, 20, 0, now);
```

```bash
cd examples/rust && cargo run
cd sdks/rust && cargo test
```

The SDK embeds `sdks/rust/models/zrima-scoring.onnx` at compile time and executes
it through ONNX Runtime (`ort`). No Python process or interpreter is involved.
Custom models can be loaded with `Ranker::from_model_file` or
`Ranker::from_model_bytes`.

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
