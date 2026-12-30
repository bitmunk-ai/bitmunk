# Acorn Package Manager (`acorn`)

**Acorn** is Bitmunk's package manager (analogous to Rust's `cargo`), engineered to eliminate two major LLM supply-chain hazards:
1. **Slopsquatting & silent tampering** — Every dependency's entire `.bm` source tree is hashed into a deterministic SHA-256 Merkle digest pinned in `acorn.lock.json`.
2. **Unbounded dependency privileges** — Every dependency declares an explicit `allow_uses: [...]` capability ceiling enforced statically by Bitmunk's semantic checker (`E_DEP_CAPABILITY_VIOLATION`).

---

## 1. Native Manifest (`acorn.bm`)

Acorn uses a **canonical Bitmunk struct literal** (`acorn.bm`) rather than indentation-sensitive YAML or section-bleed-prone TOML. Both the self-hosted Bitmunk compiler and the Stage-0 bootstrap compiler parse `acorn.bm` with Bitmunk's own parser.

```bm
Package {
    name: "web_primitives_poc",
    version: "0.1.0",
    ai_profile: "none",
    arch: Arch {
        max_file_lines: 500,
        max_file_ast_nodes: 3500,
        max_fn_lines: 100,
        max_clone_stmts: 8,
    },
    deps: [
        Dep {
            name: "bm_web_kit",
            path: "../bm_web_kit",
            allow_uses: ["crypto", "fs", "secret.expose"],
        },
    ],
}
```

### Manifest Fields
- `name` — Package identifier.
- `version` — Semantic version string.
- `ai_profile` — Default compile-time AI driver profile (`"none"`, `"local"`, `"cloud"`, `"cascade"`, `"laya"`, `"gemini-decision-2"`, `"qwen"`, `"gemini"`).
- `arch` — Project architectural limits enforced by Bitmunk's semantic checker:
  - `max_file_lines` (default `500`)
  - `max_file_ast_nodes` (default `3500`)
  - `max_fn_lines` (default `100`)
  - `max_clone_stmts` (default `8`)
- `deps` — List of `Dep { name, path, allow_uses }`. Any capability used inside a dependency's `uses { ... }` header that is missing from `allow_uses` fails compilation and `acorn verify`.

---

## 2. Deterministic Merkle Lockfile & Content-Addressable Store

Running `acorn lock` computes a sorted SHA-256 Merkle hash over every file in each dependency and writes canonical JSON:

```json
{
  "bm_web_kit": {
    "version": "0.6.0",
    "path": "https://codeload.github.com/bitmunk-ai/acorns/tar.gz/refs/tags/bm_web_kit-v0.6.0#subdir=packages/bm_web_kit",
    "sha256_merkle": "<sha256_merkle>",
    "allow_uses": [
      "cache",
      "crypto",
      "fs",
      "secret.expose"
    ]
  }
}
```

Both `acorn.bm` manifests and generated `acorn.lock.json` lockfiles use the single canonical field name **`allow_uses: [...]`**.

When you add a dependency with `acorn add <name> --path <dir> --store`, Acorn imports the package tree into the `pnpm`-style content-addressable store at `~/.acorn/store/v1/<sha256_merkle>/` (override with `ACORN_STORE_DIR`) and records `"path": "store:<sha256_merkle>"` in `acorn.lock.json`.

### Remote Registry, Git/Tarball Resolution & Built-In Catalog

When `--path` is omitted, `acorn add <pkg>[@<version>]` first checks `ACORN_PACKAGES_DIR` (and `$BITMUNK_HOME/packages/<name>` if present), then queries the Acorn registry (`ACORN_REGISTRY_URL`, default `https://acorns.bitmunk.ai`) at `/v1/packages/<name>`, verifies the fetched archive's SHA-256 Merkle digest against the registry/lockfile (`E_LOCKFILE_MISMATCH`), imports it into `~/.acorn/store/v1/<sha256_merkle>`, recursively hydrates transitive sub-dependencies, and auto-merges required `Grant { via: [...], allow_uses: [...] }` entries into `acorn.bm` and `acorn.lock.json`. Passing `--git <url> [--tag <ref>] [--subdir <rel>]` resolves GitHub repos via `codeload.github.com` tarballs (with `#subdir=` fragment support and path-traversal rejection) or falls back to `git clone --depth 1` for other Git hosts. Set `ACORN_OFFLINE=1` to disable all remote calls.

