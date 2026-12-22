# Zrima development, build, test, packaging, and deployment tasks.
#
# Recipe names follow action-target: the action comes first, then the target.
# Single-word targets use one dash (`build-onnx`); multi-word targets use `--`
# so the action/target boundary stays unambiguous (`test--rust-sdk`).
#
# Requirements:
#   - just, bun (>=1.1), uv, and cargo for local development
#   - Python 3.10+ for the reference core; `just install-python` creates `.venv`
#   - an authenticated `wrangler` on PATH for `deploy-docs` (set WRANGLER to
#     override; CLOUDFLARE_PAGES_PROJECT defaults to `zrima`)

set shell := ["bash", "-euo", "pipefail", "-c"]
set dotenv-load := false

python := env_var_or_default("PYTHON", ".venv/bin/python")
uv := env_var_or_default("UV", "uv")
bun := env_var_or_default("BUN", "bun")
cargo := env_var_or_default("CARGO", "cargo")
wrangler := env_var_or_default("WRANGLER", "wrangler")
docs_project := env_var_or_default("CLOUDFLARE_PAGES_PROJECT", "zrima")
docs_branch := env_var_or_default("CLOUDFLARE_PAGES_BRANCH", "main")

default:
    @{{ just_executable() }} --list

# --- Setup -----------------------------------------------------------------

# Install all Bun workspace dependencies and fetch Cargo crates.
[group('setup')]
install-deps:
    {{ bun }} install --frozen-lockfile
    {{ cargo }} fetch

# Create the Python virtualenv and install the core with dev and export extras.
[group('setup')]
install-python:
    #!/usr/bin/env bash
    set -euo pipefail
    if [[ ! -x "{{ python }}" ]]; then
        {{ uv }} venv .venv
    fi
    {{ uv }} pip install --python "{{ python }}" -e "core[dev]"

# Install everything required to develop, test, and build Zrima.
[group('setup')]
install-all: install-deps install-python

# --- Build -----------------------------------------------------------------

# Regenerate models/zrima-scoring.onnx and sync copies into the SDKs and docs.
[group('build')]
build-onnx:
    {{ python }} core/scripts/export_onnx.py

# Build the Python core sdist and wheel into core/dist.
[group('build')]
build-python:
    {{ uv }} build --out-dir core/dist --no-create-gitignore core

# Build the Rust SDK crate.
[group('build')]
build--rust-sdk:
    {{ cargo }} build -p zrima

# Build the TypeScript SDK JavaScript and declarations with Bun.
[group('build')]
build--typescript-sdk:
    {{ bun }} run --cwd sdks/typescript build

# Build the Next.js documentation site for serving.
[group('build')]
build-docs:
    {{ bun }} run --cwd docs build

# Build a static export of the documentation site into docs/out.
[group('build')]
build--docs-static:
    ZRIMA_DOCS_STATIC=1 {{ bun }} run --cwd docs build

# Build every distributable and the docs site.
[group('build')]
build-all: build-python build--rust-sdk build--typescript-sdk build-docs

# --- Run and develop -------------------------------------------------------

# Run the Python reference core demo.
[group('dev')]
run-python:
    {{ python }} examples/python/demo.py

# Run the Rust SDK demo.
[group('dev')]
run-rust:
    {{ cargo }} run -p zrima-rust-example

# Build the SDK and run the TypeScript demo with Bun.
[group('dev')]
run-typescript: build--typescript-sdk
    {{ bun }} run --cwd examples/typescript start

# Run all three language demos.
[group('dev')]
run-all: run-python run-rust run-typescript

# Run the documentation site in development mode on localhost:3000.
[group('dev')]
dev-docs:
    {{ bun }} run --cwd docs dev

# Serve the production documentation build locally on localhost:3000.
[group('dev')]
serve-docs: build-docs
    {{ bun }} run --cwd docs start

# --- Check -----------------------------------------------------------------

# Type-check and compile all Rust workspace targets.
[group('check')]
check-rust:
    {{ cargo }} check --workspace --all-targets

