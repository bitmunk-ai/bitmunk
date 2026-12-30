---
name: bitmunk-lang
description: Write, check, build, package, deploy, and maintain Bitmunk (.bm) programs with its LL(1) grammar, 10 anti-pitfall compiler rules, 7-pillar data types and where refinements, stdlib and typed http.serve (HttpRequest/HttpResponse, named fn or read-only let-captured closure) quick reference, structural equality, generic Map<K, V>/Set<K>, Json.schema<T>() and Bitmunk Typed RPC (bm_web_kit v0.6.0), Secret<T> credential hygiene, first-party AI primitives (decide<T>, answer<T>), colorless M:N structured concurrency (par, par_map, race), native setjmp Tape property testing, mutation testing (bitmunk mutate), Acorn package manager, bmdock FROM scratch OCI container packaging, @verified proofs, and LLM JSON maintenance commands.
---

# Bitmunk (`.bm`) Language & Tooling

Bitmunk is a statically typed, compiled, native-ELF language designed to be written and maintained safely by both humans and LLMs. It compiles `.bm` source to strict C11 (linked via `clang` against slim `libbitmunk_core.a` by default — containing `bm-core`, `bm-os`, and `bm-crypto` — `libbitmunk_rt.a` when `net`/concurrency/AI are used, and `libbitmunk_ai.a` only when `uses_ai == true`).

## 0. Installing Bitmunk (Agent Self-Setup)

Install or update Bitmunk yourself — do **not** ask the user to run installation commands (requires **`clang`** on `PATH` to link compiled binaries):

1. Install or update the prebuilt **`bitmunk`**, **`acorn`**, **`bitmunk-core`**, and **`bmdock`** binaries (plus `lib/musl/*.a` on Linux):
   ```sh
   export PATH="$HOME/.bitmunk/bin:$PATH"
   curl -fsSL https://github.com/bitmunk-ai/bitmunk/releases/latest/download/install.sh | sh
   ```
   `install.sh` installs when missing, atomically updates when older, and skips in ~0.2s if already on the latest release (resolves `latest` via `releases/latest/download/VERSION` and `SHA256SUMS.txt` before falling back to HTML redirects, so restricted proxies that block `/releases/latest` still work; flags: `--check`, `--force`, `--quiet`; pin version or directory via `BITMUNK_VERSION=v0.6.7 BITMUNK_INSTALL_DIR="$HOME/.local/bitmunk" sh`). Installed `acorn` and `bitmunk` binaries also auto-update to `releases/latest` every 15 minutes (`BITMUNK_UPDATE_CHECK_TTL_SEC`, default `900`), guarded against overwriting local monorepo checkouts (`BITMUNK_NO_AUTO_UPDATE=1` or `ACORN_OFFLINE=1` to opt out). Manual update: `acorn upgrade` or `bitmunk upgrade` (alias: `self-update`).
2. **NEVER** run `make bootstrap` or build `bitmunk-ai/bitmunk` from source when working on websites, apps, packages, or scripts — even if `bitmunk-ai/bitmunk` is mounted in the workspace! Always use the prebuilt toolchain in `$HOME/.bitmunk/bin`.
3. **Contributors actively editing `bitmunk-ai/bitmunk` only**: respect the N-1 bootstrap contract in `COMPATIBILITY` (`MIN_BOOTSTRAP_VERSION`, `MIN_RUNTIME_ABI_VERSION`). Run `make bootstrap-fast` (prebuilt runtime, zero Cargo) or `make verify-compat` (proves `v${MIN_BOOTSTRAP_VERSION}` compiles `HEAD`). For new-architecture or air-gapped ports, use `./scripts/bootstrap.sh --from-c bitmunk-<tag>-bootstrap.c` from GitHub Releases.

## 1. Canonical LL(1) Syntax & 10 Anti-Pitfall Compiler Rules

1. **Zero prose comments (`E_PROSE_COMMENT_BANNED`)**: `//` and `/* ... */` are lex errors in `.bm` and `acorn.bm`. Document intent, rationale, and AI semantics with structured attributes instead:
   - `@intent("short summary")` on functions, structs, enums (captured in AST and `bitmunk show` / `bitmunk map --json`)
   - `@desc("semantic description")` on enum variants, struct fields, types
   - `@note("why")` prefix attribute on statements inside `{ ... }` blocks for non-obvious inline rationale (e.g., `@note("Serialize RMW under transaction snapshot") let tx = bm_odm.tx_begin(db)?;`; rejects empty strings, non-strings, item attributes inside blocks, or dangling `@note` before `}` with `E_INVALID_NOTE_ATTR`)
   - `@verified` / `@spec` on formally verified functions and pure spec helpers
   - `@budget(max_steps: N, max_heap_allocs: N, max_buffer_copies: N)` on `fn` and `test` items (`E_INVALID_BUDGET_ATTR`)
   - `@live_ai` on tests that call live AI endpoints
   - `@allow_untested` on rare functions exempt from `E_UNTESTED_FUNCTION`
2. **Hard size budgets (`E_BUDGET_EXCEEDED`)**: Default limits (overridable in `acorn.bm` `arch`): 500 lines/file, 3500 AST nodes/file, 100 lines/function, 8 clone statements.
3. **Importless canonical rooted paths, flat `src/<mod>.bm`, strict `pub`, & zero orphans (`E_IMPORT_BANNED`, `E_NESTED_MODULE_DIR`, `E_PRIVATE_SYMBOL`, `E_AMBIGUOUS_SYMBOL`, `E_MODULE_CYCLE`, `E_ORPHAN_MODULE`)**: Bitmunk has **no `import` statements** — migrate legacy files with `bitmunk rewrite <path>`. Place modules directly under `src/<mod>.bm` (1-level flat layout). Use concise **2-segment `<dep>.<sym>`** as the default for declared dependencies (e.g., `bm_odm.from_env`, `bm_odm.write_put`, `bm_odm.Db`, `bm_web_kit.serve_rpc`; prefers `<dep>/src/lib.bm`, else a unique `pub` export across `<dep>/src/*.bm`), **3-segment `<dep>.<mod>.<sym>`** (or `<alias>.<mod>.<sym>`) for explicit disambiguation, and **`self.<mod>.<sym>`** for sibling modules in the same package (kept 3-segment so `self.<field>` inside `where` is never shadowed). Cross-module access requires `pub` on items and struct fields. Every `.bm` file in `src/` must be reachable from `src/main.bm` (or `src/lib.bm`) with zero cycles.
4. **AST clone rejection (`E_DUPLICATE_AST_CLONE`)**: Functions are hashed with alpha-renamed local identifiers; near-duplicate copy-paste blocks (>= `max_clone_stmts` statements) fail compilation.
5. **Zero stubs (`E_STUB_FORBIDDEN`)**: Empty bodies (`{}`), `todo(...)`, and `unimplemented(...)` are rejected.
6. **Taint & secret tracking (`E_TAINT_VIOLATION`, `E_SECRET_LEAK`)**:
   - `Untrusted<T>` (including HTTP ingress `req.headers` and `req.body`) cannot enter SQL/shell string concat, `f"..."`, `fs.*`, `proc.*`, or the question/prompt slot of `decide<T>`/`answer<T>`. Sanitize with `Untrusted.validate(x)?` or `Json.decode_validated<T>(raw)?`.
   - `Secret<T>` cannot be printed, stringified, concatenated, JSON-encoded, stored in `cache.*`, written via `fs.{write_str,append_str}`, or interpolated into `f"..."` or tagged strings. Unwrap only with `Secret.expose(tok, fn(raw: Str) -> R { ... })` under `uses { secret.expose }`.
