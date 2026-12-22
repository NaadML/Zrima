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
        +--> sdks/typescript/ TypeScript SDK: ships ONNX, runs onnxruntime-node under Bun + native engine logic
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
| `justfile` | Development, build, test, packaging, and deployment recipes |
| `models/` | Compiled ONNX scoring model, manifest, and legacy conformance fixture |
| `core/` | Python reference core and ONNX exporter |
| `sdks/rust/` | Rust SDK crate (`zrima`) with embedded ONNX model |
| `sdks/typescript/` | TypeScript SDK (`@zrima/sdk`) with bundled ONNX model |
| `examples/` | Runnable Python, Rust, and TypeScript demos |
| `docs/` | Documentation site built with Next.js and MDX |

## Development with just

The root `justfile` drives local development, builds, tests, packaging, and
deployment. Recipe names follow `action-target`: single-word targets use one
dash (`build-onnx`), and multi-word targets use `--` to mark the boundary
(`test--rust-sdk`).

```bash
just install-all   # Bun workspace dependencies, Cargo crates, and Python venv
just verify-all    # type checks, tests, demos, and docs build
just --list        # show every recipe
```

Common tasks:

| Recipe | Purpose |
| --- | --- |
| `just build-onnx` | Regenerate the ONNX model and sync SDK/docs copies |
| `just build--typescript-sdk` | Build `@zrima/sdk` with Bun |
| `just dev-docs` | Run the docs site at `http://localhost:3000` |
| `just test-python` / `just test--rust-sdk` / `just test--typescript-sdk` | Run one implementation suite |
| `just test-all` | Run every suite, demo, and docs build |
| `just pack-all` | Build Python, Rust, and TypeScript packages |
| `just deploy-docs` | Export static docs and deploy to Cloudflare Pages |

## Quick start

### Python reference core

```bash
uv venv .venv
uv pip install --python .venv/bin/python -e "core[dev]"
.venv/bin/python -m pytest core/tests
.venv/bin/python examples/python/demo.py
```

Or with just: `just install-python`, `just test-python`, and `just run-python`.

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

Or from the repository root: `just run-rust` and `just test--rust-sdk`.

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
# From the repository root
bun install
bun run --cwd sdks/typescript build
bun run --cwd examples/typescript start
bun run --cwd sdks/typescript test
```

Or with just: `just install-deps`, `just run-typescript`, and
`just test--typescript-sdk`.

The package bundles `sdks/typescript/models/zrima-scoring.onnx` and uses
`onnxruntime-node` directly under Bun. Set `ZRIMA_MODEL_PATH` or pass
`modelPath` to load a different ONNX model. No Python process or interpreter is
involved.

## Regenerate the ONNX model

```bash
just build-onnx
# or:
.venv/bin/python core/scripts/export_onnx.py
```

The exporter builds the graph from the Python scoring definition, writes
`models/zrima-scoring.onnx` and `models/manifest.json`, then syncs the model into
both SDK packages and `docs/public/`.

## Documentation

```bash
just dev-docs
# or:
bun install
bun run --cwd docs dev
```

The docs site lives in `docs/` and covers the architecture, model contract, all
three implementations, and conformance testing. Build it with
`just build-docs` (or `bun run --cwd docs build`), and export it statically with
`just build--docs-static`.

## Conformance

`models/conformance.json` was generated from the original Rust engine at commit
`88a250c` before the port. The Python core, ONNX model, Rust SDK, and TypeScript
SDK are all checked against the same fixture: scores (including float32 bit
patterns), ranked order, diversified order, feed pages and cursors, index
contents, profile updates, and metrics. Run every suite with `just test-all`.
