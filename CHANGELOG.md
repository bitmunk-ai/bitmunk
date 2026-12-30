# Changelog

All notable changes to Bitmunk are documented in this file.

The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [0.6.7] - 2026-12-30

### Added
- **Statement-Level `@note("...")` Rationale Attribute (`core/compiler/src/parser_note.bm`, `parser_expr.bm`, `sema.bm`)**:
  - Added `@note("...")` as a prefix attribute on statements inside `{ ... }` blocks for non-obvious inline rationale while keeping `//` and `/* */` banned (`E_PROSE_COMMENT_BANNED`). Rejects empty strings, non-string args, item-level `@intent`/`@desc` inside blocks, and dangling `@note` before `}` with `E_INVALID_NOTE_ATTR`.
- **Concise 2-Segment Package-Root Resolution (`core/compiler/src/parser_expr.bm`, `parser_pat.bm`, `sema_resolve_ty.bm`, `sema_resolve_expr.bm`)**:
  - Enabled 2-segment `<dep>.<sym>` paths for declared external dependencies across types, generic types, struct literals, function calls, generic calls, enum variants (`<dep>.<Enum>.<Variant>`), and `match` patterns. Resolves `lib.bm` facade exports first, then unique `pub` exports across `<dep>/src/*.bm`, rejecting ambiguous exports with `E_AMBIGUOUS_SYMBOL` and private items with `E_PRIVATE_SYMBOL`.
  - Preserved 3-segment `<dep>.<mod>.<sym>` for explicit disambiguation and intra-package `self.<mod>.<sym>` so `self.<field>` in `where` clauses is never shadowed.
- **Extended Pure Stdlib Support in `@spec` & Direct Inline `where` Methods (`core/compiler/src/sema_contracts.bm`, `emit_c_json_meth.bm`, `emit_c_json_val.bm`)**:
  - Expanded `@spec` functions and contracts to all pure read-only stdlib methods (`.parse_int`, `.parse_float`, `.unwrap_or`, `.split`, `.find`, `.to_lower`, `.to_upper`, `.replace`, `List.get`, `Map.get`, `Set.contains`, `Json.*`, `Decimal.parse`, `Uuid.parse`, etc.) and pure static constructors while keeping `Uuid.v4`, `Instant.*`, and mutating methods forbidden.
  - Extracted inline `where` C11 method emission into `emit_c_json_meth.bm` and guided multi-step pure validation (such as `.parse_int()` / `.split()`) into `@spec fn` helpers instead of silently falling back or failing at C compile time.

### Changed
- **Documentation, Drift Gate & Version Sync (`skill/SKILL.md`, `core/compiler/src/driver_guide.bm`, `driver_guide_topics.bm`, `docs/`, `README.md`)**:
  - Added `@note` to the `driver_guide.bm` drift gate and updated `driver_guide_topics.bm`, `skill/SKILL.md`, `docs/language-reference.md`, and `docs/acorn-package-manager.md` with `@note("...")`, 2-segment `<dep>.<sym>`, `@spec` pure helper examples, `bm_odm` v0.3.0 (recommended default persistence layer with 2-segment cheat-sheet), and `bmdock` `--copy` / default non-root `--user 65532:65532` guidance.
  - Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, core examples, docs, `skill/SKILL.md`, and installer references to `0.6.7`, and updated built-in Acorn catalog entry for `bm_odm` to `0.3.0`.

## [0.6.6] - 2026-12-30

### Added
- **Static Asset Bundling in `bmdock` & `bitmunk build --docker` (`tools/bmdock/src/assets.bm`, `tar.bm`, `oci.bm`, `main.bm`, `core/compiler/src/driver_opts.bm`, `driver_build.bm`)**:
  - Added repeatable `--copy <src>:<dst>` (and `--copy=<src>:<dst>`) flag on both `bmdock build` and `bitmunk build --docker` to package static files and recursive directories (e.g., `web:/web`) directly into `FROM scratch` OCI container layers with deterministic lexicographic ordering, `0755`/`0644` permissions, traversal protection, entrypoint collision checks, and POSIX USTAR prefix splitting for paths up to 254 bytes.
- **Bundled Linux musl `libunwind.a` (`.github/workflows/release.yml`, `scripts/package-release.sh`, `Makefile`, `core/compiler/src/build_cache.bm`)**:
  - Bundled LLVM's self-contained musl `libunwind.a` into `lib/musl/libunwind.a` inside Linux release tarballs and updated `bc_find_musl_unwind_dir(home)` to prefer `$BITMUNK_HOME/lib/musl/libunwind.a` before falling back to `rustc --print sysroot`, enabling `--static` and `bmdock` on GCC 13+ Linux systems with only `musl-tools` and `clang` (no Rust toolchain required).

### Fixed
- **Strict `match` Pattern, `?` Operator, and `.unwrap()`/`.expect()` Type Checking (`core/compiler/src/typecheck_pat.bm`, `typecheck.bm`, `typecheck_calls.bm`)**:
  - Validated `match` arm patterns against resolved scrutinee types (`.Some`/`.None` require `Option<T>`, `.Ok`/`.Err` require `Result<T, E>`, `true`/`false`/int/str/char literals require matching scalar types, and `.Variant` requires a declared variant with matching binder arity), eliminating silent typecheck passes that previously failed during C compilation.
  - Validated postfix `?` (`ETry`) operands require `Result<T, E>` or `Option<T>` and restricted `.unwrap()` / `.expect(...)` strictly to `Option<T>` and `Result<T, E>`.
  - Added actionable hints when `Option` patterns, `?`, or `.unwrap*` are used on `Json` reminding callers that `Json.get_field`/`Json.at` return `Json` (not `Option<Json>`).

