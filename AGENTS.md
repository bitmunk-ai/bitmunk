# AGENTS.md — Bitmunk Monorepo Instructions

This file defines mandatory conventions, workflows, and release rules for coding agents working in `bitmunk-ai/bitmunk`.

## 1. Repository Overview (Toolchain Repo)

Ecosystem packages and production apps live in sibling repositories:
- **`bitmunk-ai/acorns`** — Reusable Acorn packages (`bm_json`, `bm_web_kit`, `bm_base64`, `bm_nb3`, `bm_odm`) and package examples.
- **`bitmunk-ai/registry`** — Native Bitmunk Acorn package registry (`acorns.bitmunk.ai`).
- **`bitmunk-ai/website`** — Native Bitmunk HTTP server (`bitmunk.ai`).

Inside `bitmunk-ai/bitmunk`:

- **`core/`** — Language core and toolchain:
  - `core/compiler/` — Offline self-hosted Bitmunk compiler (`bin/bitmunk`, zero `net` capability).
  - `core/acorn/` — Standalone Acorn package manager, remote registry/git fetcher, content-addressable store, templates, and plugin host (`bin/acorn`).
  - `core/verifier/` — Standalone pure-Bitmunk `.bmcert` v1 proof certificate checker (`bin/bitmunk-core`).
  - `core/runtime/` — Modular static Rust runtime archives (`libbitmunk_core.a`, `libbitmunk_rt.a`, `libbitmunk_ai.a`).
  - `core/include/` — Modular C11 ABI headers (`bitmunk_{core,os,crypto,net,ai}.h`).
  - `core/stage0/` — Opt-in cold-genesis self-emitted strict C11 bootstrap snapshot (`core/stage0/bitmunk_stage0.c`, compiled only via `make bootstrap-stage0` and promoted via `make promote-stage0`). **Never edit `bitmunk_stage0.c` by hand or add features to `core/stage0/`.**
- **`COMPATIBILITY`** — Shell-sourceable N-1 bootstrap contract (`MIN_BOOTSTRAP_VERSION`, `MIN_RUNTIME_ABI_VERSION`). **N-1 rule:** never use newly introduced language syntax/features inside `core/compiler/`, `core/acorn/`, `core/verifier/`, or `tools/bmdock/` until a release supporting them is published on GitHub Releases AND `MIN_BOOTSTRAP_VERSION` is bumped to that version.
- **`tools/`** — Standalone tools: `bmdock` (daemonless `FROM scratch` static musl OCI container compiler).
- **`examples/`** — Core toolchain examples: `ai_triage_engine` and `verified_triage_core`.
- **`skill/SKILL.md`** — Canonical Bitmunk language reference, anti-pitfall rules, stdlib summary, and agent onboarding guide.

> **Mandatory prebuilt-only rule for downstream work:** When working on websites, apps, packages, or scripts (even when `bitmunk-ai/bitmunk` is mounted in the workspace), **NEVER** run `make bootstrap` or build `bitmunk-ai/bitmunk` from source. Always install/update via `curl -fsSL https://github.com/bitmunk-ai/bitmunk/releases/latest/download/install.sh | sh` and use `$HOME/.bitmunk/bin` (which auto-updates every 15 minutes via `acorn upgrade` / `bitmunk upgrade`).

## 2. Mandatory Rule: Version Bump & Changelog Update on Every Major Change