7. **`must_use`, explicit `return`/`yield`, & no silent error swallows (`E_UNUSED_MUST_USE`, `E_MISSING_RETURN`, `E_MISSING_YIELD`, `E_YIELD_OUTSIDE_BLOCK`, `E_UNREACHABLE_CODE`, `E_SILENT_ERROR_SWALLOW`)**: Non-`Unit` return values must be bound or used. Non-`Unit` functions and `-> R` typed closures require explicit `return <expr>;` on all paths. Single-expression `match` arms and `{ expr }` branches omit `yield`, while multi-statement (`>= 2` stmts) value blocks require explicit `yield <expr>;` (`return` exits the enclosing `fn`). Unreachable statements or `let`/`var`/assign RHS expressions that `return` on all branches fail with `E_UNREACHABLE_CODE`. `.Err(_) => {}` arms are rejected.
8. **Capability declarations & transitive supply-chain ceilings (`E_MISSING_CAPABILITY`, `E_DEP_CAPABILITY_VIOLATION`, `E_FFI_FORBIDDEN_IN_DEP`)**: Modules declare side effects in their header using the **12 canonical capabilities** (`uses {}` is strictly pure; `uses { http }` was removed; `ffi` is reserved and blocked in deps unless explicitly enabled):
   `module app.triage uses { io, fs, env, net, crypto, proc, cache, clock, rand, ai.decide, ai.answer, secret.expose }`
   - `cache.*` requires `cache`; `Instant.{now,unix_ms,unix_sec}` and `.elapsed_ms()` require `clock`; `Uuid.v4()` requires `rand`.
   - Direct deps cannot exceed `Dep { allow_uses: [...] }` (and optional `as: "<alias>"`, `allow_ffi: true` on local path deps). Transitive deps cannot exceed `Grant { via: ["mid", "leaf"], allow_uses: [...], allow_ffi: false }`.
9. **Mandatory TDD (`E_UNTESTED_FUNCTION`, `E_TAUTOLOGICAL_TEST`, `E_STATIC_DEAD_CODE`)**: Every non-`main` function must be called by at least one non-tautological `test "..." { ... }` block (empty tests, `assert(true)`, and `assert_eq(x, x)` are rejected). Pure `where` clauses cannot call I/O or AI (`E_IMPURE_WHERE`).
10. **Strict types, explicit generics, & zero Rustisms (`E_TYPE_MISMATCH`, `E_RUST_SYNTAX`, `E_NONCANONICAL_TYPE`, `E_IMMUTABLE_BINDING`, `E_UNKNOWN_FUNCTION`, `E_UNKNOWN_NAMESPACE`, `E_UNKNOWN_METHOD`)**: Numeric domains (`Int`/`Score`, `Float`, `Decimal`, `Duration`, `Byte`) never mix implicitly (including `==`/`!=`). Explicit `<...>` type arguments are required on `List.new<T>()`, `Map.new<Str, V>()`, `Set.new<Str>()`, `Json.schema<T>()`, and `Json.decode_validated<T>(raw)`. Use strictly read-only `let` vs mutable `var` (never `let mut`). Use `PascalCase` `.Variant`/`Enum.Variant` (`E_INVALID_VARIANT_NAME`) and `.` module paths (never `::`). Unparenthesized `if c { a } else { b }.method()` and `match x { ... }.method()` work for lowercase fields/methods. Avoid Rust macros (`println!`, `vec!`), `&`, `'a`, `|x|`, `.unwrap()`/`.expect()`, positional tuples `()`/`(A, B)`, unimplemented `trait`/`impl`/`extern`/`use`/`mod`/`const`, and Rust type aliases (`i64`, `f64`, `u8`, `String`, `Vec`, `HashMap`, etc.).

### Reserved Keywords & String Escapes

- **Reserved keywords** (`limit` is **contextual** in `par_map(xs, limit: N, ...)`, NOT reserved):
  `module`, `uses`, `pub`, `type`, `where`, `struct`, `enum`, `fn`, `requires`, `ensures`, `let`, `var`, `mut`, `return`, `yield`, `if`, `else`, `match`, `while`, `for`, `in`, `break`, `continue`, `defer`, `errdefer`, `par`, `par_map`, `race`, `timeout`, `decide`, `answer`, `test`, `with`, `mock`, `true`, `false`, `self` (`import` is rejected with `E_IMPORT_BANNED`).
- **Tagged & `f"..."` string escapes**: Use **`\{` and `\}`** for literal braces (NOT `{{`/`}}`). Standard escapes: `\n`, `\r`, `\t`, `\0`, `\\`, `\"`, `\'`. `\u{HEX}` encodes full UTF-8 Unicode scalar values (`0x00..=0x10FFFF`, excluding surrogates) via `Str.from_codepoint(cp)`.

### Minimal Valid Module Skeleton

```bm
module main uses { io }

@intent("Double an integer value")
fn double_val(x: Int) -> Int {
    return x * 2;
}

@intent("Run demo")
pub fn main() -> Int {
    let out = double_val(21);
    println(f"result={out}");
    return 0;
}

test "double_val computes twice input" {
    assert_eq(double_val(21), 42);
}
```

## 2. 7-Pillar Data Types & Executable `where` Refinements

- **Primitives**: `Int` (checked 64-bit signed), `Float`, `Bool`, `Str`, `Bytes`, `Char`, `Byte`, `Unit`, `Decimal` (exact 128-bit, literal `19.99d`), `Uuid` (`Uuid.v4()` requires `rand`), `Duration` (`10ns`, `50us`, `100ms`, `5s`, `2m`, `1h`), `Instant` (`Instant.now().elapsed_ms()`, `Instant.unix_ms()`, `Instant.unix_sec()` — require `clock`).
- **Bindings**: `let` is strictly read-only (`E_IMMUTABLE_BINDING`); declare mutable bindings with `var`. Function/closure params, `for` vars, and `match` bindings are always read-only. Builder handles (`StrBuf`, `ByteBuf`) remain appendable via `let`.
- **Refinement aliases**: `pub type Email = Str where self.contains("@")`
- **Structs with invariants**:
  ```bm
  pub struct Ticket {
      @desc("Unique ticket identifier")
      pub id: Uuid,
      pub amount: Decimal,
      pub subject: Str,
  } where self.amount >= 0.00d && self.subject != ""
  ```
