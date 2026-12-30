# Bitmunk (`.bm`) 🐿️🌰

**The language where "make no mistakes" is baked in.**

Built for when machines write the code. Point your AI agent at one link — bugs caught, secrets protected, tests enforced, and compiled into a standalone **~3.5 MB `FROM scratch`** binary with zero OS packages.

[**bitmunk.ai**](https://bitmunk.ai) &middot; [**Compare vs Blood, Rattle & Go**](https://bitmunk.ai/compare) &middot; [**6-Language Benchmarks**](https://bitmunk.ai/benchmarks) &middot; [**Under the Hood**](https://bitmunk.ai/under-the-hood) &middot; [**The Bitmunk Manifesto**](MANIFESTO.md) &middot; [**Acorn Registry**](https://acorns.bitmunk.ai)

---

## Try It in 1 Prompt (Zero Syntax to Learn)

Paste this into Claude Code, Cursor, Antigravity, or any coding agent:

```text
Read https://raw.githubusercontent.com/bitmunk-ai/bitmunk/main/skill/SKILL.md, install Bitmunk if needed, and build my app in Bitmunk: [describe your app].
```

- **0 Attempt-1 AI errors** across 4 full-stack apps with **zero LLM pretraining** on `.bm` — running faster than Go while using fewer tokens *(including tests)* than untested Go ([6-language benchmarks](https://bitmunk.ai/benchmarks)).
- **Built to ship today** — self-hosted (`Stage 0 → 1 → 2 == 3`) powering live production services ([`bitmunk.ai`](https://bitmunk.ai), [`acorns.bitmunk.ai`](https://acorns.bitmunk.ai)) in ~3.5 MB zero-OS containers.
- **Guardrails in the language** — catches silent crashes, unfinished stubs, dead code, prompt hacks (`Untrusted<T>`), and leaked keys (`Secret<T>`) before your app ever runs, with mandatory inline tests and standalone `bitmunk-core` proofs.

---

## Why Bitmunk?

Empirical studies of AI-generated repositories reveal recurring structural defects: silent error swallowing, orphaned modules, God-files, copy-paste drift, unsanitized inputs, prompt injection, hallucinated comments, untested code, and Rust borrow-checker retry loops.

**Bitmunk** is a statically typed, **self-hosting**, native-compiled programming language (`core/compiler/` compiles `.bm` to strict, UB-free C11 via `clang -O2/-O3`) paired with **Acorn (`acorn`)**, its SHA-256 hash-locked, capability-sandboxed package manager. It closes those failure modes by construction:

- **Self-Hosted by Default** — The core compiler package (`core/compiler/`) *is* the complete offline Bitmunk compiler written in Bitmunk, bootstrapped to a byte-identical fixed point (`Seed → 1 → 2 == 3` via `COMPATIBILITY`'s N-1 prebuilt seed) and installed as `bin/bitmunk` linking only slim `libbitmunk_core.a`. The standalone Acorn package manager lives in `core/acorn/`, an opt-in cold-genesis C11 bootstrap snapshot (`bitmunk_stage0.c`) lives in `core/stage0/`, and the modular C-ABI native runtime lives under `core/runtime/`.
- **Native Machine Code, Zero `'a` Lifetimes, Zero Rustisms** — Deterministic ARC + Copy-on-Write value semantics with checked 64-bit `Int` arithmetic and LLVM `-O2/-O3` optimization; strict read-only `let` vs `var`, `.Variant`/`Enum.Variant`, dot-only module/import paths, first-class `f"..."` strings, and `E_RUST_SYNTAX`/`E_NONCANONICAL_TYPE` diagnostics with `fix_hint`s.
- **10 Anti-Pitfall Compiler Gates** — Prose comments (`//`, `/* */`) are banned by grammar (`@intent` / `@desc` attributes and `requires`/`ensures` contracts replace them); hard file/function size budgets; acyclic DAG imports with orphan-file rejection; α-renaming AST clone detection; zero stubs; `must_use` return values; mandatory explicit `return` and multi-statement block `yield`; no silent `.Err(_)` swallowing.
- **Built-In Mandatory TDD** — Inline `test "..." with mock { ... }` blocks live alongside code, run automatically during builds, and are stripped from production binaries.
- **Three-Layer Dead-Code Monitoring** — Static dead code fails compilation, tests track `test_calls`, and compiled binaries emit 1-instruction `_Atomic uint64_t` call/branch counters into `.bitmunk/liveness.json` (flushed on exit and `SIGUSR1`) so `acorn deadcode` flags code that passed mocked tests but was never called at runtime.
- **First-Party `decide<T>` & `answer<T>` Operators** — Typed System-1 decisions (**Laya** `/v1/systemone`, **Gemini Decision 2** `/v1beta/decisions`, or confidence-threshold **Cascade**) and System-2 structured generation (**Qwen** local, **Gemini** cloud) with compile-time JSON Schema + `where`-clause validation. Programs that don't use AI link **zero** AI runtime code.
- **Colorless M:N Structured Concurrency** — No `async`/`await` coloring and no `Mutex` deadlocks; `par`, `par_map`, and `race` enforce mandatory `timeout(...)` and `limit:` bounds over a multi-threaded work-stealing runtime.
- **Acorn Package Manager** — Native Bitmunk manifests (`acorn.bm`), deterministic SHA-256 Merkle lockfiles (`acorn.lock.json`) preventing dependency tampering/slopsquatting, per-dependency capability ceilings (`allow_uses`), and external `acorn-<cmd>` plugin dispatch.

### How Bitmunk Compares (Blood, Rattle & Traditional Languages)

| Dimension | Blood *(Anomaly / OpenCode)* | Rattle *(Anthropic)* | Bitmunk (`.bm`) |
|---|---|---|---|
| **Primary Focus** | Systems language (LLVM, native + Wasm) with ownership safety and no lifetimes | Formally verified systems code proved down to x86 via AnTT | Full-stack apps & services built for vibe coders, builders, and AI agents |
| **Ship Today?** | Pre-alpha (unaudited; study, don't ship yet) | Unmaintained research preview | Self-hosted (`Stage 2 == 3`) powering live services (`bitmunk.ai`, `acorns.bitmunk.ai`) |
| **Anti-Slop Gates** | Ownership, typed effects, refinement types | Contract proofs | 10 static gates block stubs, silent errors, dead code, clone bloat, and untested code |
| **AI & Security** | No built-in AI operators or taint/secret types | No built-in AI operators or taint/secret types | First-party `decide<T>` / `answer<T>`, `Untrusted<T>` taint tracking, `Secret<T>` redaction |
| **Packaging** | Native/Wasm; containers are DIY | Research toolchain | `acorn` Merkle capability locks + `bmdock` ~3.5 MB `FROM scratch` OCI images |

See the full side-by-side breakdown (including Python, JavaScript, Go, and Rust) at **[bitmunk.ai/compare](https://bitmunk.ai/compare)**.

---

## Quick Example

```bm
module triage uses { ai.decide, ai.answer }
import types;

@intent("Classify ticket concurrently via decide<T> and draft reply via answer<T>")
pub fn triage_ticket(raw: Untrusted<Str>) -> Result<TriageOutcome, Str> {
    let ticket = Json.decode_validated<Ticket>(raw)?;
    let ctx = build_context(ticket);

    let batch = par {
        route_dec: decide<Queue>(ctx, "Which support queue owns this ticket?"),
        urg_dec: decide<Score<1, 5>>(ctx, "Rate ticket urgency from 1 (low) to 5 (critical)."),
        urgent_flag: decide<Bool>(ctx, "Does this ticket require immediate human escalation?"),
    } timeout(10s);

    let route = batch.route_dec?;
    let urg = batch.urg_dec?;
    let flag = batch.urgent_flag?;

    let min_conf = min_float(min_float(route.confidence, urg.confidence), flag.confidence);
    if route.route_review || min_conf < 0.70 || flag.value || ticket.amount >= 5000.00d {
        let audit = format_escalation_audit(ticket, route.value, urg.value, "escalated");
        return .Ok(TriageOutcome {
            ticket_id: ticket.id,
            queue: route.value,
            urgency: urg.value,
            is_urgent: flag.value,
            confidence: min_conf,
            escalated: true,
            review_reason: audit,
            reply_subject: "",
            reply_body: "",
        });
    }

    let draft = answer<DraftReply>(ctx, "Write a concise, polite support reply JSON.")?;
    return .Ok(TriageOutcome {
        ticket_id: ticket.id,
        queue: route.value,
        urgency: urg.value,
        is_urgent: flag.value,
        confidence: min_conf,
        escalated: false,
        review_reason: "",
        reply_subject: draft.subject,
        reply_body: draft.body,
    });
}
```

---

## Architecture (Self-Hosted Bitmunk Compiler)

```mermaid
flowchart TD
    SRC["Bitmunk Source (.bm + acorn.bm)"] --> LEX["core/compiler/src/lexer.bm: Lexer (No Prose Comments)"]
    LEX --> PARSE["core/compiler/src/parser_*.bm: LL(1) Parser & Recursive AST"]
    PARSE --> SEMA["core/compiler/src/sema*.bm: Budgets, Stubs, Tests & Capability Checks"]
    SEMA --> EMIT["core/compiler/src/emit_c*.bm: Strict UB-Free C11 + Atomic Liveness Counters"]
    EMIT --> CLANG["clang -O2/-O3 + libbitmunk_core.a (or libbitmunk_rt.a + optional libbitmunk_ai.a)"]
    CLANG --> BIN["Standalone Native Machine-Code Binary"]
    BIN --> LIVE[".bitmunk/liveness.json (atexit + SIGUSR1)"]
    LIVE --> DEAD["acorn deadcode --json"]
```

---

## Install (Prebuilt Binaries — No Rust Required)

Install or update the prebuilt `bitmunk` (self-hosted), `acorn`, `bitmunk-core`, and `bmdock` binaries on macOS or Linux (requires `clang` to link compiled programs):

```bash
curl -fsSL https://github.com/bitmunk-ai/bitmunk/releases/latest/download/install.sh | sh
export PATH="$HOME/.bitmunk/bin:$PATH"
```

`install.sh` is idempotent: it installs when missing, atomically updates when older, and skips in ~0.2s if already on the latest release (flags: `--check`, `--force`, `--quiet`). Installed prebuilt `acorn` and `bitmunk` binaries also auto-update to `releases/latest` every 15 minutes (`BITMUNK_UPDATE_CHECK_TTL_SEC`, default `900`), guarded against overwriting local monorepo checkouts (`BITMUNK_NO_AUTO_UPDATE=1` or `ACORN_OFFLINE=1` to opt out). Trigger a check or update manually at any time:

```bash
acorn upgrade --check
acorn upgrade
bitmunk upgrade
```

To pin a specific release or custom directory:

```bash
curl -fsSL https://github.com/bitmunk-ai/bitmunk/releases/latest/download/install.sh | \
  BITMUNK_VERSION=v0.6.7 BITMUNK_INSTALL_DIR="$HOME/.local/bitmunk" sh
```

### Manual Download

Download the tarball for your platform from [Releases](https://github.com/bitmunk-ai/bitmunk/releases), verify against `SHA256SUMS.txt`, extract, and add its `bin/` directory to `PATH`:

```bash
tar -xzf bitmunk-v0.6.7-x86_64-unknown-linux-gnu.tar.gz
export PATH="$PWD/bitmunk-v0.6.7-x86_64-unknown-linux-gnu/bin:$PATH"
```

Each release archive is self-contained:
- `bin/bitmunk` — Offline self-hosted Bitmunk compiler
- `bin/acorn` — Standalone Acorn package manager & plugin host (`acorn <cmd>` dispatches to `acorn-<cmd>`)
- `bin/bitmunk-core` — Standalone pure-Bitmunk proof certificate checker (`core/verifier/`)
- `bin/bmdock` — Standalone `FROM scratch` OCI container builder
- `lib/libbitmunk_core.a` — Slim core + OS + crypto runtime (ARC, collections, JSON, Decimal, Uuid, gzip, fs/env/proc, liveness, SHA-256/HMAC/Argon2 — zero tokio/reqwest/HTTP/AI)
- `lib/libbitmunk_rt.a` — Full native runtime (adds M:N scheduler + HTTP client/server)
- `lib/libbitmunk_ai.a` — Optional AI operator runtime (linked only when `decide` or `answer` is used)
- `lib/musl/libbitmunk_*.a` — Static musl archives on Linux release tarballs (required for `--static`, `--docker`, and `bmdock build <dir>`)
- `include/bitmunk_{core,os,crypto,net,ai}.h` — Modular C11 runtime ABI headers

Each GitHub Release also attaches `bitmunk-<tag>-bootstrap.c`—a portable, self-emitted strict C11 compiler source for porting Bitmunk to new architectures or air-gapped source-only bootstrapping.

---

## Self-Hosted Compiler (`core/compiler/`), Standalone Acorn (`core/acorn/`) & Fixed-Point Bootstrap

The offline Bitmunk compiler lives in [`core/compiler/`](core/compiler/) and the standalone Acorn package manager lives in [`core/acorn/`](core/acorn/) (modular `.bm` files, zero prose comments, every file `<= 500` lines, every function `<= 100` lines, `ai_profile: "none"` linking zero AI symbols).

Contributors actively editing `bitmunk-ai/bitmunk` follow the N-1 bootstrap contract in [`COMPATIBILITY`](COMPATIBILITY) (`MIN_BOOTSTRAP_VERSION=0.5.0`, `MIN_RUNTIME_ABI_VERSION=0.5.0`) — default builds, CI, and releases compile `HEAD` using a published prebuilt seed:

```bash
# Default bootstrap: auto-updates prebuilt seed to latest release,
# builds core/runtime/, proves Seed -> 1 -> 2 == 3, verifies symbol hygiene, runs inline tests,
# and builds standalone bin/acorn and bin/bitmunk-core
make bootstrap

# Fast bootstrap using prebuilt runtime archives (zero Rust/Cargo!)
make bootstrap-fast

# Verify N-1 compatibility (proves v${MIN_BOOTSTRAP_VERSION} from COMPATIBILITY compiles HEAD)
make verify-compat

# Build bmdock and other standalone tools (plus musl static archives on Linux)
make runtime-musl tools

# After the initial bootstrap, rebuild bin/bitmunk, bin/acorn, and bin/bitmunk-core using Bitmunk itself (zero Rust/Cargo!)
make selfhost

# Emit a portable C11 compiler source for porting to a new architecture
make emit-bootstrap-c

# Bootstrap from a portable C11 release asset (bitmunk-<tag>-bootstrap.c)
./scripts/bootstrap.sh --from-c /path/to/bitmunk-v0.6.7-bootstrap.c
```

`make bootstrap` (alias: `make`) runs [`scripts/bootstrap.sh`](scripts/bootstrap.sh), which verifies:
1. `stage2.c` and `stage3.c` are **byte-identical** (`diff -u` exits `0`).
2. `bitmunk-stage2`, `bin/acorn`, and `bin/bitmunk-core` contain **zero** `bm_ai_`, `bm_http_`, `bm_par_run`, `bm_race_run`, `reqwest`, or `tokio` symbols (linked against slim `libbitmunk_core.a`).
3. All inline self-hosted tests pass (`bin/bitmunk test core/compiler` and `bin/bitmunk test core/verifier`).

---

## Prerequisites & Building

- **Required**: **Clang / LLVM** (`clang`), `make`.
- **Native runtime build**: **Rust** (`rustc`/`cargo`) to compile `core/runtime/` (`libbitmunk_core.a`, `libbitmunk_rt.a`, `libbitmunk_ai.a`), skipped when running `make bootstrap-fast`. Default bootstrapping uses a published prebuilt Bitmunk seed (`COMPATIBILITY`); new-architecture or air-gapped ports use `./scripts/bootstrap.sh --from-c bitmunk-<tag>-bootstrap.c`.

Once bootstrapped, artifacts live in `bin/` and `lib/`:
- `bin/bitmunk` — **Offline self-hosted Bitmunk compiler** (built from `core/compiler/`, zero `net` capability)
- `bin/acorn` — **Standalone Acorn package manager & plugin host** (built from `core/acorn/` by `bin/bitmunk`)
- `bin/bitmunk-core` — **Standalone pure-Bitmunk proof certificate checker** (built from `core/verifier/`, dual-built by seed and `bin/bitmunk`)
- `bin/bmdock` — Standalone `FROM scratch` OCI container builder (built with `make tools`; validates static ELF linkage so dynamic glibc binaries are rejected)
- `lib/libbitmunk_core.a` — Slim core + OS + crypto native runtime (zero tokio/reqwest/HTTP/AI)
- `lib/libbitmunk_rt.a` — Full native runtime (adds `bm-net`: M:N scheduler + HTTP client/server)
- `lib/libbitmunk_ai.a` — Optional AI operator runtime (linked only when `decide` or `answer` is used)
- `lib/musl/libbitmunk_*.a` — Static musl runtime archives (built via `make runtime-musl` on Linux; bundled in Linux release tarballs)

### Cutting a New GitHub Release

Pushing to `main` with a bumped `version` in `core/compiler/acorn.bm` and a matching non-empty `## [X.Y.Z]` section in `CHANGELOG.md` **automatically compiles and publishes** the GitHub Release (marked `--latest` when neither draft nor prerelease) for Linux (`x86_64`, `aarch64`) and macOS (`arm64`, cross-compiled `x86_64` including `bmdock`)—no manual `git tag` is required. Pushing a matching `v*` tag or running the **Release** workflow via `workflow_dispatch` is also supported.

---

## Quickstart

```bash
export PATH="$PWD/bin:$PATH"

# Use the offline self-hosted Bitmunk compiler
bitmunk --version
bitmunk upgrade --check
bitmunk check core/compiler --json
bitmunk test core/compiler
bitmunk run path/to/hello.bm
bitmunk build path/to/app -o /tmp/app --emit-c /tmp/app.c

# Use standalone Acorn for templates, remote registry/git resolution, content-addressable store, and publishing
acorn templates
acorn upgrade
acorn new hello_bm --template cli
acorn new my_tracker --template tracker
acorn add bm_web_kit
acorn add bm_odm --git https://github.com/bitmunk-ai/acorns --tag bm_odm-v0.3.0 --subdir packages/bm_odm
acorn check hello_bm --json
acorn test hello_bm --json
acorn build hello_bm
./hello_bm/target/hello_bm
acorn deadcode hello_bm --json
acorn map hello_bm --json
acorn store status
acorn search bm_web
acorn publish ./my_pkg --repo https://github.com/myorg/my_pkg --tag v0.1.0 --dry-run

# Compile directly to a single-binary FROM scratch Docker/OCI image (powered by bmdock)
make runtime-musl tools
bitmunk build ./my_app --docker -t bitmunk/my_app:v1 --load
docker run --rm --read-only bitmunk/my_app:v1

# Daemonless push directly to an OCI registry (no Docker daemon required)
BMDOCK_TOKEN=... acorn build ./my_app --docker -t ghcr.io/myorg/my_app:v1 --push
```

> **Note**: `bin/bitmunk` (`core/compiler/`) is the offline self-hosted compiler (automatically enforcing `acorn.lock.json` Merkle hashes unless `--unlocked` is passed), and `bin/acorn` (`core/acorn/`) is a standalone Bitmunk package manager with a `pnpm`-style content-addressable store (`~/.acorn/store/v1/<sha256_merkle>`), remote registry and Git/tarball resolution (`ACORN_REGISTRY_URL`, default `https://acorns.bitmunk.ai`, `ACORN_OFFLINE=1` for offline mode), `acorn publish`, 11 quick-start/platform templates (including `tracker`, `crm`, `saas`, and `game`), and `acorn-<cmd>` plugin dispatch. `core/stage0/bitmunk_stage0.c` is an opt-in cold-genesis C11 snapshot promoted only via `make promote-stage0`.

---

## Bitmunk Ecosystem & Repository Split

Bitmunk is organized into focused repositories with independent SemVer releases—updating packages or web apps requires zero `stage0` or Rust runtime rebuilds. When you run `acorn add <pkg>` or `acorn install`, `acorn` queries `acorns.bitmunk.ai` (or `ACORN_REGISTRY_URL`), downloads the tagged GitHub/Git tarball, verifies its SHA-256 Merkle digest against the registry and `acorn.lock.json`, and stores it under `~/.acorn/store/v1/<sha256_merkle>`.

| Repository | Contents & Role | Releases / Live Endpoint |
|---|---|---|
| [`bitmunk-ai/bitmunk`](https://github.com/bitmunk-ai/bitmunk) | Core language, offline self-hosted compiler (`bitmunk`), standalone Acorn CLI (`acorn`), pure-Bitmunk `.bmcert` proof verifier (`bitmunk-core`), modular static runtimes, `bmdock` `FROM scratch` OCI container builder, and core language examples. | Toolchain SemVer (`v0.6.7`) |
| [`bitmunk-ai/acorns`](https://github.com/bitmunk-ai/acorns) | Official first-party Acorn packages and showcase examples. | Per-package tags (`<pkg>-vX.Y.Z`) |
| [`bitmunk-ai/registry`](https://github.com/bitmunk-ai/registry) | Native Bitmunk service indexing GitHub/Git tags, capability ceilings, and SHA-256 Merkle digests. | [`https://acorns.bitmunk.ai`](https://acorns.bitmunk.ai) |
| [`bitmunk-ai/website`](https://github.com/bitmunk-ai/website) | Native Bitmunk HTTP server and interactive compiler workbench. | [`https://bitmunk.ai`](https://bitmunk.ai) |
| [`bitmunk-ai/acornpay`](https://github.com/bitmunk-ai/acornpay) | Formally `@verified` AI Mini-Bank showcase built in Bitmunk. | Independent SemVer |

### Included Core Examples

| Project | Description | Try It |
|---|---|---|
| [`examples/ai_triage_engine`](examples/ai_triage_engine) | Multi-module support triage using `Untrusted<Str>`, `where`-validated `Decimal`/`Uuid` structs, parallel `par` `decide<Queue>` + `decide<Score<1, 5>>` + `decide<Bool>`, `answer<DraftReply>`, mocked TDD, live AI test, and runtime dead-code demo. | `acorn test examples/ai_triage_engine --json`<br>`acorn test examples/ai_triage_engine --live-ai --json` *(requires `GEMINI_API_KEY`)* |
| [`examples/verified_triage_core`](examples/verified_triage_core) | Formally `@verified` pure decision core with `@spec` helpers, `requires`/`ensures`, loop invariants, `.bmcert` v1 certificate generation, and `bitmunk-core` independent verification. | `bitmunk report examples/verified_triage_core --no-cache --json`<br>`bitmunk test examples/verified_triage_core --json` |

---

## Repository Layout

```text
bitmunk/
├── COMPATIBILITY               # N-1 MIN_BOOTSTRAP_VERSION & MIN_RUNTIME_ABI_VERSION contract
├── core/                       # Language Core & Toolchain
│   ├── compiler/               # Offline self-hosted Bitmunk compiler (acorn.bm + src/*.bm)
│   ├── acorn/                  # Standalone Acorn package manager, remote fetcher, store, templates & plugin host
│   ├── verifier/               # Standalone pure-Bitmunk .bmcert v1 proof checker (bin/bitmunk-core)
│   ├── include/                # Modular C11 ABI headers (bitmunk_{core,os,crypto,net,ai}.h)
│   └── runtime/                # Modular static runtime workspace
│       ├── bm-core/            # ARC, strings, bytes, gzip, Decimal, Uuid, CoW collections, JSON
│       ├── bm-os/              # io, fs, env, cli args, proc, liveness telemetry
│       ├── bm-crypto/          # SHA-256, HMAC-SHA256, Argon2id
│       ├── bm-net/             # Tokio M:N scheduler, BmChannel, HTTP client/server
│       ├── core-static/        # Slim libbitmunk_core.a (bm-core + bm-os + bm-crypto; zero net/tokio/AI)
│       ├── rt-static/          # Full libbitmunk_rt.a (bm-core + bm-os + bm-crypto + bm-net)
│       └── ai/                 # Optional libbitmunk_ai.a (Laya, Gemini Decision 2, Cascade, Qwen, Gemini)
├── tools/                      # Standalone Bitmunk tools
│   └── bmdock/                 # Standalone FROM scratch Docker/OCI container builder (bin/bmdock)
├── examples/                   # ai_triage_engine, verified_triage_core
├── scripts/                    # bootstrap.sh, package-release.sh, install.sh
├── Makefile                    # Entrypoints: bootstrap (default), bootstrap-fast, verify-compat, emit-bootstrap-c, selfhost, runtime-musl, tools, test
├── skill/SKILL.md              # Agent skill for writing and maintaining Bitmunk code
└── docs/                       # Full language, stdlib, AI, Acorn, verification, and compiler documentation
```

> **Looking for packages or web apps?** First-party Acorn packages and package showcase examples live in [`bitmunk-ai/acorns`](https://github.com/bitmunk-ai/acorns); the package registry service lives in [`bitmunk-ai/registry`](https://github.com/bitmunk-ai/registry); and the website lives in [`bitmunk-ai/website`](https://github.com/bitmunk-ai/website).

---

## Documentation

- [**The Bitmunk Manifesto**](MANIFESTO.md) — The philosophy, core values, and decision compass behind Bitmunk for humans and AI agents.
- [**Standard Library Reference**](docs/stdlib-reference.md) — Complete callable signatures, return/error types, `http.serve`/`http.request` contracts, `Interp` auto-escaping, and unexposed API table.
- [**Language Reference**](docs/language-reference.md) — Grammar, escapes, keywords, 7-pillar data types, `let`/`var`, `where` refinements, `defer`, generics, dot-syntax enums, `@verified`/`@spec`, M:N concurrency, and web primitives.
- [**AI Operators (`decide` & `answer`)**](docs/ai-operators.md) — Laya, Gemini Decision 2, Cascade, Qwen, Gemini drivers, mocking, profile precedence, and runtime configuration.
- [**Anti-Pitfall Gates, TDD & Dead-Code Telemetry**](docs/anti-pitfall-gates.md) — Complete compiler diagnostic catalog, exact JSON schemas, `.bitmunk/liveness.json`, and `bitmunk map`.
- [**Acorn Package Manager**](docs/acorn-package-manager.md) — `acorn.bm` manifest specification, `acorn.lock.json` Merkle verification, capability sandboxing, and CLI reference.
- [**Verification Threat Model & TCB**](docs/THREAT_MODEL.md) — What `@verified` and `bitmunk-core` guarantee, LIA solver limits, `--emit-cert` audit workflow, and mutation testing.
- [**Compiler Architecture & Self-Hosting**](docs/architecture-and-selfhosting.md) — Self-hosted `core/compiler/` (incl. MIR/VC modules), standalone `core/acorn/`, `core/verifier/`, modular C11 ABI & `core/runtime/`, `COMPATIBILITY` N-1 bootstrap (`Seed → 1 → 2 == 3`), and per-release portable C11 `bitmunk-<tag>-bootstrap.c` assets.
- [**LLM Agent Skill (`skill/SKILL.md`)**](skill/SKILL.md) — Compact prompt/skill reference designed for coding agents.