### Changed
- **Agent Guidance & Version Sync (`skill/SKILL.md`)**:
  - Documented exact `Json` method return types (`.get_field(k) -> Json`, `.at(i) -> Json`, `.as_str() -> Option<Str>`, etc.), `bmdock --copy <src>:<dst>`, and bundled `lib/musl/libunwind.a` in `skill/SKILL.md`.
  - Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, core examples, docs, `skill/SKILL.md`, and installer references to `0.6.6`.

## [0.6.5] - 2026-12-30

### Added
- **Go-Style Direct GitHub Packages & Templates (`core/acorn/src/direct.bm`)**:
  - Added first-class `github.com/<owner>/<repo>[/<subdir>][@<version>]` (and `https://github.com/...`) resolution for `acorn add`, auto-resolving monorepo (`<leaf>-v<ver>`, `<subdir>/v<ver>`) and root (`v<ver>`) tags, reading the package name from `acorn.bm`, auto-scanning required capabilities when `--allow-uses` is omitted, hydrating transitive deps, and merging `Grant` entries.
  - Added `--sha256 <hex64>` on `acorn add` for fail-closed Merkle verification on direct GitHub and `--git` installs.
  - Added remote GitHub template scaffolding via `acorn new <dir> -t github.com/<owner>/<repo>[/<subdir>][@<ver>]` (and `acorn init`), rewriting `acorn.bm`'s package name and hydrating dependencies automatically so templates scale outside the compiler binary.
  - Added automatic direct GitHub fallback for built-in vibe templates (`tracker`, `crm`, `saas`, `game`) and pinned official `bm_*@<ver>` packages when `acorns.bitmunk.ai` is unreachable.

### Removed
- **Removed Monolithic `index.json` Fallback (`core/acorn/src/remote.bm`)**:
  - Replaced the single-file `index.json` fallback with scalable `go get`-style direct GitHub specifiers (`github.com/<owner>/<repo>[/<subdir>]@<ver>`).

### Changed
- **Agent Guidance & Version Sync (`skill/SKILL.md`)**:
  - Updated `skill/SKILL.md` Section 5 to document the Go-style direct GitHub install/template workflow and `--sha256` verification.
  - Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, core examples, docs, `skill/SKILL.md`, and installer references to `0.6.5`.

## [0.6.4] - 2026-12-30

### Added
- **Static GitHub Package Index Fallback (`core/acorn/src/remote.bm`)**:
  - Added automatic fallback to `https://raw.githubusercontent.com/bitmunk-ai/acorns/main/index.json` (configurable via `ACORN_REGISTRY_FALLBACK_URL`, disabled with `none`/`0`/`off` or when a custom `ACORN_REGISTRY_URL` is set) for `acorn add`, `acorn new`, and `acorn search` when `acorns.bitmunk.ai` is blocked by sandbox proxies or firewalls.
- **Release `VERSION` Asset (`.github/workflows/release.yml`)**:
  - Published a plain-text `VERSION` asset alongside `install.sh` and `SHA256SUMS.txt` on every GitHub Release so installers and `acorn upgrade` can resolve `releases/latest` without requiring HTML page redirects.
- **Cached-Store Template Resolution (`core/acorn/src/store.bm`)**:
  - Added `store_find_cached_pkg` so offline `acorn new` / `acorn init` can reuse verified packages already cached under `~/.acorn/store/v1/`.

### Fixed
- **Installer & Self-Updater 403 on Restricted GitHub Proxies (`scripts/install.sh`, `core/acorn/src/upgrade.bm`)**:
  - Updated `scripts/install.sh` and `acorn upgrade` (`fetch_latest_tag`) to resolve `latest` via `releases/latest/download/VERSION` (and `SHA256SUMS.txt` in `install.sh`) before falling back to `HEAD /releases/latest`.
- **Fail-Closed Vibe Template Scaffolding (`core/acorn/src/templates_vibe.bm`)**:
  - Stopped `acorn new` / `acorn init` for vibe templates (`tracker`, `crm`, `saas`, `game`) from silently exiting `0` with `deps: []` when template dependencies cannot be fetched; it now exits `1` with an actionable `acorn add --git` fallback command.
- **Versioned Dependencies in `acorn publish` (`core/acorn/src/publish.bm`)**:
  - Emitted comma-separated `name@version` dependency specifiers (`"deps":"bm_web_kit@0.6.0"`) from `acorn.bm` in `POST /v1/packages` payloads so registry entries preserve pinned dependency versions.

### Changed
- **Agent Guidance & Version Sync (`skill/SKILL.md`)**:
  - Documented the automatic GitHub index fallback, manual web-fetch + `acorn add --git` workflow when `acorns.bitmunk.ai` is blocked, `install.sh` `VERSION` resolution, and Linux `musl-tools` (`musl-gcc`) prerequisite for `--static` / `bmdock`.
  - Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, core examples, docs, `skill/SKILL.md`, and installer references to `0.6.4`.

## [0.6.3] - 2026-12-29

### Added
- **Portable C11 Bootstrap Release Asset (`bitmunk-<tag>-bootstrap.c`)**:
  - Updated `.github/workflows/release.yml` to emit, compile-verify, SHA-256 checksum, and attach `bitmunk-<tag>-bootstrap.c` to every GitHub Release for porting Bitmunk to new architectures and air-gapped source-only bootstrapping.
  - Added `./scripts/bootstrap.sh --from-c <path.c>` (`BITMUNK_BOOTSTRAP_C`) and `make emit-bootstrap-c` to bootstrap from or generate a fresh portable C11 compiler source on demand.

### Removed
- **Removed Checked-In `core/stage0/` Snapshot**:
  - Deleted `core/stage0/bitmunk_stage0.c` (5.8 MB / 88k lines) and `core/stage0/README.md` from `HEAD` along with `make stage0`, `make promote-stage0`, `make bootstrap-stage0`, and `make test-stage0`, replacing the drifting checked-in C snapshot with per-release `bitmunk-<tag>-bootstrap.c` assets and the N-1 `COMPATIBILITY` bootstrap contract.

