# Compiler Architecture & Self-Hosting Bootstrap

Bitmunk is a **self-hosting** compiled language whose offline compiler (`bin/bitmunk`) lives in [`core/compiler/`](../core/compiler/) ([`acorn.bm`](../core/compiler/acorn.bm) and [`src/`](../core/compiler/src/)). It lowers `.bm` source to strict, UB-free C11 (`-std=c11 -O2/-O3`) linked against modular C-ABI static runtime libraries built from [`core/runtime/`](../core/runtime/) (slim `libbitmunk_core.a` — containing `bm-core` + `bm-os` + `bm-crypto` — by default, `libbitmunk_rt.a` when `net`/concurrency/AI are used, and `libbitmunk_ai.a` only when `decide` or `answer` is used).

The **standalone Acorn package manager** (`bin/acorn`) lives in [`core/acorn/`](../core/acorn/), compiled by `bin/bitmunk` after Stage 2—keeping `bin/bitmunk` 100% offline (zero `net` capability) while allowing `core/acorn/` to provide content-addressable storage (`~/.acorn/store/v1/`), platform binding templates, and external `acorn-<cmd>` plugin dispatch.

The **standalone proof certificate checker** (`bin/bitmunk-core`) lives in [`core/verifier/`](../core/verifier/), written in pure Bitmunk with zero external dependencies and dual-compiled by the bootstrap seed compiler and `bin/bitmunk`.

The default bootstrap resolves its seed compiler from the latest published GitHub Release (bounded by [`COMPATIBILITY`](../COMPATIBILITY): `MIN_BOOTSTRAP_VERSION` and `MIN_RUNTIME_ABI_VERSION`), avoiding any build of `core/stage0/`. A **checked-in self-emitted strict C11 bootstrap snapshot** (`core/stage0/bitmunk_stage0.c`, compiled to `bin/bitmunk-stage0`) remains in [`core/stage0/`](../core/stage0/) solely as an opt-in cold-genesis fallback (`make bootstrap-stage0`) and offline last resort; all language, semantic, codegen, and Acorn features live exclusively in `core/compiler/`, `core/acorn/`, `core/verifier/`, and `core/runtime/`.

---

## 1. Offline Self-Hosted Bitmunk Compiler (`core/compiler/`), Verifier (`core/verifier/`) & Standalone Acorn (`core/acorn/`)

[`core/compiler/src/`](../core/compiler/src/) is the complete self-hosted Bitmunk compiler written in pure Bitmunk, adhering to every Bitmunk rule (zero prose comments, every file `<= 500` lines, every function `<= 100` lines, `ai_profile: "none"` linking only `libbitmunk_core.a` — which includes `bm-crypto` — with zero AI/http/par/reqwest/tokio symbols):