- **`@spec` helpers for multi-step `where` validation**:
  ```bm
  @intent("Validate YYYY-MM-DD calendar date format")
  @spec
  pub fn is_iso_day(s: Str) -> Bool {
      let parts = s.split("-");
      return if parts.len() != 3 {
          false
      } else {
          let m = parts[1].parse_int().unwrap_or(0);
          let d = parts[2].parse_int().unwrap_or(0);
          yield parts[0].len() == 4 && m >= 1 && m <= 12 && d >= 1 && d <= 31;
      };
  }
  pub type IsoDay = Str where is_iso_day(self);
  ```
  Pure helpers called from `where`/`requires`/`ensures` must be marked `@spec` (note: `if` inside `@spec` functions requires an `else` branch — use `if ... { ... } else { ... }`, not early-return `if` without `else`) and may use all pure read-only stdlib methods (`.parse_int`, `.parse_float`, `.unwrap_or`, `.split`, `.find`, `.to_lower`, `.to_upper`, `.replace`, `Json.parse`, `Decimal.parse`, `Uuid.parse`, `List.get`, `Map.get`, `Set.contains`, etc.). Put multi-step pure methods inside a `@spec fn` helper rather than inline in `where`.
- **Enums & recursive ADTs** (automatically ARC-boxed when recursive; variants must be `PascalCase` [`E_INVALID_VARIANT_NAME`]; use `.Variant` / `.Variant(args)` or `Enum.Variant` / `Enum.Variant(args)` — `E_BARE_VARIANT_PATTERN`/`E_UNKNOWN_VARIANT`/`E_AMBIGUOUS_VARIANT` enforce clarity):
  ```bm
  pub enum Queue {
      @desc("Billing, invoices, and refunds")
      Billing,
      @desc("Technical troubleshooting")
      Technical,
      @desc("General inquiries")
      Other,
  }
  ```
- **Strings & interpolation**: `f"hello {x}"` returns `Str` (auto-formatting scalars and JSON-serializing `struct`/`enum`). `sql"..."` and `html"..."` return `Interp` (`.render()`, `.tag`, `.parts()`, `.args()`, `.is_arg_tainted(i)`). `html"..."` auto-escapes HTML entities on `.render()` and `f"{html_interp}"`.
- **Collections & wrappers**: `List<T>` (0-indexed), `Map<K, V>` (explicit `Map.new<K, V>()` required; `Str`, `Bytes`, `Int`, `Score<MIN, MAX>`, `Decimal`, `Uuid`, `Bool`, `Byte`, `Char`, `Duration`, `Instant`, `Unit`, and equatable `struct`/`enum`/`Option`/`Result`/`Untrusted` keys; rejects `Float`/`Secret<T>`), `Set<K>` (explicit `Set.new<K>()` required), `StrBuf`, `ByteBuf`, `Option<T>`, `Result<T, E>` (bare or `.Ok`/`.Err`/`.Some`/`.None`; use `.Ok()` / `Ok()` / `.Ok` for `Result<Unit, E>`; structural `==`/`!=`/`assert_eq` work across `Option`, `Result`, `struct`, payload/recursive `enum`, `List`, `Set`, and `Map` when free of `Secret<T>` and opaque types; plus `match`, `.is_some()`, `.is_none()`, `.is_ok()`, `.is_err()`, `.unwrap_or(def)`), `Decision<T>`, `Untrusted<T>`, `Secret<T>`, `Score<MIN, MAX>`, `Json`, `JsonKind`, `Interp`, `HttpRequest`, `HttpResponse`. No positional tuples — use named `struct` types.
- **Contracts, cleanup & execution budgets**: `requires <pure_expr>`, `ensures <pure_expr>` (using `result`), LIFO `defer { ... }` blocks executed on `return`, `yield`, `?`, `break`, `continue`, and scope exit, and `errdefer { ... }` (valid only in `Result<T, E>` or `Option<T>` functions [`E_ERRDEFER_REQUIRES_FALLIBLE`], forbids inner `return`/`?` [`E_RETURN_IN_DEFER`], runs LIFO interleaved with `defer` strictly on `?`, `.Err`, and `.None` exits). Enforce runtime loop/allocation/copy caps with `@budget(max_steps: N, max_heap_allocs: N, max_buffer_copies: N)` on `fn` and `test` items (`E_INVALID_BUDGET_ATTR`).
- **Generics**: Static monomorphization via `struct Pair<A, B>` and `fn id<T>(x: T) -> T` (no `trait`/`impl`/`extern`).

### Stdlib & Typed `http.serve` Quick Reference

Full signatures, return/error types, and rejected API table live in **[`docs/stdlib-reference.md`](../docs/stdlib-reference.md)**:

- **I/O & builtins**: `println(s)`, `eprintln(s)`, `assert(cond[, msg])`, `assert_eq(a, b)` *(no `io.println`/`io.eprintln`/`print`/`io.print`)*.
- **`env`**: `env.args() -> List<Str>` (`args[0]` is executable), `env.cwd() -> Str`, `env.get(k) -> Option<Str>`.
- **`fs`**: `fs.exists(p)`, `fs.is_dir(p)`, `fs.mtime_ms(p) -> Result<Int, Str>`, `fs.read_to_str(p)`, `fs.write_str(p, s)`, `fs.append_str(p, s)` *(creates parent dirs; `E_SECRET_LEAK` on `Secret<T>`)*, `fs.read_bytes(p)`, `fs.write_bytes(p, b)`, `fs.mkdir_all(p)`, `fs.remove_file(p)`, `fs.rename(src, dst)`, `fs.link(src, dst)`, `fs.read_dir(p)`, `fs.canonicalize(p)`.
- **`proc`**: `proc.run(cmd, args) -> Result<Str, Str>`, `proc.exec_inherit(cmd, args) -> Result<Int, Str>` *(`proc.run_checked` removed; `--docker`/`bmdock` require `--allow-proc` or fail `E_SCRATCH_PROC_FORBIDDEN`)*.
- **`crypto`**: `crypto.sha256_hex(Str|Bytes) -> Str`, `crypto.hmac_sha256_hex(Bytes, Bytes) -> Str` *(both `Bytes`!)*, `crypto.argon2_hash(s) -> Result<Str, Str>`, `crypto.argon2_verify(pwd, hash) -> Bool` *(returns `Bool`, not `Result`)*.
- **`cache` (`uses { cache }`; `E_SECRET_LEAK` on `Secret<T>`)**: `cache.get(tbl, k)`, `cache.contains(tbl, k)`, `cache.len(tbl)`, `cache.version(tbl)`, `cache.put(tbl, k, v)`, `cache.put_scored(tbl, k, score, v)`, `cache.put_if_absent(tbl, k, v)`, `cache.put_scored_if_absent(tbl, k, score, v)`, `cache.remove(tbl, k)`, `cache.clear(tbl)`, `cache.values(tbl)`, `cache.keys(tbl)`, `cache.lock_key(tbl, k) -> Int`, `cache.unlock_key(tok)`.
- **`Instant` (`uses { clock }`) / `Uuid`**: `Instant.now()`, `.elapsed_ms()`, `Instant.unix_ms() -> Int`, `Instant.unix_sec() -> Int`. `Uuid.v4() -> Uuid` (`uses { rand }`), `Uuid.parse(s)`.
- **`Json` & `JsonKind`**: `Json.schema<T>() -> Str`, `Json.decode_validated<T>(raw) -> Result<T, Str>`, `Json.parse(s) -> Result<Json, Str>`, `Json.stringify(j) -> Str`; methods `.get_field(k) -> Json` and `.at(i) -> Json` *(return `Json` with `.kind() == .Null` when absent — **NOT** `Option<Json>`!)*, `.as_str() -> Option<Str>`, `.as_int() -> Option<Int>`, `.as_float() -> Option<Float>`, `.as_bool() -> Option<Bool>`, `.len() -> Int`, `.kind() -> JsonKind` (`.Null`/`.Bool`/`.Int`/`.Float`/`.Str`/`.Array`/`.Object`), `.stringify() -> Str`, `.obj_keys() -> List<Str>`. Serialize structs via `f"{dto}"` *(no `Json.encode`, no static `Json.obj_keys`, no lowercase `json.*`; `decode_validated` requires `Str` keys on `Map<K, V>`)*.
- **`Str` / `StrBuf` / `Bytes` / `ByteBuf`**: `Str.from_{int,bool,float,decimal,uuid,codepoint}`, `.len()`, `.is_empty()`, `.trim()`, `.to_lower()`, `.to_upper()`, `.replace(needle, repl)`, `.split(sep)`, `.find(sub) -> Option<Int>`, `.contains()`, `.starts_with()`, `.ends_with()`, `.slice(s, e)`, `.char_at(i)`, `.byte_at(i) -> Option<Int>`, `.find_byte(byte, start) -> Option<Int>`, `.hash()`, `.html_escape()`, `.json_escape()`, `.json_quote()`, `.parse_int()`, `.parse_float()`. `StrBuf.new()`, `.push(s)`, `.push_html(s)`, `.push_json(s)`, `.finish()` *(no `.push_str`, no `.len()`)*. `Bytes.from_str(s)`, `Bytes.gzip(b)` *(no instance `b.gzip()`)*, `Bytes.concat(a, b)`, `.byte_at(i) -> Option<Int>`, `.find_byte(byte, start) -> Option<Int>`, `.slice(s, e)`, `.to_str()`. `ByteBuf.new()`, `.push_byte(b)`, `.push_bytes(bs)`, `.push_str(s)`, `.push_zeros(n)`, `.finish()`.
- **`List` / `Map` / `Set`**: `List.new<T>()`, `.len()`, `.is_empty()`, `.push(x)`, `.set(i, v)`, `.sort()`, `.extend(other)`, `.get(i)`. `Map.new<K, V>()`, `.len()`, `.contains(k)`, `.insert(k, v)`, `.get(k)`, `.keys() -> List<K>`, `.remove(k) -> Bool`. `Set.new<K>()`, `.len()`, `.contains(x)`, `.insert(x)`.
- **`http` client (`uses { net }`)**: `http.get(url) -> Result<HttpResponse, Str>`, `http.post_json(url, body[, headers_map]) -> Result<HttpResponse, Str>`, `http.request(method, url, headers_map, body_bytes) -> Result<HttpResponse, Str>`.
- **`http.serve(host, port, handler) -> Result<Unit, Str>` (`uses { net }`)**: `handler` accepts a **named top-level fn** OR a **closure** `fn(req: HttpRequest) -> HttpResponse { ... }` capturing only read-only outer `let` bindings (`E_IMMUTABLE_BINDING` rejects `var`/`StrBuf`/`ByteBuf` captures). `HttpRequest` has `{ method: Str, path: Str, headers: Map<Str, Untrusted<Str>>, body: Untrusted<Str> }`; `HttpResponse` has `{ status: Int, headers: Map<Str, Str>, body: Str }`. Ambient `http.{req_header,req_headers,set_test_headers,clear_test_headers}` were removed — construct test requests with `http_test_req` / `http_test_req_hdrs`.
- **Canonical wrappers**: `Untrusted.new(x)` + `Untrusted.validate(u[, pred])`, `Secret.new(x)` + `Secret.expose(s, fn(raw: T) -> R { ... })`, `Interp.tag` *(no `Untrusted.wrap`, `u.validate`, `s.expose`, `Interp.tag_name()`, or lowercase `untrusted`/`secret`)*.

## 3. First-Party AI Primitives: `decide<T>` vs `answer<T>`

Both return `Result<..., Str>` and require the matching capability (`ai.decide`, `ai.answer`). When a program has `uses_ai == false`, `bitmunk_ai.h` and `libbitmunk_ai.a` are omitted completely. Setting `ai_profile: "none"` with `uses_ai == true` fails compilation with **`E_AI_PROFILE_CONFLICT`**.

- **`decide<T>(context, question) -> Result<Decision<T>, Str>`**: Constrained classification/scoring (`E_INVALID_DECIDE_TYPE` rejects invalid types).
  - Allowed `T`: `Bool`, payload-less `enum` with >= 2 variants (annotated with `@desc`), or `Score<MIN, MAX>` (`MIN < MAX`, range <= 255).
  - `Decision<T>` fields: `.value`, `.confidence` (`Float`), `.expected` (`Float`), `.probs` (`Map<Str, Float>`), `.route_review` (`Bool`), `.model_used` (`Str`).
  - Local driver: **Laya** (`POST /v1/systemone`). Cloud driver: **Gemini Decision 2** (`/v1beta/decisions` with fallback).
- **`answer<T>(context, prompt) -> Result<T, Str>`**: Structured generation with compile-time JSON Schema derived from `T` and runtime `where`-clause validation (`Json.decode_validated<T>`).
  - Local driver: **Qwen** (`POST /v1/chat/completions` OpenAI-compat or `/api/chat` Ollama). Cloud driver: **Gemini** `generateContent` JSON Schema.
  - Note: **`cascade` routes `answer<T>` directly to Gemini cloud** (not local Qwen).
- **Offline deterministic capability & AI mocking**: `with mock { ... }` supports zero-vtable doubles for `clock => <unix_ms>`, `rand => <seed>`, `env => { "K": "V" }`, `fs => { "/p": "body" }`, `io => .Silent` / `.Capture` (with test-only `test_stdout()` / `test_stderr()`), `proc => { "cmd": "out" | exit_code }`, zero-socket typed `http => handler_fn_or_closure`, `decide<T>`, and `answer<T>`. Every `test` block automatically isolates `cache.*` state.
  ```bm
  test "mocked triage" with mock {
      decide<Queue> => .Billing,
      decide<Score<1, 5>> => 4,
      decide<Bool> => false,
      answer<DraftReply> => "{\"subject\":\"Re: Invoice\",\"body\":\"Refund queued.\"}",
  } {
      let res = triage_ticket(Untrusted.new(sample));
      match res {
          .Ok(o) => assert(o.queue == .Billing),
          .Err(e) => assert(false),
      }
  }
  ```