### Changed
- **Version Sync**: Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, core examples, docs, `skill/SKILL.md`, and installer references to `0.6.3`.

## [0.6.2] - 2026-12-29

### Added
- **Automatic GitHub Releases on `main` Version Bumps (`.github/workflows/release.yml`)**:
  - Added `push` triggers on `main` alongside `v*` tags with per-ref concurrency control, `COMPATIBILITY` and `CHANGELOG.md` validation, idempotent skip when `v<version>` is already published, and automatic `--latest` flagging on standard releases.
  - Added Intel macOS (`x86_64-apple-darwin`) cross-compilation, Mach-O verification, and bundle smoke tests for `bin/bmdock` alongside `bitmunk`, `acorn`, and `bitmunk-core`.
- **Built-In Automatic Toolchain Self-Updates (`acorn upgrade` / `bitmunk upgrade`)**:
  - Added `core/acorn/src/upgrade.bm` and `core/compiler/src/auto_update.bm` supporting `upgrade` / `self-update` (`--check`, `--version`, `--dir`, `--repo`, `--force`, `--auto`, `--quiet`, `--json`) with fail-closed SHA-256 verification and Linux-safe atomic directory swaps.
  - Enabled a 15-minute TTL (`BITMUNK_UPDATE_CHECK_TTL_SEC`, default `900`) automatic self-update check to `releases/latest` on installed prebuilt toolchains, with a monorepo dev-build guard and `BITMUNK_NO_AUTO_UPDATE=1` / `ACORN_OFFLINE=1` opt-outs.
  - Enhanced `scripts/install.sh` with `--check`, `--force`, `--quiet`, fast up-to-date skipping (writing `~/.acorn/toolchain_update_check.txt`), and atomic staged swaps to avoid `ETXTBSY`.
- **N-1 Binary-Compatible Bootstrap (`COMPATIBILITY`)**:
  - Added `COMPATIBILITY` defining `MIN_BOOTSTRAP_VERSION=0.5.0` and `MIN_RUNTIME_ABI_VERSION=0.5.0` so default builds, CI, and releases compile `HEAD` with a published prebuilt seed instead of compiling `core/stage0/bitmunk_stage0.c`.
  - Added `make bootstrap-fast`, `make verify-compat`, and opt-in `make bootstrap-stage0` (`--from-stage0`) targets in `Makefile`.

### Changed
- **Zero-`stage0` Default Bootstrap, CI & Releases**:
  - Switched `scripts/bootstrap.sh`, `.github/workflows/ci.yml`, and `.github/workflows/release.yml` to verify and bootstrap from `v${MIN_BOOTSTRAP_VERSION}` (or auto-updated latest release seed), removed `stage0` caching and `make test-stage0` from CI and `test-core`, and kept `core/stage0/` as an opt-in cold-genesis fallback.
- **Version Sync & Agent Setup Guidance**:
  - Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, core examples, docs, `skill/SKILL.md`, and installer references to `0.6.2`.
  - Updated `skill/SKILL.md` and `AGENTS.md` to mandate prebuilt `install.sh` installation/updates for downstream apps, websites, and packages instead of building `bitmunk-ai/bitmunk` from source.

## [0.6.1] - 2026-12-27

### Added
- **Transitive Dependency Hydration & Auto-Grant Merging (`core/acorn/src/hydrate.bm`)**:
  - Recursively hydrates and SHA-256 Merkle-verifies multi-hop sub-dependencies during both `acorn install` and `acorn add` (cycle-safe `visited` tracking, bundled-package fast path when matching expected SHA-256).
  - Automatically inspects newly added dependencies (and their transitive sub-deps) during `acorn add` and merges required `Grant { via: [...], allow_uses: [...] }` entries into `acorn.bm` and `acorn.lock.json`.
- **`bm_web_game` Ecosystem Support**:
  - Added `bm_web_game` `0.1.0` to Acorn's built-in catalog (`core/acorn/src/store.bm`), updated `bm_web_kit` to `0.6.0`, updated `game` template `recommended_bindings` to `bm_web_game,bm_web_kit,bm_json`, attached `bm_web_game` + transitive `Grant` in `templates_vibe.bm`, and switched generated `game` template code to `bm_web_game.game.*` and `bm_web_game.ui.arcade_shell_css`.

### Changed
- **Version Sync**: Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, core examples, docs, `skill/SKILL.md`, and installer references to `0.6.1` (leaving `core/stage0/bitmunk_stage0.c` untouched).

### Fixed
- **Diamond-Dependency Duplicate Codegen (`core/compiler/src/driver_load.bm`)**:
  - Switched `drv_load_pkg_deps` to two-pass loading (direct deps before recursive transitive deps) and deduplicated loaded packages by dependency key (`st.dep_names`) instead of filesystem path alone, eliminating duplicate C symbol definitions when the same dependency is reached via both a local path and the content-addressable store.

## [0.6.0] - 2026-12-27

### Added
- **Remote Registry & Git/Tarball Resolution (`core/acorn`)**:
  - Added `remote.bm` supporting `ACORN_REGISTRY_URL` (default `https://acorns.bitmunk.ai`), `/v1/packages/<name>` lookup (JSON string array or CSV `capabilities`), GitHub `codeload.github.com` tarball mapping, `#subdir=<rel>` extraction with path-traversal rejection, `git clone --depth 1` fallback, SHA-256 Merkle verification (`E_LOCKFILE_MISMATCH`), and zero-`net` execution via `curl`/`tar`/`git`.
  - Added `publish.bm` implementing `acorn publish` (`--repo`, `--tag`, `--subdir`, `--summary`, `--category`, `--dry-run`, `--json`) using `ACORN_PUBLISH_TOKEN` via an unlinked temp payload file.
  - Added `acorn add <name>[@<version>]` registry resolution, `--git`/`--tag`/`--subdir` flags, `ACORN_PACKAGES_DIR` override, automatic `acorn install` hydration on empty stores, and remote `acorn search` with offline fallback (`ACORN_OFFLINE=1`).