| Layer | Modules | Role |
|---|---|---|
| **Frontend** | `token.bm`, `lexer.bm`, `ast.bm`, `parser_core.bm`, `parser_pat.bm`, `parser_expr.bm`, `parser_items.bm` | Comment-banning scanner (tagged & `f"..."` strings, durations, decimals, `\{`/`\}` escapes, rejecting `::`/lifetimes/ghost Rust keywords), recursive auto-ARC AST (no positional tuples), LL(1) parser (`.Variant`/`Enum.Variant`, `let` vs `var`, value blocks, `decide`/`answer`, `par`/`par_map`/`race`, closures, `where`, `requires`/`ensures`/`invariant`, `with mock`, `@verified`, `@spec`, `@live_ai`, `@desc`). |
| **Manifest & Lock** | `manifest_scan.bm`, `manifest.bm` | Native `acorn.bm` loader, FIPS 180-4 SHA-256 directory Merkle hashing, and `acorn.lock.json` verification (including `~/.acorn/store/v1/<sha256>` entries). |
| **Semantics & Typecheck** | `sema_types.bm`, `sema_flow.bm`, `sema_clone.bm`, `sema_arch.bm`, `sema_contracts.bm`, `sema.bm`, `typecheck.bm`, `typecheck_expr.bm`, `typecheck_calls.bm`, `typecheck_eq.bm` | 12 canonical capabilities, `Untrusted<T>` taint & `Secret<T>` leak guards, `let`/`var` immutability, read-only `http.serve` closure capture checks, explicit `return`/`yield`, strict call/method/namespace validation, `if`/`else` & multi-arm `match` branch checking, structural equality & generic `Map`/`Set` key validation (cycle-safe BFS), contract purity, `E_AI_PROFILE_CONFLICT`, α-invariant clone detection, import cycles, orphan files, `E_DEP_CAPABILITY_VIOLATION`, dead/untested reachability, JSON diagnostics, `bitmunk map --json`, and liveness cov sites. |
| **MIR & Verification** | `mir.bm`, `mir_lower.bm`, `vc_gen.bm`, `vc_gen_expr.bm`, `vc_solve.bm`, `vc_solve_lia.bm`, `vc_cert.bm`, `vc_cache.bm`, `report.bm` | MIR lowering with `MWorld` isolation, modular VC extraction, proof-producing Fourier-Motzkin QF-LIA solver, `.bmcert` v1 bundle emission (`--emit-cert`), `.bmcache` caching, and Trust Report JSON assembly. |
| **C11 Codegen** | `emit_c_types.bm`, `emit_c_wrappers.bm`, `emit_c_schema.bm`, `emit_c_json_val.bm`, `emit_c_json.bm`, `emit_c_ctx.bm`, `emit_c_eq.bm`, `emit_c_ops.bm`, `emit_c_stdlib_ext.bm`, `emit_c_stdlib.bm`, `emit_c_hoist.bm`, `emit_c_contracts.bm`, `emit_c_expr.bm`, `emit_c.bm` | Strict C11 preamble, dependency-ordered structs & ARC-boxed recursive enums, topological wrappers (`Option`/`Result`/`Decision`/`Untrusted`/`Secret`), structural eq/hash & `BmKeyOps` tables, CoW `bm_{list,map,set}_retain`, `BmTypeInfo` + compile-time JSON Schema, `where` validators & zero-macro JSON codecs, proof-erasure gate, LIFO `defer`, `f"..."` & `html"..."` auto-escaping, hoisted closures (incl. `http.serve`)/`par`/`par_map`/`race`, AI mock harness, and atomic liveness counters. |
| **Offline Driver** | `driver_opts.bm`, `driver_build.bm`, `driver.bm`, `main.bm` | Offline `bin/bitmunk` CLI (strict exit code `2` on unknown commands/flags), monorepo `core/` discovery, selective `libbitmunk_core.a` vs `libbitmunk_rt.a` linking (`db_needs_full_rt`), multi-package DFS loader with store resolution, default lockfile/capability verification (`--unlocked`), `clang -O2/-O3` & `musl-gcc -static`, `--emit-c`/`--emit-llvm`/`--emit-asm`/`--emit-cert`, mandatory inline TDD gate, `tools/bmdock` `--docker` integration (`--allow-proc`), `run`, `deadcode`, `map`, `report`, and `verify`. |
| **Standalone Verifier** | `core/verifier/src/{main,wire,expr,expr_ops,arith,linear,cong,check}.bm` | Pure-Bitmunk `.bmcert` v1 certificate checker (`bin/bitmunk-core`) with base-10^9 `BigInt` Farkas arithmetic verification and congruence closure. |

### Reproducing the Fixed-Point Bootstrap & N-1 Compatibility

The default bootstrap runs [`scripts/bootstrap.sh`](../scripts/bootstrap.sh) via `make bootstrap`. It reads [`COMPATIBILITY`](../COMPATIBILITY) (`MIN_BOOTSTRAP_VERSION`, `MIN_RUNTIME_ABI_VERSION`), automatically resolves and updates the seed compiler to the latest published GitHub Release (falling back to local `>= MIN_BOOTSTRAP_VERSION` binaries when offline, and to `core/stage0/` only if none exist), and verifies a byte-identical fixed point (`seed -> 1 -> 2 == 3`) without compiling `core/stage0/`:

```bash
# Default: auto-update seed to latest GitHub Release, build runtime, bootstrap seed -> 1 -> 2 == 3,
# run Stage-2 self-tests, install bin/bitmunk, and build standalone bin/acorn and bin/bitmunk-core
make bootstrap

# Zero-Cargo fast bootstrap reusing prebuilt libbitmunk_{core,rt,ai}.a
make bootstrap-fast

# CI compatibility gate: compile HEAD using exact v${MIN_BOOTSTRAP_VERSION} (zero stage0)
make verify-compat

# Opt-in cold-genesis fallback compiling core/stage0/bitmunk_stage0.c
make bootstrap-stage0

# After initial bootstrap, rebuild bin/bitmunk, bin/acorn, and bin/bitmunk-core using Bitmunk itself
make selfhost

# Promote a new verified fixed-point C11 snapshot to core/stage0/bitmunk_stage0.c
make promote-stage0
```

Or step by step (with `BITMUNK_SEED` pointing at any `bitmunk >= MIN_BOOTSTRAP_VERSION`):

```bash
# Build runtime archives (or copy prebuilt archives from ~/.bitmunk/lib/)
make runtime

# Seed -> Stage 1
BITMUNK_HOME="$PWD" BITMUNK_NO_AUTO_UPDATE=1 "${BITMUNK_SEED:-./bin/bitmunk}" build core/compiler --skip-tests -o target/bootstrap/bitmunk-stage1

# Stage 1 -> Stage 2
BITMUNK_HOME="$PWD" BITMUNK_NO_AUTO_UPDATE=1 ./target/bootstrap/bitmunk-stage1 build core/compiler --skip-tests -o target/bootstrap/bitmunk-stage2 --emit-c target/bootstrap/stage2.c

# Stage 2 -> Stage 3
BITMUNK_HOME="$PWD" BITMUNK_NO_AUTO_UPDATE=1 ./target/bootstrap/bitmunk-stage2 build core/compiler --skip-tests -o target/bootstrap/bitmunk-stage3 --emit-c target/bootstrap/stage3.c

# Byte-identical fixed-point verification (exit 0)
diff -u target/bootstrap/stage2.c target/bootstrap/stage3.c

# Confirm zero AI/http/par/reqwest/tokio symbols linked into bitmunk-stage2 (outputs 0)
nm target/bootstrap/bitmunk-stage2 | grep -Ec 'bm_ai_|bm_http_|bm_par_run|bm_race_run|reqwest|tokio'
```

The installer [`scripts/install.sh`](../scripts/install.sh) is idempotent: it checks `${INSTALL_DIR}/bin/bitmunk --version` against the target release before downloading (supporting `--check`, `--force`, and `--quiet`), atomically swaps `bin`, `lib`, and `include` via a staging directory to avoid Linux `ETXTBSY`, and records the check timestamp in `${ACORN_HOME:-$HOME/.acorn}/toolchain_update_check.txt`.

---

## 2. Modular C11 ABI Contracts (`core/include/`) & Native Runtime (`core/runtime/`)

The self-hosted Bitmunk compiler targets modular C11 ABI headers under [`core/include/`](../core/include/):

- [`bitmunk_core.h`](../core/include/bitmunk_core.h) — Overflow-checked `i64` arithmetic, core value structs (`BmStr`, `BmBytes`, `BmDecimal`, `BmUuid`, `BmDuration`, `BmInstant`, `BmInterp`, `BmTypeInfo`, `BmKeyOps`), ARC, CoW collections (`bm_map_*_typed` / `bm_set_*_typed`), gzip, and `BmJson`.
- [`bitmunk_os.h`](../core/include/bitmunk_os.h) — IO, filesystem, directory metadata, env, CLI args, subprocess execution, and liveness telemetry.
- [`bitmunk_crypto.h`](../core/include/bitmunk_crypto.h) — SHA-256, HMAC-SHA256, and Argon2id.
- [`bitmunk_net.h`](../core/include/bitmunk_net.h) — Multi-threaded Tokio M:N scheduler (`par`/`par_map`/`race`), channels, and HTTP client/server.
- [`bitmunk_ai.h`](../core/include/bitmunk_ai.h) — Optional AI operator ABI (`decide<T>`, `answer<T>`, deterministic test mocks), `#include`d and linked only when `uses_ai == true`.