Built-in catalog entries (`acorn search`):

| Package | Version | Category | Capabilities (`allow_uses`) | Status | Summary |
|---|---|---|---|---|---|
| `bm_json` | `0.1.1` | `data` | `[]` | `bundled` | Pure Bitmunk JSON encoding, escaping, and decoding helpers. |
| `bm_web_kit` | `0.6.0` | `web` | `["cache", "crypto", "fs", "secret.expose"]` | `bundled` | Typed RPC (`rpc`), `Secret<Str>` auth (`auth`), durable WAL storage (`store`), UI components (`components`), SQL/HTML escaping, and crypto helpers. |
| `bm_web_game` | `0.1.0` | `game` | `["cache", "crypto", "fs", "secret.expose"]` | `bundled` | Arcade game kit built on `bm_web_kit`: deterministic PRNG, `@verified` grid/anti-cheat math, signed run tickets, ranked leaderboards, and Canvas HUD/D-pad UI. |
| `bmdock` | `0.6.7` | `container` | `["io", "fs", "env", "proc", "crypto", "net", "secret.expose"]` | `bundled` | Scratch OCI/Docker image compiler and registry pusher written in Bitmunk. |
| `bm_odm` | `0.3.0` | `database` | `["cache", "clock", "crypto", "env", "fs", "net", "rand", "secret.expose"]` | `bundled` | Typed document ODM with GCP Firestore REST v1, named DBs, Metadata ADC, exact `Decimal` sort keys, `defer` transactions, offline Memory TDD engine, and multi-DB-ready core. |
| `macos_ui` | `0.1.0` | `macos` | `["io"]` | `planned-binding` | Native macOS AppKit/SwiftUI bindings. |
| `android_sdk` | `0.1.0` | `android` | `["io", "fs", "net"]` | `planned-binding` | Android NDK/Jetpack activity, intent, and UI bindings. |
| `metal_gpu` | `0.1.0` | `gpu` | `["io"]` | `planned-binding` | Apple Metal compute and render pipeline bindings. |
| `sqlite_kit` | `0.1.0` | `database` | `["fs"]` | `planned-binding` | Embedded SQLite driver with `sql"..."` bindings. |

Both `bin/acorn` and the offline compiler `bin/bitmunk` resolve `path:` and `store:` dependencies automatically and enforce lockfile Merkle hashes + `allow_uses` capability ceilings before `check`, `test`, `build`, and `run` (pass `--unlocked` to `bitmunk` only if you explicitly want to bypass verification).

---

## 3. Quick-Start & Platform Binding Templates (11 Built-In)

Run `acorn templates` to list built-in starters, and `acorn new <dir> --template <id>` to scaffold one. The 4 **vibe-coding quick-start** templates (`tracker`, `crm`, `saas`, `game`) automatically import `bm_web_kit` (`["cache", "crypto", "fs", "secret.expose"]`) and `bm_json` (`[]`) from `ACORN_PACKAGES_DIR` or the Acorn registry into the local store with real SHA-256 Merkle lockfiles, wire Bitmunk Typed RPC (`Json.schema<T>()` + `/rpc/schema.json` + `/rpc/client.js`), support `BM_DRY_RUN=1`, and ship with non-tautological inline tests.