- **Incremental `stage0` Build & CI Caching**:
  - Converted `bin/bitmunk-stage0` in `Makefile` to a real file target depending on `core/stage0/bitmunk_stage0.c`, `core/include/*.h`, and `lib/libbitmunk_core.a`, skipped redundant `clang` recompiles in `scripts/bootstrap.sh` (override with `FORCE_STAGE0_REBUILD=1`), and avoided unnecessary `libbitmunk_*.a` mtime bumps via `cmp -s`.
  - Added `actions/cache@v4` for `bin/bitmunk-stage0` in `.github/workflows/ci.yml`.

### Changed
- **Repository Split**: Moved `packages/` (`bm_json`, `bm_web_kit`, `bm_base64`, `bm_nb3`, `bm_odm`) and package examples into `bitmunk-ai/acorns`, `apps/registry/` into `bitmunk-ai/registry`, and `apps/website/` into `bitmunk-ai/website`. Removed `packages/` bundling from `scripts/package-release.sh` and `scripts/install.sh`, and removed split test targets from `Makefile` and CI.
- **Version Sync**: Bumped core toolchain (`bitmunk`, `acorn`, `bitmunk-core`), `bmdock`, remaining examples, docs, and installer references to `0.6.0` (leaving `core/stage0/bitmunk_stage0.c` untouched).

## [0.5.0] - 2026-12-26

### Added
- **Importless Canonical Rooted Paths & Flat Module Layout**:
  - Eliminated `import` statements (`E_IMPORT_BANNED`) in favor of canonical rooted paths (`self.<mod>.<sym>` and `<dep>.<mod>.<sym>` / `<alias>.<mod>.<sym>`), flat 1-level `src/<mod>.bm` (`E_NESTED_MODULE_DIR`), strict `pub` visibility (`E_PRIVATE_SYMBOL`), lexical casing checks, derived dependency cycle/orphan detection (`E_MODULE_CYCLE`, `E_ORPHAN_MODULE`), and automated `bitmunk rewrite` / `acorn rewrite` migration.
- **Transitive Supply-Chain `Grant` Ceilings & FFI Gating**:
  - Added `Grant { via: [...], allow_uses: [...], allow_ffi: Bool }`, `Dep { as: "<alias>", allow_ffi: Bool }`, and `E_FFI_FORBIDDEN_IN_DEP` enforcement across the 12 canonical capabilities plus reserved `ffi`.
- **Scoped Zero-Vtable Capability Test Doubles (`test "..." with mock { ... }`)**:
  - Added deterministic hermetic mocks for `clock`, `rand`, `env`, `fs`, `io` (`.Silent` / `.Capture`), `proc`, zero-socket typed `HttpRequest`/`HttpResponse` `http` loopback, and per-test `cache.*` isolation.
- **Always-On Fast Check Erasure & Pruned Linear Farkas `.bmcert` Proofs**:
  - Added bounded interval + difference-constraint proof generation (`vc_fast_arith.bm`, `vc_fast.bm`), batch verification in `bitmunk-core`, and `ChkBounds` erasure emitting `bm_list_get_unchecked`.
- **`errdefer`, `@budget`, `bitmunk show`, and Offline `bitmunk guide`**:
  - Added LIFO fallible cleanup `errdefer` (`E_ERRDEFER_REQUIRES_FALLIBLE`, `E_RETURN_IN_DEFER`), `@budget(max_steps, max_heap_allocs, max_buffer_copies)` runtime caps (`E_INVALID_BUDGET_ATTR`), `@intent`/`@desc` AST metadata capture, `bitmunk show` / `acorn show`, and offline 14-topic `bitmunk guide` / `acorn guide` with a CI `SKILL.md` drift gate.
- **Reverse-Dep Selective Testing, Verdict Cache & Modular `.o` Build Cache**:
  - Added transitive test cone selection (`bitmunk test [path] --list [<sym>] [--json]`, `--only <sym>`), persistent pure/mocked pass-verdict caching (`.bitmunk/cache/verdicts_v1/`), and modular `decls.h` + `mod_<mi>.c` + `entry.c` compilation with content-addressed `.bitmunk/cache/obj/<sha256>.o` caching (single-file `--emit-c` preserved).
- **Native `setjmp` Property Testing (`Tape`) & Mutation Testing (`bitmunk mutate`)**:
  - Added `test "name" (t: Tape) { ... }`, `BmTape` / `BmPropRunner` with closure-free ShortLex shrinking, fail-closed `bt1_<hex>` replay tokens, on-demand `__bm_tape_draw_<Type>` helpers (zero `BmTypeInfo` bloat in non-AI builds), explicit `Tape.draw<T>(t)`, and `--seed` / `--seeds` / `--fuzz` / `--replay` flags.
  - Added `bitmunk mutate` / `acorn mutate` (`--only`, `--min-score`, `--json`) checking `@verified` mutants via proof and runtime mutants via a single `__bm_mutant_id()`-gated test binary.

### Changed
- **Bundled Package & Toolchain Bump**: Synchronized toolchain, `packages/bm_web_kit`, `apps/website`, `apps/registry`, and monorepo examples to `0.5.0` (`X-Powered-By: Bitmunk/0.5.0`), migrated all 185+ `.bm` files and 11 Acorn templates to importless rooted paths, and refreshed Merkle lockfiles and catalogs.

## [0.4.1] - 2026-12-26

