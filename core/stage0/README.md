# `core/stage0/` — Checked-In Self-Emitted C11 Bootstrap Snapshot

`core/stage0/bitmunk_stage0.c` is a **checked-in, deterministic, self-emitted strict C11 snapshot** of the self-hosted Bitmunk compiler (`core/compiler/`, built with `--release --no-liveness --skip-tests`).

Its **sole purpose** is to bootstrap `bin/bitmunk` on a fresh checkout (`scripts/bootstrap.sh`: compile `bitmunk_stage0.c` -> `bin/bitmunk-stage0`, then `Stage 0 -> Stage 1 -> Stage 2 == Stage 3` fixed-point verification) **without maintaining a duplicate lexer, parser, or code generator in Rust**.

## Building `bin/bitmunk-stage0`

```bash
make stage0
```

This compiles `core/stage0/bitmunk_stage0.c` directly with `${CC:-clang} -std=c11 -O2` against `lib/libbitmunk_core.a` (zero Tokio/Reqwest/HTTP/AI symbols).

## Refreshing the Snapshot (`make promote-stage0`)

**Do NOT edit `core/stage0/bitmunk_stage0.c` by hand.**

To promote a new compiler revision after verifying it passes all tests and reaches a byte-identical fixed point:

```bash
make promote-stage0
```

`make promote-stage0` runs:
1. `bin/bitmunk test core/compiler`
2. `bin/bitmunk -> p1.c`, `p1 -> p2.c`, `diff -u p1.c p2.c`
3. `p2 -> bitmunk_stage0.c.tmp` (`--release --no-liveness --skip-tests`)
4. Compiles `bitmunk_stage0.c.tmp` with `clang -std=c11 -O2` and smoke-tests `--version`
5. Atomically moves `bitmunk_stage0.c.tmp` into `core/stage0/bitmunk_stage0.c` and installs `bin/bitmunk-stage0`

## Genesis Provenance

Prior to `v0.4.0`, `core/stage0/` held a minimal frozen Rust bootstrap seed compiler (preserved in git history up to tag `v0.3.0`). That genesis seed bootstrapped the self-hosted compiler in `core/compiler/` to a verified fixed point; starting with `v0.4.0`, `core/stage0/bitmunk_stage0.c` replaces it so the repository has a single compiler implementation written in Bitmunk.