| Template | Platform | AI Profile | Notes |
|---|---|---|---|
| `cli` | cross-platform | `none` | Default binary starter (`uses { io }`) with inline tests. |
| `lib` | cross-platform | `none` | Pure library package (`--lib`, zero capabilities). |
| `web` | server | `none` | HTTP server starter calling `http.serve("0.0.0.0", 8080, handle_request)` with typed `HttpRequest -> HttpResponse`. |
| `ai-agent` | ai | `cascade` | Typed `decide<Queue>(context, question)` triage agent with deterministic `with mock` tests. |
| `macos-ui` | macOS | `none` | Declarative AppKit/SwiftUI window & action reducer ready for the `macos_ui` binding package. |
| `android-app` | Android | `none` | Activity lifecycle, deep-link intent router & state starter ready for the `android_sdk` binding package. |
| `ffi-binding` | native | `none` | C / Objective-C / JNI platform binding library contract starter (`include/binding.h` + `src/lib.bm`). |
| **`tracker`** | web-app | `none` | **Vibe quick-start:** Habit & focus tracker with Typed RPC, WAL store, and `@verified` streak math (`bm_web_kit`, `bm_json`). |
| **`crm`** | web-app | `cascade` | **Vibe quick-start:** Kanban deal CRM with `Decimal` ARR, `Secret<Str>` sessions, Typed RPC, and AI triage (`bm_web_kit`, `bm_json`). |
| **`saas`** | web-app | `cascade` | **Vibe quick-start:** Dual-mode micro-SaaS MVP with `Email` waitlist, `Secret<Str>` API keys, and Typed RPC (`bm_web_kit`, `bm_json`). |
| **`game`** | game | `none` | **Vibe quick-start:** HTML5 Canvas arcade game with daily seed, `@verified` anti-cheat, and Typed RPC (`bm_web_kit`, `bm_json`). |

---

## 4. CLI Reference

`acorn` is compiled as a standalone Bitmunk package (`core/acorn/` -> `bin/acorn`) separate from the offline `bin/bitmunk` compiler (`core/compiler/src/`). Compiler subcommands delegate directly to `bin/bitmunk`, remote fetches run through `curl`/`tar`/`git` (zero `net` symbols in `bin/acorn`), and external tools dispatch via `acorn-<cmd>`.

| Command | Description |
|---|---|
| `acorn templates [--json]` | List all 11 quick-start, vibe web-app, and platform binding templates. |
| `acorn new <dir> [-t/--template <id>] [--lib] [--json]` | Scaffold a new Bitmunk application, library, vibe app, or platform binding package. |
| `acorn init [dir] [-t/--template <id>] [--lib] [--json]` | Initialize an Acorn package in an existing directory without clobbering files. |
| `acorn add <name>[@<ver>] [--path <dir>] [--git <url>] [--tag <ref>] [--subdir <rel>] [--store] [--version <v>] [--allow-uses <cap>...] [--project <dir>] [--json]` | Add or update a dependency in `acorn.bm` from a local path, Git/tarball URL, or Acorn registry (`ACORN_REGISTRY_URL`). Auto-populates `allow_uses` from registry metadata when omitted. `--allow-uses` accepts repeatable flags or comma-separated values. |
| `acorn install [path] [--json]` | Verify local store entries and automatically hydrate missing remote/registry/git dependencies into `~/.acorn/store/v1/` with Merkle verification. |
| `acorn publish [dir] [--repo <url>] [--tag <ref>] [--subdir <rel>] [--summary <s>] [--category <c>] [--dry-run] [--json]` | Compute Merkle digest and capability/line/fn/test metadata and POST to `<ACORN_REGISTRY_URL>/v1/packages` using `ACORN_PUBLISH_TOKEN` (via an unlinked temp file). |
| `acorn lock [path] [--json]` | Recompute and write deterministic `acorn.lock.json`. |
| `acorn verify [path] [--json]` | Verify all dependency Merkle hashes (`E_LOCKFILE_MISMATCH`) and capability ceilings (`E_DEP_CAPABILITY_VIOLATION`). `--json` returns an object on success and a diagnostics array on error. |
| `acorn tree [path] [--json]` | Display the package dependency graph with Merkle digests and `allow_uses` permissions. |
| `acorn search [query] [--json]` | Search the Acorn registry (unless `ACORN_OFFLINE=1`), local store packages, and built-in ecosystem catalog entries. |
| `acorn store [status\|path] [--json]` | Inspect the local content-addressable store location and Merkle integrity. |
| `acorn check [path] [--json] [--allow-untested] [--only <prefix>] [--allow-holes] [--no-cache] [--step-limit <N>] [--unlocked]` | Delegate to `bitmunk check` (verifies dependencies and runs all static compiler gates). |
| `acorn test [path] [--live-ai] [--json] [--allow-untested] [--unlocked]` | Delegate to `bitmunk test` (verifies dependencies and executes inline TDD tests). |
| `acorn build [path] [-o <out>] [--release] [--static] [--docker] [-t/--tag <ref>] [--oci-layout <dir>] [--load] [--push] [--insecure] [--port <p/tcp>] [--user <uid:gid>] [--allow-proc] [--ai-profile <p>] [--no-liveness] [--skip-tests] [--allow-untested] [--only <prefix>] [--allow-holes] [--no-cache] [--step-limit <N>] [--unlocked] [--emit-c/--emit-llvm/--emit-asm <file>] [--json]` | Delegate to `bitmunk build`. |
| `acorn run [path] [--release] [--ai-profile <p>] [--unlocked] [-- <args>...]` | Delegate to `bitmunk run`. |
| `acorn deadcode [path] [--json] [--reset]` | Delegate to `bitmunk deadcode`. |
| `acorn map [path] [--json]` | Delegate to `bitmunk map`. |
| `acorn upgrade [--check] [--version <tag>] [--dir <path>] [--repo <owner/repo>] [--force] [--auto] [--quiet] [--json]` | Check or atomically self-update the installed prebuilt Bitmunk toolchain (`bitmunk`, `acorn`, `bitmunk-core`, `bmdock`, libs, headers) to `releases/latest` (alias: `self-update`). Installed prebuilt binaries also auto-check every 15 minutes (`BITMUNK_UPDATE_CHECK_TTL_SEC=900`, opt out with `BITMUNK_NO_AUTO_UPDATE=1` or `ACORN_OFFLINE=1`; guarded against overwriting local monorepo checkouts). |