- **Live AI tests**: Tag with `@live_ai`; skipped in default `test`, executed with `bitmunk test --live-ai`.

### Runtime AI Environment Variables

| Variable | Purpose |
| --- | --- |
| `BITMUNK_AI_PROFILE` | `cascade` (default), `local`, `cloud`, `laya`, `gemini-decision-2`, `qwen`, `gemini` |
| `BITMUNK_AI_CONFIG` | Optional JSON config file path (lower precedence than env vars) |
| `BITMUNK_LAYA_URL` / `BITMUNK_LAYA_MODEL` | Laya server URL (default `http://127.0.0.1:8000`) & model |
| `BITMUNK_QWEN_URL` / `BITMUNK_QWEN_MODEL` / `BITMUNK_QWEN_MODE` | Qwen URL (default `http://127.0.0.1:11434`), model (default **`qwen2.5`**), `openai` or `ollama` |
| `GEMINI_API_KEY` (or `BITMUNK_GEMINI_API_KEY`) | Gemini API key (required for `cloud`/`cascade`) — never log or print |
| `BITMUNK_GEMINI_BASE_URL` | Override Gemini endpoint base URL |
| `BITMUNK_DECIDE_MODEL` / `BITMUNK_ANSWER_MODEL` / `BITMUNK_FALLBACK_MODEL` | Override Gemini model names |
| `BITMUNK_CASCADE_MIN_CONFIDENCE` | Cascade escalation threshold in `0.0..=1.0` (default `0.80`) |
| `BITMUNK_STRICT_DECISIONS_ENDPOINT` | `1`/`true` to fail instead of falling back if `/v1beta/decisions` is unavailable |
| `BITMUNK_AI_TIMEOUT_MS` | Per-request timeout in ms |

**Profile precedence**: `--ai-profile` > `BITMUNK_AI_PROFILE` > `BITMUNK_AI_CONFIG` > `acorn.bm` `ai_profile` > `cascade`.

## 4. Colorless M:N Structured Concurrency

No `async`/`await` function coloring; all constructs require explicit bounds:

```bm
let both = par {
    route_dec: decide<Queue>(ctx, "Which queue owns this ticket?"),
    urg_dec: decide<Score<1, 5>>(ctx, "Urgency 1 to 5?"),
} timeout(10s);

let mapped = par_map(items, limit: 4, timeout: 5s, fn(x: Int) -> Int {
    return x * 2;
});

let fastest = race {
    compute_a(x),
    compute_b(x),
} timeout(500ms);
```

## 5. Acorn Package Manager (`acorn.bm` & `acorn.lock.json`)

Native manifest syntax (no prose comments allowed). Both `acorn.bm` and `acorn.lock.json` use the single canonical field name **`allow_uses`** (`allowed_uses` was removed).

```bm
Package {
    name: "web_primitives_poc",
    version: "0.6.7",
    ai_profile: "none",
    arch: Arch {
        max_file_lines: 500,
        max_file_ast_nodes: 3500,
        max_fn_lines: 100,
        max_clone_stmts: 8,
    },
    deps: [
        Dep { name: "bm_web_kit", version: "0.6.0", allow_uses: ["cache", "crypto", "fs", "secret.expose"] },
    ],
    grants: [
        Grant { via: ["bm_web_kit", "bm_json"], allow_uses: [], allow_ffi: false },
    ],
}
```

Commands (standalone `acorn` binary built from `core/acorn/`):
- `acorn templates [--json]` — list all 11 built-in templates (`cli`, `lib`, `web`, `ai-agent`, `macos-ui`, `android-app`, `ffi-binding`, plus vibe quick-starts `tracker`, `crm`, `saas`, `game`); `acorn new` / `acorn init` also accept any remote GitHub template via `-t github.com/<owner>/<repo>[/<subdir>][@<ver>]`
- `acorn new <dir> [-t/--template <id|github.com/...>] [--lib]` — scaffold a package from a built-in template (`tracker`/`crm`/`saas` auto-import `bm_web_kit` v0.6.0 + `bm_json` v0.1.1; `game` also attaches `bm_web_game` v0.1.0 + transitive `Grant`, with direct GitHub fallback if `acorns.bitmunk.ai` is blocked and fail-closed exit `1` if offline/unreachable) or directly from a remote GitHub template directory
- `acorn init [dir] [-t/--template <id|github.com/...>] [--lib]` — initialize Acorn in an existing directory without clobbering files
- `acorn add <name|github.com/...>[@<ver>] [--path <dir>] [--git <url>] [--tag <ref>] [--subdir <rel>] [--sha256 <hex64>] [--store] [--version <v>] [--allow-uses <caps>]` — add a dependency from a Go-style GitHub specifier (`github.com/<owner>/<repo>[/<subdir>]@<ver>` — auto-resolves monorepo/root tags and scans required capabilities when `--allow-uses` is omitted), local path, Git tarball (`#subdir=`), or Acorn registry (`ACORN_REGISTRY_URL`, default `https://acorns.bitmunk.ai`, `ACORN_OFFLINE=1` to disable network), recursively hydrate transitive deps, and auto-merge required `Grant` entries
- `acorn install [dir]` — verify local store entries and recursively hydrate missing direct and transitive remote/git/registry dependencies into `~/.acorn/store/v1/<sha256>`
- `acorn publish [dir] [--repo <url>] [--tag <ref>] [--subdir <rel>] [--summary <s>] [--category <c>] [--dry-run] [--json]` — publish package metadata (including versioned `deps`) to `<ACORN_REGISTRY_URL>/v1/packages` using `ACORN_PUBLISH_TOKEN`
- `acorn lock [dir]` — compute deterministic SHA-256 Merkle hashes into `acorn.lock.json`
- `acorn verify [dir] [--json]` — verify lockfile integrity (`E_LOCKFILE_MISMATCH`) and capability ceilings
- `acorn tree [dir] [--json]` — print dependency DAG and allowed capabilities
- `acorn search [query] [--json]` — search the Acorn registry, local store, and built-in catalog
- `acorn store [status|path] [--json]` — inspect the local content-addressable store
- `acorn upgrade [--check] [--version <tag>] [--dir <path>] [--repo <owner/repo>] [--force] [--auto] [--quiet] [--json]` (alias `self-update`) — check/atomically update the installed prebuilt toolchain (`bitmunk`, `acorn`, `bitmunk-core`, `bmdock`, libs, headers) to `releases/latest`
- `acorn check [dir] [--json] [--only <pfx>] [--allow-holes] [--no-cache] [--step-limit <N>] [--unlocked]` — delegate to `bitmunk check`
- `acorn test [dir] [--live-ai] [--json] [--unlocked] [--seed <N>] [--seeds <A:B>] [--fuzz <N|Dur>] [--replay <bt1_...>]` — delegate to `bitmunk test`
- `acorn build [dir] [--release] [--static] [--docker] [-t <ref>] [--allow-proc] [--unlocked] [--ai-profile=<p>] ...` — delegate to `bitmunk build`
- `acorn run [dir] [--release] [--ai-profile <p>] [--unlocked] [-- <args>...]` — delegate to `bitmunk run`
- `acorn deadcode [dir] [--json] [--reset]` — delegate to `bitmunk deadcode`
- `acorn map [dir] [--json]` — delegate to `bitmunk map`
- `acorn rewrite [dir] [--dry-run] [--json]` — delegate to `bitmunk rewrite`
- `acorn show <symbol> [dir] [--sig] [--docs] [--callers] [--json]` — delegate to `bitmunk show`
- `acorn guide [topic] [--json]` — delegate to `bitmunk guide`
- `acorn mutate [dir] [--only <prefix>] [--min-score <0..100>] [--json]` — delegate to `bitmunk mutate`

