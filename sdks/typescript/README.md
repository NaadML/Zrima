# @zrima/sdk

TypeScript SDK for the Zrima recommendation engine. The package bundles the
compiled ONNX scoring model (`models/zrima-scoring.onnx`) and executes it with
`onnxruntime-node` under Bun. No Python runtime or Python package is required.

## Install

Within this repository, install all workspaces from the repository root:

```bash
bun install
```

Or reference the package from another package's `package.json`:

```json
{
  "dependencies": {
    "@zrima/sdk": "file:../sdks/typescript"
  }
}
```

```bash
bun install
```

Requires Bun 1.1 or newer. The package ships compiled ESM output, type
declarations, and the ONNX model.

## Usage

```ts
import { FeedEngine, UserProfile, VideoIndex } from "@zrima/sdk";

const engine = await FeedEngine.create();
const index = VideoIndex.build(videos);

const user = UserProfile.new("user-1");
user.interests.set("rust", 0.6);

const page = await engine.generate(user, videos, index, 20, 0, now);
```

Use `generateFeed({ user, videos, limit, cursor, now })` for a one-shot helper.
Use `Ranker.create({ weights, modelPath })` for direct scoring:
`ranker.score(user, video, now)`, `ranker.scoreBatch(...)`, and
`ranker.rank(user, videos, now)`.

ONNX Runtime sessions are cached by resolved model path. Creating another
`Ranker` with different weights, calling `FeedEngine.create()`, or using
`generateFeed` for the same model reuses the existing session; `createFromBytes`
creates a separate session for the supplied bytes.

The bundled model is resolved relative to the package. Pass `modelPath`, set
`ZRIMA_MODEL_PATH`, or use `Ranker.createFromBytes` to load a different graph.
Failures throw `ZrimaError` with codes such as `MODEL_LOAD` or `INFERENCE`.

## Build and test

```bash
# From the repository root
bun run --cwd sdks/typescript build
bun run --cwd sdks/typescript typecheck
bun run --cwd sdks/typescript test
```

Or with just: `just build--typescript-sdk`, `just check--typescript-sdk`, and
`just test--typescript-sdk`.

The suite builds the package with Bun and runs `bun test` against
`../../models/conformance.json`, the fixture generated from the original Rust
engine.
