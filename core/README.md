# Zrima Python Core

Reference implementation and ONNX compiler for the Zrima recommendation engine.

This is a **1:1 port** of the original Rust engine (commit `88a250c`): same
modules, same functions, same constants, same behaviour, including its current
limitations. No scoring behaviour was added, removed, or "improved" during the
port.

The package has two roles:

1. **Reference core** (`zrima.*`) - a pure-Python implementation of the engine
   used to validate the SDKs and document the intended behaviour.
2. **ONNX compiler** (`scripts/export_onnx.py`) - exports the numeric ranking
   model (`ranking.Ranker.score`) to `../models/zrima-scoring.onnx`.

Retrieval, indexing, pagination, diversity, profiling, and metrics are not
representable as an ONNX graph; the Rust and TypeScript SDKs implement those
natively and call the exported ONNX model for scoring.

## Layout

The Python package mirrors the legacy Rust `src/` tree one file per module:

| Rust module | Python module |
| --- | --- |
| `src/lib.rs` | `zrima/__init__.py` |
| `domain/{video,user,interaction}.rs` | `zrima/domain/{video,user,interaction}.py` |
| `indexing/mod.rs` | `zrima/indexing/__init__.py` |
| `retrieval/mod.rs` | `zrima/retrieval/__init__.py` |
| `ranking/mod.rs` | `zrima/ranking/__init__.py` |
| `optimization/mod.rs` | `zrima/optimization/__init__.py` |
| `feed/mod.rs` | `zrima/feed/__init__.py` |
| `profiling/mod.rs` | `zrima/profiling/__init__.py` |
| `analytics/mod.rs` | `zrima/analytics/__init__.py` |

The empty placeholder modules from the legacy tree (`analytics/experiments.py`,
`ranking/top_k.py`, etc.) are intentionally kept as empty files.

## Development

```bash
uv venv .venv
uv pip install --python .venv/bin/python -e "core[dev]"
.venv/bin/python -m pytest core/tests
```

## Export the ONNX model

```bash
uv pip install --python .venv/bin/python -e "core[export]"
.venv/bin/python core/scripts/export_onnx.py
```

The exporter writes `models/zrima-scoring.onnx` and `models/manifest.json`, then
verifies the exported graph with ONNX Runtime against the Python ranker.