### If `acorns.bitmunk.ai` is blocked (`go get`-style direct GitHub workflow)

Some agent sandboxes block `acorns.bitmunk.ai` from the shell while allowing GitHub (`codeload.github.com`):
- **Built-in vibe templates & pinned `bm_*` packages**: `acorn new my_app -t <tracker|crm|saas|game>` and `acorn add bm_web_kit@0.6.0` automatically fall back to direct `github.com/bitmunk-ai/acorns/packages/<pkg>@<ver>` downloads with zero extra flags. For multi-user or Cloud Run web apps, default to **`bm_odm`** (`acorn add github.com/bitmunk-ai/acorns/packages/bm_odm@0.3.0`; `BM_ODM_BACKEND=memory` in local dev & tests, zero-key GCP Metadata Server ADC on Cloud Run — see §7.3).
- **Any 1st-party or 3rd-party package (or remote template)**:
  1. Discover packages via your web fetch tool (not `curl`) on `https://acorns.bitmunk.ai/v1/packages` or `https://acorns.bitmunk.ai/v1/packages/<name>/<version>` and read its `direct_spec` (e.g., `github.com/bitmunk-ai/acorns/packages/bm_web_game@0.1.0`) and optional `merkle_sha256`.
  2. Install directly from GitHub in one command (`acorn` resolves the tag, scans capabilities unless `--allow-uses` is set, hydrates transitive deps, and merges `Grant` entries):
     ```sh
     acorn add github.com/<owner>/<repo>[/<subdir>]@<version> [--sha256 <merkle_sha256>]
     ```
  3. Scaffold any remote GitHub template directly:
     ```sh
     acorn new my_app -t github.com/<owner>/<repo>[/<subdir>][@<version>]
     ```
  4. Verify with `acorn tree`, `acorn verify`, `acorn check`, and `acorn test`. If both web fetch and GitHub are blocked, ask the user to allow the domain rather than looking for another route.

Direct `bitmunk` commands: `build`, `check`, `test`, `run`, `verify`, `report`, `deadcode`, `map`, `rewrite`, `show`, `guide`, `mutate`, `upgrade` (alias `self-update`), `version`, `help` (unknown commands/flags exit `2`). Key flags: `--emit-cert <file.bmcert>`, `--allow-proc`, `--unlocked`, `--no-cache`, `--dry-run`, `--sig`, `--docs`, `--callers`, `--list [<sym>]`, `--only <prefix>`, `--seed <N>`, `--seeds <START:COUNT>`, `--fuzz <N|Duration>`, `--replay <bt1_hex>`, `--min-score <0..100>`, `--step-limit <N>`, `--allow-holes`.

## 6. LLM Maintenance Workflow

1. **Orient**: Run `bitmunk map <path> --json` to inspect module Merkle hashes, symbols (`signature`, `intent`), calls/callers, and test status; use `bitmunk show <symbol> [path] [--sig] [--docs] [--callers] [--json]` (`E_UNKNOWN_SYMBOL` if missing) for single-symbol inspection, and `bitmunk guide [topic] [--json]` for offline built-in reference.
2. **Edit & check**: Make minimal, comment-free edits within file/function budgets; run `bitmunk check <path> --json`. Exact diagnostic JSON schema:
   `{"severity": "error"|"info", "code": "E_...", "message": "...", "fix_hint": "...", "file": "...", "line": N, "col": N}`.
3. **Verify**: Run `bitmunk test <path> --json` (supports `--list [<symbol>]`, `--only <symbol>`, and native `setjmp` property testing `test "name" (t: Tape) { ... }` with `t.{bool,byte,int,str,bytes,assume,show}`, explicit `Tape.draw<T>(t)`, ShortLex shrinking, and `--seed`/`--seeds`/`--fuzz`/`--replay <bt1_hex>`; pure `uses {}` and fully mocked non-`@live_ai` tests cache pass verdicts under `.bitmunk/cache/verdicts_v1/`, and modular `.o` objects cache under `.bitmunk/cache/obj/`; bypass with `--no-cache` or `BITMUNK_NO_VERDICT_CACHE=1`), `--live-ai` when touching AI prompts/types, `bitmunk mutate <path> --min-score 80 --json` for proof + single-compile runtime mutation scoring, plus `acorn verify --json` (or `bitmunk verify`) when dependencies change.
4. **Build & audit liveness**: Run `bitmunk build <path>` (optional `--emit-llvm` / `--emit-asm`), execute the binary so `.bitmunk/liveness.json` records runtime hits (`SIGUSR1` flushes long-running servers), then run `bitmunk deadcode <path> --json`.

### Verified-Coding Agent Inner Loop (`@verified` & `@spec`)

When authoring or modifying `@verified` pure logic (see `docs/THREAT_MODEL.md` and `examples/verified_triage_core/`):

1. **Specs first & strict `World` split**: Write `requires`/`ensures`/`where` contracts and pure `@spec` helpers *before* implementing function bodies. Keep `@verified` pure business logic separate from `decide<T>`, `answer<T>`, and capability I/O `World` edges.
2. **Always-on fast check erasure & QF-LIA linear subset rules**: Even un-contracted loops get bounded interval + difference-constraint Farkas proofs batch-verified by `bitmunk-core`, erasing proved `ChkBounds` checks into `bm_list_get_unchecked`.
   - The solver handles **linear integer arithmetic (LIA)** only — no non-constant `x * y`, no integer division inside obligations, no non-linear `Decimal`/`Float`.
   - Add explicit upper bounds in `requires` so checked 64-bit `Int` overflow checks (`:hi`) can prove.
   - Split equality goals (`a == b`) into `>=` and `<=` when not directly closed.
   - Default `--step-limit` is **`1000`** for `@verified` functions and **`250`** for non-`@verified` functions.