---

## 5. Typed Document ODM (`bm_odm` v0.3.0 in `bitmunk-ai/acorns`)

Add `bm_odm` (default persistence layer for multi-user / Cloud Run Bitmunk web apps) with:

```sh
acorn add github.com/bitmunk-ai/acorns/packages/bm_odm@0.3.0
```

Key capabilities and ergonomic primitives (see `bitmunk-ai/acorns/examples/firestore_odm_service/`):
- **Zero-`proc` `FROM scratch` Cloud Run safety**: Uses pooled HTTP/2 (`h2` + `rustls` + `webpki-roots`) and native SWAR streaming Firestore JSON transcoding (`Json.fs_*`) with singleflight GCE/Cloud Run Metadata Server OAuth2 token caching — never invokes `gcloud` subprocesses.
- **Zero-network offline TDD (`bm_odm.memory`) & zero-code GCP promotion (`bm_odm.from_env`)**: Run mandatory inline `test` blocks against `bm_odm.memory("my-db", "test_ns")` (`BM_ODM_BACKEND=memory`) in `<5ms`, promote to `FIRESTORE_EMULATOR_HOST` in CI, and run against named GCP Firestore Enterprise/Starter-Tier databases (`FIRESTORE_DATABASE_ID` / `firebase-applet-config.json`) in production.
- **Concise 2-segment package-root facade (`bm_odm.*`)**: `bm_odm.col<T>`, `bm_odm.col_indexed<T>`, `bm_odm.Db`, `bm_odm.OdmCol<T>`, `bm_odm.OdmDoc<T>`, `bm_odm.OdmPage<T>`, `bm_odm.get<T>`, `bm_odm.put<T>`, `bm_odm.patch<T>`, `bm_odm.query<T>`, `bm_odm.query_where`, `bm_odm.write_put<T>`, `bm_odm.commit_writes`, and `defer { bm_odm.tx_cleanup(tx); }` serializable transactions (full `odm_*` 3-segment API remains supported).
- **4 Multi-DB Portability Seams**: `OdmBackend` (`Memory` / `Emulator` / `GcpRest`), `OdmDialect` (`FirestoreStrict` / `MongoFlexible`), `"v1:..."` engine-neutral cursors, and `odm_portable_flat_collection_name`.
