# `core/stage0/` — Opt-In Cold-Genesis C11 Bootstrap Fallback

`core/stage0/bitmunk_stage0.c` is a **checked-in, deterministic, self-emitted strict C11 snapshot** of the self-hosted Bitmunk compiler (`core/compiler/`, built with `--release --no-liveness --skip-tests`).

Normal builds do **not** compile `core/stage0/`. Instead, [`scripts/bootstrap.sh`](../../scripts/bootstrap.sh) enforces the N-1 Bootstrap Rule declared in [`COMPATIBILITY`](../../COMPATIBILITY) (`MIN_BOOTSTRAP_VERSION`, `MIN_RUNTIME_ABI_VERSION`), automatically resolving and updating the seed compiler from the latest published GitHub Release (or reusing `v${MIN_BOOTSTRAP_VERSION}` under `make verify-compat`).

`core/stage0/` exists solely as an **opt-in cold-genesis fallback** (`make bootstrap-stage0`) and offline last resort when no local `bitmunk >= MIN_BOOTSTRAP_VERSION` binary is available, **without maintaining a duplicate lexer, parser, or code generator in Rust**.

## Bootstrap Entrypoints

```bash
# Default: auto-update seed to latest GitHub Release, build runtime, bootstrap seed -> 1 -> 2 == 3
make bootstrap

# Zero-Cargo fast bootstrap reusing prebuilt libbitmunk_{core,rt,ai}.a
make bootstrap-fast

# CI compatibility gate: compile HEAD with exact v${MIN_BOOTSTRAP_VERSION} (zero stage0)
make verify-compat

# Opt-in cold-genesis fallback from core/stage0/bitmunk_stage0.c
make bootstrap-stage0
```

## Building `bin/bitmunk-stage0` Directly

```bash
make stage0
make test-stage0
```

This compiles `core/stage0/bitmunk_stage0.c` directly with `${CC:-clang} -std=c11 -O2` against `lib/libbitmunk_core.a` (zero Tokio/Reqwest/HTTP/AI symbols). `make test` skips `test-stage0` by default.

## Refreshing the Snapshot (`make promote-stage0`)

**Do NOT edit `core/stage0/bitmunk_stage0.c` by hand.**

To promote a new compiler revision after verifying it passes all tests and reaches a byte-identical fixed point:

```bash
make promote-stage0
```

`make promote-stage0` runs:
1. `bin/bitmunk test core/compiler`
2. `bin/bitmunk -> p1.c`, `p1 -> p2.c`, `diff -u p1.c p2.c`
3. `p2 -> bitmunk_stage0.next.c` (`--release --no-liveness --skip-tests`)
4. Compiles `bitmunk_stage0.next.c` with `clang -std=c11 -O2` and smoke-tests `--version`
5. Atomically moves `bitmunk_stage0.next.c` into `core/stage0/bitmunk_stage0.c` and installs `bin/bitmunk-stage0`

## Genesis Provenance

Prior to `v0.4.0`, `core/stage0/` held a minimal frozen Rust bootstrap seed compiler (preserved in git history up to tag `v0.3.0`). That genesis seed bootstrapped the self-hosted compiler in `core/compiler/` to a verified fixed point; starting with `v0.4.0`, `core/stage0/bitmunk_stage0.c` replaces it so the repository has a single compiler implementation written in Bitmunk.