3. **Fast targeted inner loop**:
   ```bash
   bitmunk check <path> --only <fn> --allow-holes --json
   ```
   Use `?name` holes for unfinished sub-expressions (`I_HOLE`), `{! expr !}` probes for runtime intermediates (never inside contracts), and counterexamples (`E_VERIFICATION_FAILED`, exit `1`) to fix missing preconditions, loop invariants (`while cond invariant <expr>`), or bugs. Exit `3` (`E_VERIFICATION_BUDGET`) means the bounded solver hit its limit.
4. **Anti-reward-hacking rule**: **NEVER** weaken `ensures`, strengthen `requires`, delete `where`, replace contracts with tautologies, or remove `@verified` just to make a check pass.
5. **Clean sign-off, `.bmcert` export & mutation testing**:
   - Run `bitmunk report <path> --no-cache --emit-cert audit.bmcert --json` and verify `"ok": true` and `"trust": { "clean": true }` (`cached_certs: 0`, `holes: 0`, `core_kernel_present: true`).
   - Optionally inspect independently: `bitmunk-core check audit.bmcert --json` / `bitmunk-core show audit.bmcert --symbol <mod::fn> --json`.
   - Run **mutation testing**: `bitmunk mutate <path> --min-score 100 --json` verifies that `@verified` mutants fail proof (`by: "proof"`) and runtime mutants fail tests (`by: "test"`).

## 7. Generic Web Primitives & `bm_web_kit` v0.6.0

`bm_web_kit` v0.6.0 (`allow_uses: ["cache", "crypto", "fs", "secret.expose"]`) provides 11 modules: `sql`, `html`, `security`, `url`, `http`, `ui`, `client`, `store`, `auth`, `rpc`, `components`. Arcade game helpers (`game`, `leaderboard`, `ui`) live in `bm_web_game` v0.1.0 built on `bm_web_kit`.

- **Zero-macro DTO reflection**: Compile-time `BmTypeInfo` metadata enables `Json.decode_validated<T>(raw)`, `f"{dto}"` JSON serialization, and `Json.schema<T>() -> Str` emission with `where` enforcement.
- **Tagged safe interpolation**: `sql"SELECT * FROM orders WHERE id = {id}"` and `html"<h1>Hello {name}</h1>"` produce `Interp` (`.render()`, `.tag`, `.parts()`, `.args()`, `.is_arg_tainted(i)`). `html"..."` auto-escapes HTML entities on `.render()` and `f"{html_interp}"`. Bitmunk has no built-in SQL driver; pass `sql"..."` parts and bound args to your own DB adapter.
- **Taint & secret wrappers**: `Untrusted<T>` enforces explicit sanitization; `Secret<T>` prevents accidental logging/persistence/serialization outside `Secret.expose` (`uses { secret.expose }`).
- **Capability DI, `defer`, money & HTTP**: `uses { ... }` modules, LIFO `defer`, `Decimal` (`19.99d`), `Uuid.v4()` (`rand`) / `Uuid.parse()`, `crypto.{sha256_hex,hmac_sha256_hex,argon2_hash,argon2_verify}`, `cache.*` (`cache`), `http.{get,post_json,request,serve}` (`net`), and `par_map`.

### 7.1 Mandatory Credential Hygiene (`Secret<T>`)

All API keys, `Authorization: Bearer` tokens, session cookies, webhook secrets, and signing keys MUST be typed **`Secret<Str>`** at ingress/minting boundaries via `bm_web_kit.auth`:
- **Ingress & minting**: `req_bearer_token(req: HttpRequest) -> Option<Secret<Str>>`, `req_cookie_secret(req: HttpRequest, cookie_name: Str) -> Option<Secret<Str>>`, `load_signing_secret(env_opt, dev_fallback) -> Secret<Str>`, `sign_session(key, sub, exp_sec) -> Secret<Str>`, `verify_session(key, tok, now_sec) -> Option<Str>`, `issue_signed_api_key(pfx, key, key_id) -> Secret<Str>`, `verify_signed_api_key(pfx, key, tok) -> Option<Str>`.
- **Safe egress**: `secret_masked_preview(tok) -> Str` (prefix + last 4 only), `reveal_once_json_field(field, val) -> Str`, `http_response_set_secret_cookie(status: Int, ctype, name, tok, max_age_sec, body) -> HttpResponse` (`HttpOnly; SameSite=Lax; Cache-Control: no-store`).
- **Static enforcement (`E_SECRET_LEAK`)**: Never pass `Secret<T>` to `println`/`eprintln`, `f"..."`, tagged strings, `cache.*`, `fs.{write_str,append_str}`, `.to_str()`, `.to_json()`, or `Json.stringify`. Unwrap only inside `Secret.expose(tok, fn(raw: Str) -> R { ... })`.

### 7.2 Canonical Client/Server Protocol — Bitmunk Typed RPC (`Json.schema<T>()` + `bm_web_kit.rpc`)

Prefer **Bitmunk Typed RPC** (tRPC/Connect-style) over ad-hoc REST or GraphQL for all browser ↔ server queries and mutations:
- **Single source of truth**: `.bm` `struct`/`enum` DTOs + `where` refinements → compile-time **`Json.schema<T>() -> Str`**.
- **One route shape**: `POST /rpc/<proc>` matched via `rpc_match_proc(req.path)` and decoded via `Json.decode_validated<Req>(req.body)` (`req.body` is already `Untrusted<Str>`).
- **One JSON envelope**: `{"ok":true,"proc":"<name>","data":...}` (`rpc_ok`) / `{"ok":false,"proc":"<name>","error":{"code":"...","message":"..."}}` (`rpc_err(status: Int, ...)`, `rpc_validation_err`, `rpc_unauthorized`, `rpc_rate_limited`).
- **Introspection & validating SDK**: Serve `GET /rpc/schema.json` (`rpc_schema_manifest_json`, linked from `/llms.txt`) and `GET /rpc/client.js` (`rpc_client_js`, exposing `window.rpc.call(proc, input)`, `window.rpc.procs[proc](input)`, and `window.rpc.setBearerToken(tok)`).
- **Typed test requests**: Use `http_test_req(method, path, body)` or `http_test_req_hdrs(method, path, hdrs, body)` with explicit `Map.new<Str, Str>()`.

### 7.3 Typed Document ODM & GCP Firestore (`bm_odm` v0.3.0)

`bm_odm` v0.3.0 (`acorn add github.com/bitmunk-ai/acorns/packages/bm_odm@0.3.0`, zero `proc` capability — 100% `bmdock` `FROM scratch` safe; `allow_uses: ["cache", "clock", "crypto", "env", "fs", "net", "rand", "secret.expose"]`) is the **recommended default persistence layer for multi-user and Cloud Run web apps**. Set `BM_ODM_BACKEND=memory` in local dev and tests for zero-network offline TDD (`cache.*`), and deploy to Cloud Run using zero-key GCP Metadata Server ADC over pooled HTTP/2 `h2` + Firestore REST v1 (named databases via `FIRESTORE_DATABASE_ID` or `firebase-applet-config.json` `.firestoreDatabaseId`).