Every time you make a major change in the project—such as adding a new language, compiler, or runtime feature; introducing a breaking change; completing a major performance or architectural overhaul; or shipping a major tooling capability—you **MUST** bump the version number (following [Semantic Versioning](https://semver.org/spec/v2.0.0.html)) and update [`CHANGELOG.md`](CHANGELOG.md) (following [Keep a Changelog](https://keepachangelog.com/en/1.1.0/)) **in the same change before finalizing commits**.

### Bumping the Bitmunk Toolchain Version (`X.Y.Z`)

Update all synchronized toolchain version surfaces together:

- **Package manifests (`acorn.bm`)**:
  - `core/compiler/acorn.bm` *(authoritative version read by `.github/workflows/release.yml` when resolving `v<version>`)*
  - `core/acorn/acorn.bm`
  - `core/verifier/acorn.bm`
  - `tools/bmdock/acorn.bm`
  - `examples/ai_triage_engine/acorn.bm` and `examples/verified_triage_core/acorn.bm`
- **CLI `--version` / usage banners**:
  - `core/compiler/src/driver.bm` (`bitmunk <X.Y.Z> (self-hosted)` in `drv_usage` and `drv_main`)
  - `core/acorn/src/main.bm` (`acorn <X.Y.Z> (standalone Bitmunk package manager)` in `acorn_usage` and `acorn_main`)
  - `core/acorn/src/upgrade.bm` (`current_toolchain_version()`) and `core/compiler/src/auto_update.bm`
  - `core/acorn/src/store.bm` (`bmdock` entry in `builtin_catalog()`)
  - `core/verifier/src/main.bm` (`bitmunk-core <X.Y.Z>` in usage and `version` command)
  - `tools/bmdock/src/main.bm` (`bmdock <X.Y.Z>`)
- **Docs & installer examples**:
  - Update pinned version examples in `README.md`, `skill/SKILL.md`, `docs/stdlib-reference.md`, `docs/language-reference.md`, `docs/acorn-package-manager.md`, `scripts/install.sh`, and `.github/workflows/release.yml`.

Leave `core/runtime/Cargo.toml` at its internal `0.1.0` crate version unless explicitly versioning the Rust runtime crates.

### Updating `CHANGELOG.md` & Automatic GitHub Releases

- Add or update the top dated release heading `## [X.Y.Z] - YYYY-MM-DD` (using the current date) right below the header preamble.
- Group notable entries under `### Added`, `### Changed`, `### Fixed`, `### Removed`, or `### Security`.
- Pushing to `main` with a bumped `core/compiler/acorn.bm` version and a non-empty `## [X.Y.Z]` section in `CHANGELOG.md` **automatically compiles and publishes** the GitHub Release (marked `--latest` when neither draft nor prerelease) via `.github/workflows/release.yml` — **no manual `git tag` is required**. (Pushing `v*` tags and `workflow_dispatch` remain supported.) The heading version MUST match `core/compiler/acorn.bm` (`X.Y.Z` without a leading `v`).

## 3. Build, Self-Host & Verification Workflow *(Contributors Editing `bitmunk-ai/bitmunk` Only)*

- `make bootstrap` — Zero-`stage0` default bootstrap: auto-updates a prebuilt seed to `releases/latest` (per `COMPATIBILITY`), builds `core/runtime/`, proves `Seed -> 1 -> 2 == 3`, checks zero AI/HTTP/tokio symbol hygiene, runs inline tests, and builds standalone `bin/acorn` + `bin/bitmunk-core`.
- `make bootstrap-fast` — Fast bootstrap using prebuilt runtime archives (zero Rust/Cargo).
- `make verify-compat` — Proves `v${MIN_BOOTSTRAP_VERSION}` from `COMPATIBILITY` compiles `HEAD` (run automatically on every PR/push in CI).
- `make bootstrap-stage0` — Opt-in cold-genesis fallback compiling `core/stage0/bitmunk_stage0.c`.
- `make selfhost` — Zero-Rust rebuild of `bin/bitmunk`, `bin/acorn`, and `bin/bitmunk-core` using Bitmunk itself.
- `make runtime-musl tools` — Build Linux static musl runtime archives (`lib/musl/*.a`) and standalone `bin/bmdock`.
- `make test` — Run all core, tool, and example test suites (excludes `test-stage0`; run `make test-stage0` explicitly if needed).

Fast inner-loop commands:

```bash
BITMUNK_HOME="$PWD" bin/bitmunk check <path> --json
BITMUNK_HOME="$PWD" bin/bitmunk test <path> --json
BITMUNK_HOME="$PWD" bin/bitmunk report <path> --no-cache --json
BITMUNK_HOME="$PWD" bin/acorn verify <path> --json
```

## 4. Mandatory Language, Security & Deployment Standards

- **Language & Anti-Pitfall Gates** (`skill/SKILL.md`):
  - Zero prose comments: `//` and `/* ... */` are lex errors (`E_PROSE_COMMENT_BANNED`) in `.bm` and `acorn.bm`. Use `@intent("...")` and `@desc("...")` attributes instead.
  - Strict `let` (read-only) vs `var` (mutable); explicit `return` on all non-`Unit` paths and explicit `yield` in multi-statement value blocks.
  - Mandatory non-tautological inline `test "..." { ... }` blocks for every non-`main` function.
  - Always pass explicit type arguments `Map.new<Str, V>()` (never bare `Map.new()`).
  - Never weaken `ensures`, strengthen `requires`, delete `where`, or drop `@verified` just to make a check pass.
- **`Secret<Str>` Hygiene & Bitmunk Typed RPC** ([`.agents/rules/bitmunk-typed-rpc-and-secrets.md`](.agents/rules/bitmunk-typed-rpc-and-secrets.md)):
  - Type all API keys, bearer tokens, session cookies, webhook secrets, and signing keys as `Secret<Str>` via `bm_web_kit.auth`; unwrap strictly inside `Secret.expose` under `uses { secret.expose }`.
  - Prefer Bitmunk Typed RPC (`POST /rpc/<proc>`, `Json.schema<T>()`, `GET /rpc/schema.json`, `GET /rpc/client.js`) over ad-hoc REST or GraphQL.
- **Container Packaging (`bmdock`)** ([`.agents/rules/bmdock-deploy.md`](.agents/rules/bmdock-deploy.md)):
  - Package and deploy Bitmunk services as minimal daemonless `FROM scratch` static musl OCI images via `bmdock` / `bitmunk build <path> --release --static --docker -t <ref>`.
  - Use `--no-build --base-image=osonly24 --run-upload` **only** when deploying to a GCP Starter Tier project that blocks custom images / Artifact Registry.

## 5. Mandatory Rule: Git Commit Messages (The 7 Rules)

Every Git commit in this repository **MUST** strictly follow [the seven rules of a great Git commit message](https://cbea.ms/git-commit/):

1. **Separate subject from body with a blank line.**
2. **Limit the subject line to 50 characters.**
3. **Capitalize the subject line.**
4. **Do not end the subject line with a period.**
5. **Use the imperative mood in the subject line** (*"If applied, this commit will `<subject>`"*).
6. **Wrap the body at 72 characters.**
7. **Use the body to explain *what* and *why* vs. *how*.**

Additional commit conventions:
- **Never name commits after plan milestones** (no `M1`, `M2`, `Milestone 1`, `Step 3`, etc.) and avoid `feat(...):` / `fix(...):` prefixes that break capitalization or the 50-character budget. Describe the change itself.
- Verify subject length (`<= 50`), capitalization, imperative mood, no trailing period, and body line length (`<= 72`) before creating or amending commits.