The native runtime workspace lives in [`core/runtime/`](../core/runtime/):

| Package | Path | Output & Responsibility |
|---|---|---|
| `bm-core` | `core/runtime/bm-core` | Zero Tokio/Reqwest/Crypto: ARC, strings, bytes, gzip, `BmDecimal`, `BmUuid`, CoW collections (`BmKeyOps`), `BmJson`. |
| `bm-os` | `core/runtime/bm-os` | IO, fs, env, CLI args, subprocess, and `.bitmunk/liveness.json` telemetry. |
| `bm-crypto` | `core/runtime/bm-crypto` | SHA-256, HMAC-SHA256, Argon2id. |
| `bm-net` | `core/runtime/bm-net` | Tokio M:N scheduler, `BmChannel`, HTTP client/server. |
| `bitmunk-core-static` | `core/runtime/core-static` | Slim static library `libbitmunk_core.a` (`bm-core` + `bm-os` + `bm-crypto`; zero Tokio/Reqwest/HTTP/M:N scheduler/AI). |
| `bitmunk-runtime` | `core/runtime/rt-static` | Full static library `libbitmunk_rt.a` (`bm-core` + `bm-os` + `bm-crypto` + `bm-net`). |
| `bitmunk-ai` | `core/runtime/ai` | Optional static library `libbitmunk_ai.a` (Laya, Gemini Decision 2, Cascade, Qwen, Gemini). |

---

## 3. Compatibility Contract (`COMPATIBILITY`) & Opt-In Stage-0 Fallback (`core/stage0/`)

[`COMPATIBILITY`](../COMPATIBILITY) is a shell-sourceable contract that enforces the **N-1 Bootstrap Rule**:

- `MIN_BOOTSTRAP_VERSION` — Oldest published GitHub Release whose prebuilt `bin/bitmunk` can compile current `core/compiler/`, `core/acorn/`, `core/verifier/`, and `tools/bmdock/` without `core/stage0/`. Never use newly introduced language syntax or compiler features inside those packages until a release supporting them is published **and** `MIN_BOOTSTRAP_VERSION` is bumped to that version.
- `MIN_RUNTIME_ABI_VERSION` — Oldest published release whose prebuilt `libbitmunk_{core,rt,ai}.a` archives satisfy current `core/include/bitmunk_*.h`.
- `make verify-compat` validates both in CI by compiling `HEAD` with `v${MIN_BOOTSTRAP_VERSION}` and prebuilt runtime archives.

[`core/stage0/`](../core/stage0/) holds a single checked-in, self-emitted strict C11 bootstrap snapshot (`core/stage0/bitmunk_stage0.c`) compiled directly via `clang`/`gcc -std=c11 -O2` against `lib/libbitmunk_core.a` to produce `bin/bitmunk-stage0`.

- Normal builds and `make test` do **not** compile `core/stage0/`. It is kept solely as an opt-in cold-genesis fallback (`make bootstrap-stage0` / `make test-stage0`) and offline last resort when no local `bitmunk >= MIN_BOOTSTRAP_VERSION` binary exists.
- Prior to `v0.4.0`, `core/stage0/` contained a frozen minimal Rust genesis seed compiler (preserved in git history up to tag `v0.3.0`).
- **Development rule**: Never hand-edit `core/stage0/bitmunk_stage0.c` or add features to `core/stage0/`. Implement every new feature once in `core/compiler/`, `core/acorn/`, and `core/runtime/`, then promote a fresh verified snapshot with `make promote-stage0` when refreshing the fallback snapshot. See [`core/stage0/README.md`](../core/stage0/README.md) for details.