# Type-check the TypeScript SDK with Bun.
[group('check')]
check--typescript-sdk:
    {{ bun }} run --cwd sdks/typescript typecheck

# Type-check the documentation site.
[group('check')]
check-docs:
    {{ bun }} run --cwd docs typecheck

# Run every static check.
[group('check')]
check-all: check-rust check--typescript-sdk check-docs

# Format the Rust workspace.
[group('format')]
fmt-rust:
    {{ cargo }} fmt --all

# Format everything that has a configured formatter.
[group('format')]
fmt-all: fmt-rust

# --- Test ------------------------------------------------------------------

# Run the Python core and ONNX test suites.
[group('test')]
test-python:
    {{ python }} -m pytest core/tests -q

# Run the Rust SDK conformance suite through embedded ONNX + ort.
[group('test')]
test--rust-sdk:
    {{ cargo }} test -p zrima

# Build and run the TypeScript SDK conformance suite with Bun.
[group('test')]
test--typescript-sdk:
    {{ bun }} run --cwd sdks/typescript test

# Type-check and statically export the documentation site.
[group('test')]
test-docs: check-docs build--docs-static

# Run the Python, Rust, and TypeScript demos.
[group('test')]
test-examples: run-all

# Run every test suite, example, and docs build.
[group('test')]
test-all: test-python test--rust-sdk test--typescript-sdk test-docs test-examples

# Run all checks and tests.
[group('test')]
verify-all: check-all test-all

# --- Package and publish ---------------------------------------------------

# Build the Python source and wheel distributions.
[group('package')]
pack-python: build-python

# Package the Rust SDK crate into target/package.
[group('package')]
pack--rust-sdk:
    {{ cargo }} package -p zrima --allow-dirty --no-verify

# Package the TypeScript SDK tarball into dist/.
[group('package')]
pack--typescript-sdk: build--typescript-sdk
    mkdir -p dist
    cd sdks/typescript && {{ bun }} pm pack --destination ../../dist

# Build all distributable packages.
[group('package')]
pack-all: pack-python pack--rust-sdk pack--typescript-sdk

# Publish the Python distributions with uv.
[group('publish')]
publish-python: pack-python
    {{ uv }} publish core/dist/*

# Publish the Rust SDK crate to crates.io.
[group('publish')]
publish--rust-sdk:
    {{ cargo }} publish -p zrima

# Build and publish the TypeScript SDK package with Bun.
[group('publish')]
publish--typescript-sdk: build--typescript-sdk
    cd sdks/typescript && {{ bun }} publish --access public

# --- Deploy ----------------------------------------------------------------

# Publish the statically exported docs to Cloudflare Pages.
[group('deploy')]
deploy-docs: build--docs-static
    #!/usr/bin/env bash
    set -euo pipefail
    if ! command -v {{ wrangler }} >/dev/null 2>&1; then
        echo "error: wrangler is required for deploy-docs." >&2
        echo "Install it with 'bun add -g wrangler' or set WRANGLER=/path/to/wrangler." >&2
        exit 1
    fi
    {{ wrangler }} pages deploy docs/out --project-name "{{ docs_project }}" --branch "{{ docs_branch }}"

# --- Clean -----------------------------------------------------------------

# Remove Python build and test caches.
[group('clean')]
clean-python:
    rm -rf core/build core/dist core/*.egg-info .pytest_cache core/.pytest_cache

# Remove TypeScript SDK build output and package tarballs.
[group('clean')]
clean--typescript-sdk:
    rm -rf sdks/typescript/dist sdks/typescript/*.tsbuildinfo dist

# Remove docs build output and TypeScript incremental state.
[group('clean')]
clean-docs:
    rm -rf docs/.next docs/out docs/*.tsbuildinfo

# Remove Cargo build output.
[group('clean')]
clean-rust:
    {{ cargo }} clean

# Remove all generated build, test, and docs artifacts.
[group('clean')]
clean-all: clean-python clean--typescript-sdk clean-docs clean-rust