### Added
- **The Bitmunk Manifesto on `bitmunk.ai` (`apps/website`)**:
  - Added dedicated `page_manifesto.bm` section (`#manifesto`) showcasing the Manifesto premise, quote, all six "What We Value" contrasts, and direct links to `MANIFESTO.md` (with `MANIFESTO.md` and `acorns.bitmunk.ai` indexed in `/llms.txt`).
  - Expanded the live Acorn package explorer on `bitmunk.ai` to 18 entries matching real monorepo `manifest_dir_merkle_sha256` digests, adding `bm_base64` `0.1.1`, `bm_nb3` `0.1.1`, and `acorn` `0.4.1` alongside `bm_web_kit` `0.4.2` and `bm_odm` `0.2.0`.
- **Acorn Registry `/llms.txt` & Full `v0.4.1` Catalog (`apps/registry`)**:
  - Expanded `seed_packages()` to 16 packages with exact Merkle SHA-256 hashes and symbol/test/line metrics (adding `bm_odm` `0.2.0` and `firestore_odm_service` `0.2.0`, updating all bundled packages/tools/examples).
  - Added `GET /llms.txt` on `acorns.bitmunk.ai` and updated category/capability filters to expose all 12 canonical capabilities inside semantic `<search>` landmarks.

### Changed
- **Organization URL Migration (`bitmunk-ai/bitmunk`)**: Updated repository, release, installer (`scripts/install.sh`), website, registry, README, and `SKILL.md` links from `nethunter/bitmunk` to `bitmunk-ai/bitmunk`.
- **12-Capability `bmdock` Provenance**: Updated `tools/bmdock` (`0.4.1`) `parse_provenance_json` to record `cache`, `clock`, and `rand` alongside the other 9 canonical capabilities.
- **Bundled Package Bump**: Bumped `packages/bm_web_kit` to `0.4.2` (`X-Powered-By: Bitmunk/0.4.1`).

### Fixed
- **Firestore Startup Sync (`apps/registry`)**: Added `fs_sync_seed_packages` so `acorns-registry` upserts all canonical monorepo seed records on startup via `PATCH` instead of skipping sync when the collection is non-empty.
- **Website 12-Capability Policy Verifier (`apps/website`)**: Added `cache`, `clock`, and `rand` checkboxes to `pw_cap_checkboxes` so auto-verification succeeds for `bm_web_kit` and `bm_odm`.
- **Release Workflow Stability (`.github/workflows/release.yml`)**: Passed `-- --test-threads=1` to `cargo test` and `-Wno-return-type` to all `clang -std=c11` bootstrap/cross-compile commands.

## [0.4.0] - 2026-12-26

### Added
- **Self-Emitted C11 Bootstrap Snapshot (`core/stage0/bitmunk_stage0.c`)**:
  - Replaced the retired Rust seed compiler in `core/stage0/` with a checked-in, self-emitted strict C11 snapshot compiled directly with `clang`/`gcc -std=c11 -O2` against `lib/libbitmunk_core.a` (zero Rust compiler source left in `core/stage0/`; genesis seed remains preserved in git history up to `v0.3.0`).
  - Added `make promote-stage0` to promote `core/stage0/bitmunk_stage0.c` atomically only after verifying `Stage 1 -> Stage 2 == Stage 3` fixed-point equivalence, inline compiler tests, and a clean smoke check of the newly built `bin/bitmunk-stage0`.
- **Read-Only `let`-Captured Closures in `http.serve`**:
  - `http.serve(host, port, handler)` now accepts explicit `fn(req: HttpRequest) -> HttpResponse { ... }` closures in addition to named top-level functions.
  - Statically rejects outer mutable `var` and builder (`StrBuf`/`ByteBuf`) captures (`E_IMMUTABLE_BINDING`), passes a heap-allocated env struct via `bm_http_serve`'s `void* user_ctx` (freed on bind failure), and retains `HttpResponse.{headers,body}` across concurrent requests.
- **Structural `==`, `!=`, and `assert_eq` Equality**:
  - Enabled structural equality on `Option<T>`, `Result<T, E>`, `struct`, payload and recursive `enum`, `List<T>`, `Set<K>`, and `Map<K, V>`.
  - Statically rejects `Secret<T>` (direct or transitive) with `E_SECRET_LEAK` and non-equatable opaque types (`Fn`, `Json`, `Interp`, `StrBuf`, `ByteBuf`, `Decision`) with `E_TYPE_MISMATCH`.
- **Generic `Map<K, V>` and `Set<K>` Keys (`BmKeyOps` & `*_typed` C ABI)**:
  - Added `BmKeyOps`, `bm_bytes_hash`, scale-invariant `bm_dec_hash`, `bm_uuid_hash`, and `bm_map_*_typed` / `bm_set_*_typed` in `bitmunk_core.h` and `bm-core` (keeping `BmStr` maps/sets on the existing fast path).
  - Supports `Int`, `Score<MIN, MAX>`, `Uuid`, `Decimal`, `Bool`, `Char`, `Byte`, `Duration`, `Instant`, `Unit`, `Bytes`, and equatable `struct`/`enum`/`Option`/`Result`/`Untrusted` keys, with `Map.keys() -> List<K>`.
  - Statically rejects `Float` (NaN != NaN) and unsupported key types (`List`/`Map`/`Set`/`Fn`/`Json`/`Interp`/`StrBuf`/`ByteBuf`) with `E_TYPE_MISMATCH`, `Secret<T>` keys with `E_SECRET_LEAK`, and `Json.decode_validated<T>` when `T` transitively contains non-`Str`-keyed `Map<K, V>`.

### Changed
- **Shrank Bootstrap C11 Snapshot (~54%)**: Gated reflection metadata emission on `uses_ai` and omitted per-site liveness counter tables when liveness instrumentation is disabled (`--no-liveness`), shrinking `core/stage0/bitmunk_stage0.c` from ~7.55 MB to ~3.4 MB.
- **Bundled Package Bump**: Bumped `packages/bm_web_kit` to `0.4.1` (`X-Powered-By: Bitmunk/0.4.0`).