- **Concise 2-segment package-root API (`bm_odm.*` — prefer over 3-segment `odm_*`, note `query_where` because `where` is a keyword)**:
  - **Types**: `bm_odm.Db`, `bm_odm.OdmCol<T>`, `bm_odm.OdmDoc<T>` (`.id`, `.data`, `.update_token`), `bm_odm.OdmPage<T>` (`.items`, `.next_cursor`, `.has_more`), `bm_odm.Tx`, `bm_odm.Write`, `bm_odm.Query`, `bm_odm.Filter`, `bm_odm.Order`, `bm_odm.Transform`, `bm_odm.DocId`, `bm_odm.TimestampMs`.
  - **Connect & Collections**: `bm_odm.from_env(fallback_db_id) -> Result<bm_odm.Db, Str>`, `bm_odm.memory(db_id, ns) -> bm_odm.Db`, `bm_odm.col<T>(name) -> bm_odm.OdmCol<T>`, `bm_odm.col_indexed<T>(name, indexes)`, `bm_odm.subcol<P, C>(parent, parent_id, child_name)`, `bm_odm.new_id() -> bm_odm.DocId`, `bm_odm.now_ms() -> bm_odm.TimestampMs`.
  - **CRUD & Queries**: `bm_odm.get<T>(db, col, id) -> Result<Option<bm_odm.OdmDoc<T>>, Str>`, `bm_odm.get_required<T>(db, col, id)`, `bm_odm.create<T>(db, col, id, val)`, `bm_odm.add<T>(db, col, val)`, `bm_odm.put<T>(db, col, id, val)`, `bm_odm.patch<T>(db, col, id, ops)`, `bm_odm.delete<T>(db, col, id) -> Result<Bool, Str>`, `bm_odm.query<T>(db, col, q) -> Result<bm_odm.OdmPage<T>, Str>`, `bm_odm.query_where(filters, orders, page_size) -> bm_odm.Query`, `bm_odm.with_cursor(q, cursor_opt)`, `bm_odm.eq_str(f, v)`, `bm_odm.eq_int(f, v)`, `bm_odm.gte_int(f, v)`, `bm_odm.lte_int(f, v)`, `bm_odm.asc(f)`, `bm_odm.desc(f)`.
  - **Batch & Transactions**: `bm_odm.write_create<T>(col, id, val) -> bm_odm.Write`, `bm_odm.write_put<T>(col, id, val)`, `bm_odm.write_transform<T>(col, id, ops)`, `bm_odm.write_delete<T>(col, id)`, `bm_odm.set_str(f, v)`, `bm_odm.set_int(f, v)`, `bm_odm.inc_int(f, delta)`, `bm_odm.commit_writes(db, writes) -> Result<Unit, Str>`, `bm_odm.tx_begin(db) -> Result<bm_odm.Tx, Str>` (pair with `defer { bm_odm.tx_cleanup(tx); }`), `bm_odm.tx_get<T>(tx, col, id)`, `bm_odm.tx_commit(tx, writes) -> Result<Unit, Str>`, `bm_odm.classify_err(err)`, `bm_odm.rpc_err(proc_name, err)`.
  - **Transaction example**:
    ```bm
    @note("Serialize RMW under transaction snapshot")
    let tx = bm_odm.tx_begin(db)?;
    defer { bm_odm.tx_cleanup(tx); }
    let w = bm_odm.tx_get<Wallet>(tx, wallets, wid)?;
    bm_odm.tx_commit(tx, [bm_odm.write_put<Wallet>(wallets, wid, next_w), bm_odm.write_put<Order>(orders, oid, next_o)])?;
    ```
- **3-segment compatibility & extra helpers**: Legacy `bm_odm.<mod>.<sym>` paths (`types`, `query_lint`, `memory_engine`, `env_auth`, `odm`) and `odm_*` functions (`odm_col_typed<T>`, `odm_get_many_map<T>`, `odm_put_cas<T>`, `odm_on_index`, `odm_export_indexes_json`, `odm_reset_memory`, `odm_test_set_clock_ms`, `odm_test_inject_conflict_once`) remain 100% supported.
- **4 Multi-DB Portability Seams**: (1) `OdmBackend` (`Memory`, `Emulator`, `GcpRest`), (2) `OdmDialect` (`FirestoreStrict` vs `MongoFlexible` query linter), (3) `"v1:..."` engine-neutral opaque pagination cursors (`cursor_encode`/`cursor_decode`), and (4) `odm_portable_flat_collection_name("users/u1/orders") -> "users__orders"`.

## 8. Mandatory Container Packaging & Deployment (`bmdock`)

Every Bitmunk service or binary container build and deployment (Cloud Run `BYOP`, Docker, OCI registries) MUST use **`bmdock`** to build a minimal, daemonless **`FROM scratch`** static musl OCI container image instead of `--no-build --base-image=osonly24` or hand-written Dockerfiles:

- Build & package via `bitmunk build <path> --release --static --docker -t <registry>/<repo>/<image>:<tag> [--copy <src>:<dst>]...` (or `bmdock build <path> --tag <image:tag> [--copy <src>:<dst>]... [--binary <elf>] [-o <archive.tar>] [--oci-layout <dir>] [--load] [--push] [--insecure] [--port 8080/tcp] [--user <uid:gid>] [--allow-proc] [--json]`; check version via `bmdock --version`).
- Bundle static frontend files or directories (such as `web/` HTML/CSS/JS) directly into the `FROM scratch` layer with repeatable `--copy <src>:<dst>` (e.g. `bitmunk build . --release --static --docker --copy web:/web -t myapp:latest`).
- `bmdock` defaults to non-root **`--user 65532:65532`**; writable mounted host volumes (e.g. `-v ./data:/data`) need UID `65532` write permission (`chown 65532:65532`) or an explicit `--user <uid>:<gid>` (e.g. `--user 0:0`).
- Linux release tarballs bundle `lib/musl/libbitmunk_{core,rt,ai}.a` and `lib/musl/libunwind.a` (for source builds, run `make runtime-musl tools`). Linking `--static` / `--docker` on Linux requires `musl-gcc` (`sudo apt-get install musl-tools`) in addition to `clang` — no Rust toolchain is required.
- `bmdock` inspects ELF headers (`PT_INTERP`) and **refuses dynamic glibc binaries** in `FROM scratch` images.
- Only fall back to `--no-build --base-image=osonly24 --run-upload` when deploying to a **Starter Tier** GCP project that blocks custom images / Artifact Registry.
- Bitmunk's musl runtime embeds `rustls` and `webpki-roots` directly into the static ELF binary, so `FROM scratch` images require zero OS base layer and no `/etc/ssl/certs`.