### Fixed
- **True Copy-on-Write Value Isolation (`List`, `Map`, `Set`)**: Added `ec_cow_retain` to emit `bm_list_retain` / `bm_map_retain` / `bm_set_retain` when aliasing existing collection bindings, fields, or elements across `let`, `var`, assignments, struct literals, and list literals, preventing in-place mutation of shared snapshots.
- **Value-Position `match` Arm Type Compatibility**: Enforced arm-to-arm compatibility across all value-position multi-arm and nested `match` expressions (statement-position `match ... { ... };` continues to allow heterogeneous arm types).
- **Generic Collection Wrapper Registration**: Registered `Map<K, V>` (including `Option<V>`), `Set<K>`, and `List<T>` (including `Option<T>`) during wrapper collection so `map.get(...)` works even without explicit `Option<V>` annotations.
- **Cycle-Safe Type Graph Traversal**: Replaced depth-bounded recursion in `typecheck_eq.bm` and `emit_c_eq.bm` with `Set<Str>`-backed iterative BFS to prevent exponential blowup on mutually recursive AST/domain types.

## [0.3.0] - 2026-12-26

### Added
- **The Bitmunk Manifesto (`MANIFESTO.md`)**: Codified Bitmunk's design philosophy, core principles, and decision compass for humans and AI agents (committed in `ca7c38c`).
- **Built-in Typed HTTP & JSON Primitives**:
  - Built-in `HttpRequest { method: Str, path: Str, headers: Map<Str, Untrusted<Str>>, body: Untrusted<Str> }` and `HttpResponse { status: Int, headers: Map<Str, Str>, body: Str }` structs injected into every compilation unit.
  - Built-in `JsonKind` enum (`.Null`, `.Bool`, `.Int`, `.Float`, `.Str`, `.Array`, `.Object`) returned by `Json.kind()`.
  - `Str.from_codepoint(cp: Int) -> Str` for exact Unicode scalar encoding.
- **Granular Pure-Capability Model**: Added `cache`, `clock`, and `rand` capabilities so `uses {}` denotes genuinely pure, deterministic, side-effect-free modules across the 12 canonical capabilities (`io`, `fs`, `env`, `net`, `crypto`, `proc`, `cache`, `clock`, `rand`, `ai.decide`, `ai.answer`, `secret.expose`).

### Changed
- **Explicit Generic Arguments & Strict Numeric Domains**:
  - Required explicit `<...>` type arguments on `List.new<T>()`, `Map.new<Str, V>()`, `Set.new<Str>()`, `Json.schema<T>()`, and `Json.decode_validated<T>(raw)`.
  - Enforced strictly disjoint numeric domains across `Int`/`Score`, `Float`, `Decimal`, `Duration`, and `Byte` (including `==`/`!=`).
- **Typed, Tainted HTTP Ingress & Egress**:
  - `http.serve(host, port, handler_fn)` now requires `fn(req: HttpRequest) -> HttpResponse` with untrusted headers/body at ingress and structured integer status codes on egress.
  - `http.get`, `http.post_json`, and `http.request` now return `Result<HttpResponse, Str>` (`http.request` takes `headers: Map<Str, Str>`).
- **Capability-Gated Core Operations**:
  - `cache.*` requires `uses { cache }`, `Instant.{now,unix_ms,unix_sec}` and `.elapsed_ms()` require `uses { clock }`, and `Uuid.v4()` requires `uses { rand }`.
  - Validated all `module ... uses { ... }` entries against the 12 canonical capabilities.
- **Contextual `limit:` Argument**: Removed `limit` from global reserved keywords; it is now parsed contextually as a named argument in `par_map(xs, limit: N, ...)`.
- **Single Canonical Lockfile Key**: Unified `acorn.lock.json` on `allow_uses` (matching `acorn.bm`).
- **Eliminated C-Style Error Sentinels**:
  - `Str.byte_at`, `Bytes.byte_at`, `Str.find_byte`, and `Bytes.find_byte` now return `Option<Int>` instead of `-1`.
  - `fs.mtime_ms` now returns `Result<Int, Str>` instead of `0`.
  - `Json.kind()` now returns `JsonKind` instead of raw integers `0..6`.
- **Bundled Packages & Examples**:
  - Bumped `packages/bm_web_kit` to `0.4.0` (`allow_uses: ["cache", "crypto", "fs", "secret.expose"]`, typed `HttpRequest`/`HttpResponse` helpers, `http_test_req`/`http_test_req_hdrs`).
  - Bumped `packages/bm_odm` to `0.2.0` (`allow_uses: ["cache", "clock", "crypto", "env", "fs", "net", "rand", "secret.expose"]`, `odm_rpc_err -> HttpResponse`).
  - Bumped `packages/{bm_json,bm_base64,bm_nb3}` to `0.1.1` and migrated `tools/bmdock`, `apps/{website,registry}`, and all `examples/*` (bumping `firestore_odm_service` and `vibe_*` to `0.2.0`).

### Removed
- Removed duplicate aliases with actionable replacement diagnostics: `io.println`/`io.eprintln`, `uses { http }`, `StrBuf.push_str` (keeping `ByteBuf.push_str`), `Untrusted.wrap`, lowercase `untrusted`/`secret`/`json` namespaces, instance `Secret.expose` and `Untrusted.validate`, `proc.run_checked`, `Interp.tag_name()`, instance `Bytes.gzip()`, static `Json.obj_keys(j)`, and `acorn.lock.json`'s `allowed_uses`.
- Removed ambient thread-local HTTP header globals: `http.req_header`, `http.req_headers`, `http.set_test_headers`, and `http.clear_test_headers`.

### Fixed
- **Full UTF-8 `\u{HEX}` Escape Decoding**: Replaced silent `"?"` corruption for codepoints `> 0x7e` with exact UTF-8 encoding via `Str.from_codepoint(cp)`.
- **List Aliasing OOM in `sema_flow.bm`**: Copied `all_mods` into a fresh list before appending synthetic built-in module declarations to prevent unbounded growth during contract checking.

## [0.2.1] - 2026-12-21

### Added
- **Stdlib & Toolchain Documentation Overhaul**:
  - New [`docs/stdlib-reference.md`](docs/stdlib-reference.md) covering all implemented global builtins, `io`, `env`, `fs`, `proc`, `http` (`http.serve`, `http.get`, `http.post_json`, `http.request`), `crypto`, `Json`, `Str`/`StrBuf`, `Bytes`/`ByteBuf`, `List`/`Map`/`Set`, `Decimal`, `Uuid`, `Duration`, `Instant`, `Option`/`Result`, `Untrusted`/`Secret`, `Interp`, and compile-time-rejected APIs.
  - Updated [`skill/SKILL.md`](skill/SKILL.md), [`README.md`](README.md), and `docs/*.md` with complete stdlib quick reference, `http.serve` contract, `\{`/`\}` escaping, reserved keyword list, AI profile precedence, QF-LIA `@verified` subset rules, and accurate JSON schemas/CLI flags.
- **Compiler & Runtime Additions**:
  - Exposed `io.println` / `io.eprintln`, `Instant.elapsed_ms()`, and safe `Interp` accessors (`.render()`, `.tag_name()`, `.parts()`, `.args()`, `.is_arg_tainted(i)`).
  - Added `--emit-cert <file>` to `bitmunk report` to persist `.bmcert` v1 bundles for standalone `bitmunk-core check`/`show`.
  - Added `bmdock --version` and ELF `PT_INTERP` static-linkage validation in `tools/bmdock/` to fail closed when non-static binaries are passed to `FROM scratch`.
  - Added `lib/musl/*.a` and `bin/bmdock` packaging for Linux targets in `.github/workflows/release.yml`, plus `aarch64-unknown-linux-musl` libunwind fallback in `driver_build.bm`.

### Changed
- `acorn.bm` `ai_profile` now compiles as a `"default:"` manifest fallback below `BITMUNK_AI_PROFILE` and `BITMUNK_AI_CONFIG` (explicit `--ai-profile` still takes highest precedence).
- `bitmunk map --json` now emits full parameter types in each symbol's `signature`.
- `bitmunk` CLI now rejects unknown flags and unknown bare subcommands with exit code `2` (`E_CLI_ERROR`).
- Improved `fix_hint` guidance for nonlinear `E_VERIFICATION_BUDGET` goals and new call-checking diagnostics.
- Fixed `README.md` pinned install example so `BITMUNK_VERSION`/`BITMUNK_INSTALL_DIR` are scoped to `sh` instead of `curl`, and unified `skill/SKILL.md` on `releases/latest/download/install.sh`.

### Fixed
- **Strict Call & Method Typechecking (`core/compiler/src/typecheck_calls.bm`)**: Rejected unknown functions (`print`), unknown namespaces (`bogus_ns.foo`, `pkg.mod.fn`), unknown methods (`fs.read_file`, `http.serve_once`, `Json.encode`), `Option`/`Result` `==`/`!=`, and mismatched `if`/`else` branches instead of silently emitting `= 0;`.
- **`Interp` HTML Auto-Escaping & Memory Safety**: `html"..."` now escapes `& < > " '` in interpolated arguments on `.render()` and `f"{html_interp}"`; heap-allocated `BmInterp` `args`/`arg_tainted` arrays prevent dangling stack pointers when returning `Interp` values.
- Forwarded the second message argument in `assert(cond, msg)` instead of ignoring it.
- Eagerly registered `BmOption_*` monomorphizations for `List<T>`, `Map<K, V>`, `Int`, `Float`, and `Bool`.
- Rejected `uses_ai` programs configured with `ai_profile: "none"` at compile time (`E_AI_PROFILE_CONFLICT`) while preserving offline mocked tests.
- Fixed `acorn new -t ai-agent` (`decide<Queue>(context, question)` argument order + `@desc` annotations) and `acorn new -t web` (real `http.serve` handler).
- Updated `packages/bm_web_kit/src/html.bm` and re-locked `examples/web_primitives_poc`, `apps/website`, and `apps/registry`.

## [0.2.0] - 2026-12-20

### Added
- **Pure-Bitmunk Formal Verification Layer & `bitmunk-core` Kernel**:
  - `@verified`, `@spec`, labeled `requires(...)` / `ensures(...)` contracts, contextual `while cond invariant <expr>` loop invariants, and `?`/`?name` holes + `{! expr !}` probes in `core/compiler/`.
  - Standalone, zero-dependency pure-Bitmunk proof certificate checker package `core/verifier/` (`bin/bitmunk-core`) using overflow-safe base-`10^9` signed `BigInt` arithmetic over canonical `.bmcert` v1 bundles (`ASSUME`, `TRIVIAL_TRUE`, `REFL`, `TAG_DISJOINT`, `FIELD_PROJ`, `FARKAS`, `CASE_SPLIT`, `CONG`, `SPEC_UNFOLD`), dual-built by both frozen `core/stage0/` and self-hosted `bin/bitmunk`.
  - Compact typed SSA/ANF MIR (`mir.bm`, `mir_lower.bm`) with deterministic `CheckId`s and explicit `MWorld` boundary isolation around `decide<T>`, `answer<T>`, `Json.decode_validated<T>`, and capability I/O.
  - Opacity-by-default VC extraction (`vc_gen_expr.bm`, `vc_gen.bm`) using body-independent interface SHA-256 hashes for non-`@spec` callees, `@spec` unfolding with declared body dependencies, and `INT64_MIN / -1` (`:ovf`) safety alongside division-by-zero (`:nz`).
  - Untrusted pure-Bitmunk proof-producing solver (`vc_cert.bm`, `vc_solve_lia.bm`, `vc_solve.bm`) combining 92-bit Fourier-Motzkin linear integer arithmetic, congruence closure, bounded case splitting, and concrete counterexample extraction with actionable `fix_hint`s.
  - Verified zero-cost C11 check erasure (`emit_c_contracts.bm`, `emit_program_c_full_proved`) erasing `bm_checked_*_i64`, contract asserts, and `__bm_body_<fn>` wrappers only when `bitmunk-core` certifies every sub-obligation.
  - Verifying-trace declaration cache (`.bitmunk/cache/<sha>.bmcache`, `vc_cache.bm`) stamped with `bitmunk-core`'s SHA-256 and atomic `mv -f` writes, enabling early cutoff on non-`@spec` body edits.
  - `bitmunk report <path> [--no-cache] [--json]`, `--only <prefix>`, `--allow-holes`, `--step-limit <N>`, and 4-way exit codes (`0` ok, `1` refused/error, `2` CLI error, `3` solver budget exceeded).
  - Living threat model [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) and verified example [`examples/verified_triage_core/`](examples/verified_triage_core/src/main.bm).
- **Standalone Toolchain (`acorn` & `bmdock`)**:
  - Standalone pure-Bitmunk `acorn` package manager (`core/acorn/`) with 7 quick-start templates, content-addressable store, and Merkle lockfile verification.
  - Daemonless `FROM scratch` static musl OCI/Docker container compiler `bmdock` (`tools/bmdock/`) with Artifact Registry OCI push support (`Content-Length: 0` on blob upload POST).
  - Concurrent `http.serve`, `Str.from_decimal`, and `Str.from_uuid` in the runtime and self-hosted compiler.
- **Native Websites & Package Registry**:
  - Native Bitmunk website [`apps/website/`](apps/website/) (`bitmunk.ai`) with 3-layer **Zero-Review Shipping** trust section, live gate/AI/proof demos, Acorn catalog explorer, and skill-driven Getting Started.
  - Native Acorn package registry [`apps/registry/`](apps/registry/) (`acorns.bitmunk.ai`) backed by Firestore and Firebase Hosting CDN.
  - Verified pure business-logic cores (`@verified` / `@spec`) added to `examples/ai_triage_engine/`, `examples/web_primitives_poc/`, `apps/website/`, and `apps/registry/`.

### Changed
- **4-Layer Monorepo & Modular Runtime**:
  - Reorganized repository into `core/` (`compiler`, `acorn`, `verifier`, `stage0`, `runtime`, `include`), `packages/`, `tools/`, `apps/`, and `examples/`.
  - Split runtime archives into slim `libbitmunk_core.a` (zero `net`/`tokio`/AI), `libbitmunk_rt.a`, and optional `libbitmunk_ai.a`.
- **Canonical Syntax & Anti-Pitfall Enforcement**:
  - Removed ambiguous Rustisms; added explicit `yield` for multi-statement value blocks, `.Ok()` for `Unit` results, PascalCase enum variants, and `.Variant` inference.
  - Implemented `E_IMPURE_WHERE`, `E_IMPURE_CONTRACT`, `E_UNSUPPORTED_CONTRACT_EXPR`, `E_CYCLIC_SPEC`, `E_UNSOLVED_HOLE`, `E_UNUSED_MUST_USE`, `E_NON_EXHAUSTIVE_MATCH`, `E_VERIFICATION_FAILED`, `E_VERIFICATION_BUDGET`, `E_CERT_INVALID`, and `E_VERIFIER_MISSING`.
  - Replaced `O(F^2 * AST)` call-graph re-scanning with a single-pass `CallGraph` in `sema_arch.bm`, cutting `core/compiler` check time from `> 60s` to `~4.3s`.
- **Agent-First Onboarding (`skill/SKILL.md`)**:
  - Added `## 0. Installing Bitmunk (Agent Self-Setup)` and the verified-coding inner loop to `skill/SKILL.md` so AI agents handle installation and language rules automatically.
- **Release Pipeline**:
  - Added `bin/bitmunk-core` (and `CHANGELOG.md`) to release tarballs, installer summaries, CI verification, and `make selfhost`.

### Fixed
- Removed silent `"true"` fallbacks in `where` validation (`emit_c_json_val.bm`) and enforced field-level `Score`/alias/`where` validation on struct literals, bindings, and field mutations.
- Fixed `BmList*` shallow-copy aliasing bugs in `vc_gen_expr.bm`, `vc_gen.bm`, and `vc_solve.bm:cong_try_pair`, plus callee `ensures`-before-`requires` ordering.
- Fixed `@spec` reachability so private `@spec` helpers called from contracts/`where` are not falsely flagged as dead or untested.
- Fixed `\uXXXX` Unicode escape decoding in the registry JSON string reader.
- Fixed missing `return 0;` in `.github/workflows/release.yml` release-bundle smoke test (`self_smoke.bm`).

## [0.1.0] - 2026-12-18

### Added
- Initial self-hosted Bitmunk compiler (`Stage 0 -> 1 -> 2 == 3` byte-identical fixed-point bootstrap) with frozen minimal Rust Stage-0 seed.
- 7-pillar type system, `where` refinements, capability declarations (`uses { ... }`), taint/secret wrappers (`Untrusted<T>`, `Secret<T>`), mandatory inline TDD with `with mock { ... }`, and `--json` diagnostics.
- First-party AI operators (`decide<T>`, `answer<T>`) and colorless M:N structured concurrency (`par`, `par_map`, `race`).
- Acorn package manifests (`acorn.bm`), SHA-256 Merkle lockfiles (`acorn.lock.json`), and multi-platform GitHub Releases CI (`install.sh`, `SHA256SUMS.txt`).
