#!/usr/bin/env bash
set -euo pipefail

export BITMUNK_NO_AUTO_UPDATE=1

REPO_ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BOOTSTRAP_DIR="$REPO_ROOT/target/bootstrap"
COMPILER_DIR="$REPO_ROOT/core/compiler"
ACORN_DIR="$REPO_ROOT/core/acorn"
VERIFIER_DIR="$REPO_ROOT/core/verifier"
COMPAT_FILE="$REPO_ROOT/COMPATIBILITY"

if [ ! -f "$COMPAT_FILE" ]; then
    echo "error: missing compatibility contract at $COMPAT_FILE" >&2
    exit 1
fi
# shellcheck source=../COMPATIBILITY
source "$COMPAT_FILE"
: "${MIN_BOOTSTRAP_VERSION:?MIN_BOOTSTRAP_VERSION is not set in COMPATIBILITY}"
: "${MIN_RUNTIME_ABI_VERSION:?MIN_RUNTIME_ABI_VERSION is not set in COMPATIBILITY}"

PREBUILT_RUNTIME="${BITMUNK_PREBUILT_RUNTIME:-0}"
USE_STAGE0="${BITMUNK_USE_STAGE0:-0}"
VERIFY_MIN_COMPAT="${BITMUNK_VERIFY_MIN_COMPAT:-0}"

while [ "$#" -gt 0 ]; do
    case "$1" in
        --prebuilt-runtime)
            PREBUILT_RUNTIME=1
            shift
            ;;
        --from-stage0)
            USE_STAGE0=1
            shift
            ;;
        --verify-min-compat)
            VERIFY_MIN_COMPAT=1
            shift
            ;;
        -h|--help)
            cat <<'EOF'
Usage: scripts/bootstrap.sh [options]

Options:
  --prebuilt-runtime   Reuse prebuilt libbitmunk_{core,rt,ai}.a (skip Cargo build)
  --from-stage0        Bootstrap from checked-in core/stage0/bitmunk_stage0.c
  --verify-min-compat  Bootstrap HEAD using exact v${MIN_BOOTSTRAP_VERSION} release
EOF
            exit 0
            ;;
        *)
            echo "error: unknown option: $1" >&2
            exit 2
            ;;
    esac
done

if [ "$VERIFY_MIN_COMPAT" = "1" ] && [ "$USE_STAGE0" = "1" ]; then
    echo "error: --verify-min-compat cannot be combined with --from-stage0" >&2
    exit 2
fi

extract_bin_version() {
    local bin="$1"
    [ -x "$bin" ] || return 0
    local line tok
    line="$(BITMUNK_NO_AUTO_UPDATE=1 "$bin" --version 2>/dev/null || true)"
    tok="$(printf '%s\n' "$line" | awk 'NR==1 { print $2 }')"
    tok="${tok#v}"
    tok="${tok%%-*}"
    tok="${tok%%+*}"
    printf '%s' "$tok"
}

semver_ge() {
    local a="${1#v}"
    local b="${2#v}"
    a="${a%%-*}"; a="${a%%+*}"
    b="${b%%-*}"; b="${b%%+*}"
    local a1 a2 a3 b1 b2 b3
    IFS='.' read -r a1 a2 a3 _ <<< "$a"
    IFS='.' read -r b1 b2 b3 _ <<< "$b"
    if ! [[ "${a1:-}" =~ ^[0-9]+$ && "${a2:-}" =~ ^[0-9]+$ && "${a3:-}" =~ ^[0-9]+$ ]]; then
        return 1
    fi
    if ! [[ "${b1:-}" =~ ^[0-9]+$ && "${b2:-}" =~ ^[0-9]+$ && "${b3:-}" =~ ^[0-9]+$ ]]; then
        return 1
    fi
    if (( 10#$a1 != 10#$b1 )); then
        (( 10#$a1 > 10#$b1 ))
        return
    fi
    if (( 10#$a2 != 10#$b2 )); then
        (( 10#$a2 > 10#$b2 ))
        return
    fi
    (( 10#$a3 >= 10#$b3 ))
}

dir_has_runtime_libs() {
    local d="$1"
    [ -n "$d" ] \
        && [ -f "$d/lib/libbitmunk_core.a" ] \
        && [ -f "$d/lib/libbitmunk_rt.a" ] \
        && [ -f "$d/lib/libbitmunk_ai.a" ]
}

copy_runtime_libs_from() {
    local src_root="$1"
    if [ "$src_root" = "$REPO_ROOT" ]; then
        return 0
    fi
    local f
    for f in libbitmunk_core.a libbitmunk_rt.a libbitmunk_ai.a; do
        if ! cmp -s "$src_root/lib/$f" "$REPO_ROOT/lib/$f"; then
            cp "$src_root/lib/$f" "$REPO_ROOT/lib/$f"
        fi
    done
    if [ -d "$src_root/lib/musl" ]; then
        mkdir -p "$REPO_ROOT/lib/musl"
        local mf base
        for mf in "$src_root"/lib/musl/*.a; do
            [ -f "$mf" ] || continue
            base="$(basename "$mf")"
            if ! cmp -s "$mf" "$REPO_ROOT/lib/musl/$base"; then
                cp "$mf" "$REPO_ROOT/lib/musl/$base"
            fi
        done
    fi
}

mkdir -p "$REPO_ROOT/lib" "$REPO_ROOT/bin" "$BOOTSTRAP_DIR"

NEED_PREBUILT=0
if [ "$PREBUILT_RUNTIME" = "1" ] || ! command -v cargo >/dev/null 2>&1; then
    NEED_PREBUILT=1
fi

SEED_BIN=""
SEED_DIR=""
SEED_VER=""
SEED_LABEL=""

if [ "$USE_STAGE0" != "1" ]; then
    echo "==> [1/5] Resolving bootstrap seed compiler (MIN_BOOTSTRAP_VERSION=${MIN_BOOTSTRAP_VERSION})"
    if [ "$VERIFY_MIN_COMPAT" = "1" ]; then
        MIN_TAG="v${MIN_BOOTSTRAP_VERSION}"
        SEED_DIR="$BOOTSTRAP_DIR/seed-${MIN_TAG}"
        sh "$REPO_ROOT/scripts/install.sh" --version "$MIN_TAG" --dir "$SEED_DIR"
        SEED_BIN="$SEED_DIR/bin/bitmunk"
        SEED_VER="$(extract_bin_version "$SEED_BIN")"
        if [ ! -x "$SEED_BIN" ] || ! semver_ge "$SEED_VER" "$MIN_BOOTSTRAP_VERSION"; then
            echo "error: installed minimum bootstrap seed $SEED_BIN has version '${SEED_VER:-unknown}' (expected >= $MIN_BOOTSTRAP_VERSION)" >&2
            exit 1
        fi
        SEED_LABEL="release ${MIN_TAG} ($SEED_BIN)"
    elif [ -n "${BITMUNK_SEED:-}" ]; then
        if [ ! -x "$BITMUNK_SEED" ]; then
            echo "error: BITMUNK_SEED '$BITMUNK_SEED' is not executable" >&2
            exit 1
        fi
        SEED_VER="$(extract_bin_version "$BITMUNK_SEED")"
        if ! semver_ge "$SEED_VER" "$MIN_BOOTSTRAP_VERSION"; then
            echo "error: BITMUNK_SEED '$BITMUNK_SEED' has version '${SEED_VER:-unknown}', which is older than MIN_BOOTSTRAP_VERSION=${MIN_BOOTSTRAP_VERSION}" >&2
            exit 1
        fi
        SEED_BIN="$BITMUNK_SEED"
        CAND_ROOT="$(cd "$(dirname "$SEED_BIN")/.." && pwd)"
        if [ -f "$CAND_ROOT/lib/libbitmunk_core.a" ]; then
            SEED_DIR="$CAND_ROOT"
        fi
        SEED_LABEL="BITMUNK_SEED v${SEED_VER} ($SEED_BIN)"
    else
        REPO="${BITMUNK_REPO:-bitmunk-ai/bitmunk}"
        LATEST_URL="$(curl -fsSLI --max-time 5 -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest" 2>/dev/null || true)"
        LATEST_TAG="${LATEST_URL##*/}"
        if [[ "$LATEST_TAG" == v* ]] && semver_ge "${LATEST_TAG#v}" "$MIN_BOOTSTRAP_VERSION"; then
            LATEST_VER="${LATEST_TAG#v}"
            LOCAL_VER="$(extract_bin_version "$REPO_ROOT/bin/bitmunk")"
            if [ -x "$REPO_ROOT/bin/bitmunk" ] \
                && semver_ge "$LOCAL_VER" "$LATEST_VER" \
                && { [ "$NEED_PREBUILT" != "1" ] || dir_has_runtime_libs "$REPO_ROOT"; }; then
                SEED_BIN="$REPO_ROOT/bin/bitmunk"
                SEED_VER="$LOCAL_VER"
                if dir_has_runtime_libs "$REPO_ROOT"; then
                    SEED_DIR="$REPO_ROOT"
                fi
                SEED_LABEL="local bin/bitmunk v${SEED_VER}"
            else
                SEED_DIR="$BOOTSTRAP_DIR/seed-latest"
                sh "$REPO_ROOT/scripts/install.sh" --version "$LATEST_TAG" --dir "$SEED_DIR"
                SEED_BIN="$SEED_DIR/bin/bitmunk"
                SEED_VER="$(extract_bin_version "$SEED_BIN")"
                SEED_LABEL="latest release ${LATEST_TAG} ($SEED_BIN)"
            fi
        else
            echo "    note: could not resolve latest GitHub Release tag (offline or unavailable); checking local seeds"
            PATH_BITMUNK="$(command -v bitmunk 2>/dev/null || true)"
            for cand in \
                "$REPO_ROOT/bin/bitmunk" \
                "$BOOTSTRAP_DIR/seed-latest/bin/bitmunk" \
                "$PATH_BITMUNK" \
                "$HOME/.bitmunk/bin/bitmunk"; do
                [ -n "$cand" ] && [ -x "$cand" ] || continue
                cand_ver="$(extract_bin_version "$cand")"
                if semver_ge "$cand_ver" "$MIN_BOOTSTRAP_VERSION"; then
                    SEED_BIN="$cand"
                    SEED_VER="$cand_ver"
                    CAND_ROOT="$(cd "$(dirname "$cand")/.." && pwd)"
                    if dir_has_runtime_libs "$CAND_ROOT"; then
                        SEED_DIR="$CAND_ROOT"
                    fi
                    SEED_LABEL="offline seed v${SEED_VER} ($SEED_BIN)"
                    break
                fi
            done
            if [ -z "$SEED_BIN" ]; then
                echo "    note: no offline bitmunk >= ${MIN_BOOTSTRAP_VERSION} found; falling back to core/stage0/bitmunk_stage0.c"
                USE_STAGE0=1
            fi
        fi
    fi
fi

if [ -n "$SEED_BIN" ]; then
    echo "    using seed: $SEED_LABEL"
    if [ "$SEED_BIN" = "$REPO_ROOT/bin/bitmunk" ]; then
        cp "$SEED_BIN" "$BOOTSTRAP_DIR/bitmunk-seed"
        chmod 0755 "$BOOTSTRAP_DIR/bitmunk-seed"
        SEED_BIN="$BOOTSTRAP_DIR/bitmunk-seed"
    fi
fi

if [ "$NEED_PREBUILT" = "1" ]; then
    echo "==> [2/5] Copying prebuilt native Bitmunk runtime (MIN_RUNTIME_ABI_VERSION=${MIN_RUNTIME_ABI_VERSION})"
    RUNTIME_SRC=""
    if [ -n "$SEED_DIR" ] && dir_has_runtime_libs "$SEED_DIR"; then
        if [ -n "$SEED_VER" ] && semver_ge "$SEED_VER" "$MIN_RUNTIME_ABI_VERSION"; then
            RUNTIME_SRC="$SEED_DIR"
        fi
    fi
    if [ -z "$RUNTIME_SRC" ] && dir_has_runtime_libs "$HOME/.bitmunk"; then
        HOME_VER="$(extract_bin_version "$HOME/.bitmunk/bin/bitmunk")"
        if [ -n "$HOME_VER" ] && semver_ge "$HOME_VER" "$MIN_RUNTIME_ABI_VERSION"; then
            RUNTIME_SRC="$HOME/.bitmunk"
        fi
    fi
    if [ -z "$RUNTIME_SRC" ]; then
        if [ "$PREBUILT_RUNTIME" = "1" ]; then
            echo "error: no prebuilt runtime archives >= ${MIN_RUNTIME_ABI_VERSION} found in seed or \$HOME/.bitmunk" >&2
            echo "  Run 'sh scripts/install.sh' to install prebuilt archives or omit --prebuilt-runtime to build via Cargo." >&2
        else
            echo "error: 'cargo' was not found and no prebuilt runtime archives >= ${MIN_RUNTIME_ABI_VERSION} were found" >&2
            echo "  Install Rust/Cargo or run 'sh scripts/install.sh' to fetch prebuilt runtime archives." >&2
        fi
        exit 1
    fi
    copy_runtime_libs_from "$RUNTIME_SRC"
    echo "    runtime source: $RUNTIME_SRC/lib/"
else
    echo "==> [2/5] Building modular native Bitmunk runtime (core/runtime/)"
    cargo build --release --manifest-path "$REPO_ROOT/core/runtime/Cargo.toml"
    for f in libbitmunk_core.a libbitmunk_rt.a libbitmunk_ai.a; do
        if ! cmp -s "$REPO_ROOT/core/runtime/target/release/$f" "$REPO_ROOT/lib/$f"; then
            cp "$REPO_ROOT/core/runtime/target/release/$f" "$REPO_ROOT/lib/$f"
        fi
    done
fi

if [ "$USE_STAGE0" = "1" ]; then
    STAGE0_BIN="$REPO_ROOT/bin/bitmunk-stage0"
    STAGE0_SRC="$REPO_ROOT/core/stage0/bitmunk_stage0.c"
    NEED_STAGE0=0
    if [ "${FORCE_STAGE0_REBUILD:-0}" = "1" ] || [ ! -x "$STAGE0_BIN" ] || [ "$STAGE0_SRC" -nt "$STAGE0_BIN" ] || [ "$REPO_ROOT/lib/libbitmunk_core.a" -nt "$STAGE0_BIN" ]; then
        NEED_STAGE0=1
    else
        for hdr in "$REPO_ROOT"/core/include/*.h; do
            if [ "$hdr" -nt "$STAGE0_BIN" ]; then
                NEED_STAGE0=1
                break
            fi
        done
    fi
    if [ "$NEED_STAGE0" = "1" ]; then
        echo "==> Building Stage-0 fallback compiler from checked-in C11 snapshot (core/stage0/bitmunk_stage0.c)"
        "${CC:-clang}" -std=c11 -O2 \
            -Wno-unused-function -Wno-unused-parameter -Wno-unused-variable \
            -Wno-unused-label -Wno-unused-but-set-variable -Wno-parentheses-equality -Wno-return-type \
            -I "$REPO_ROOT/core/include" \
            "$STAGE0_SRC" \
            "$REPO_ROOT/lib/libbitmunk_core.a" \
            -lpthread -ldl -lm \
            -o "$STAGE0_BIN"
    else
        echo "==> Stage-0 fallback compiler is up to date (bin/bitmunk-stage0); skipping rebuild"
    fi
    SEED_BIN="$STAGE0_BIN"
    SEED_LABEL="core/stage0 fallback ($STAGE0_BIN)"
fi

echo "==> [3/5] Bootstrapping self-hosted Bitmunk compiler (core/compiler/: seed -> 1 -> 2 == 3)"
BITMUNK_HOME="$REPO_ROOT" "$SEED_BIN" build "$COMPILER_DIR" --skip-tests \
    -o "$BOOTSTRAP_DIR/bitmunk-stage1"

BITMUNK_HOME="$REPO_ROOT" "$BOOTSTRAP_DIR/bitmunk-stage1" build "$COMPILER_DIR" --skip-tests \
    -o "$BOOTSTRAP_DIR/bitmunk-stage2" \
    --emit-c "$BOOTSTRAP_DIR/stage2.c"

BITMUNK_HOME="$REPO_ROOT" "$BOOTSTRAP_DIR/bitmunk-stage2" build "$COMPILER_DIR" --skip-tests \
    -o "$BOOTSTRAP_DIR/bitmunk-stage3" \
    --emit-c "$BOOTSTRAP_DIR/stage3.c"

diff -u "$BOOTSTRAP_DIR/stage2.c" "$BOOTSTRAP_DIR/stage3.c"
echo "    fixed-point verified: stage2.c == stage3.c"

BAD_SYMS="$(nm "$BOOTSTRAP_DIR/bitmunk-stage2" | grep -Ec 'bm_ai_|bm_http_|bm_par_run|bm_race_run|reqwest|tokio' || true)"
if [ "$BAD_SYMS" != "0" ]; then
    echo "error: expected 0 AI/http/par/reqwest/tokio symbols in bitmunk-stage2, found $BAD_SYMS" >&2
    exit 1
fi
echo "    zero AI/http/par/reqwest/tokio symbols verified in bin/bitmunk"

echo "==> Running self-hosted inline tests (Stage 2)"
BITMUNK_HOME="$REPO_ROOT" "$BOOTSTRAP_DIR/bitmunk-stage2" test "$COMPILER_DIR"

cp "$BOOTSTRAP_DIR/bitmunk-stage2" "$REPO_ROOT/bin/bitmunk.tmp.$$"
mv "$REPO_ROOT/bin/bitmunk.tmp.$$" "$REPO_ROOT/bin/bitmunk"
rm -f "$REPO_ROOT/bin/acorn"

echo "==> [4/5] Building standalone Acorn package manager (core/acorn/)"
BITMUNK_HOME="$REPO_ROOT" "$REPO_ROOT/bin/bitmunk" build "$ACORN_DIR" \
    --release \
    -o "$REPO_ROOT/bin/acorn" \
    --emit-c "$BOOTSTRAP_DIR/acorn.c"

ACORN_BAD_SYMS="$(nm "$REPO_ROOT/bin/acorn" | grep -Ec 'bm_ai_|bm_http_|bm_par_run|bm_race_run|reqwest|tokio' || true)"
if [ "$ACORN_BAD_SYMS" != "0" ]; then
    echo "error: expected 0 AI/http/par/reqwest/tokio symbols in bin/acorn, found $ACORN_BAD_SYMS" >&2
    exit 1
fi
echo "    zero AI/http/par/reqwest/tokio symbols verified in bin/acorn"

echo "==> [5/5] Building standalone pure-Bitmunk certificate verifier (core/verifier/: dual-built by seed & self-hosted Bitmunk)"
BITMUNK_HOME="$REPO_ROOT" "$SEED_BIN" build "$VERIFIER_DIR" --skip-tests \
    -o "$BOOTSTRAP_DIR/bitmunk-core-s0"

BITMUNK_HOME="$REPO_ROOT" "$REPO_ROOT/bin/bitmunk" build "$VERIFIER_DIR" \
    --release \
    -o "$REPO_ROOT/bin/bitmunk-core.tmp.$$" \
    --emit-c "$BOOTSTRAP_DIR/bitmunk-core.c"
mv "$REPO_ROOT/bin/bitmunk-core.tmp.$$" "$REPO_ROOT/bin/bitmunk-core"

VERIF_BAD_SYMS="$(nm "$REPO_ROOT/bin/bitmunk-core" | grep -Ec 'bm_ai_|bm_http_|bm_par_run|bm_race_run|reqwest|tokio' || true)"
if [ "$VERIF_BAD_SYMS" != "0" ]; then
    echo "error: expected 0 AI/http/par/reqwest/tokio symbols in bin/bitmunk-core, found $VERIF_BAD_SYMS" >&2
    exit 1
fi
echo "    zero AI/http/par/reqwest/tokio symbols verified in bin/bitmunk-core"

BITMUNK_HOME="$REPO_ROOT" "$REPO_ROOT/bin/bitmunk" check "$VERIFIER_DIR" --json
BITMUNK_HOME="$REPO_ROOT" "$REPO_ROOT/bin/bitmunk" test "$VERIFIER_DIR" --json

echo ""
echo "Bootstrap complete:"
echo "  seed:                 $SEED_LABEL"
echo "  bin/bitmunk           (offline self-hosted Bitmunk compiler)"
echo "  bin/acorn             (standalone Acorn package manager & plugin host)"
echo "  bin/bitmunk-core      (standalone pure-Bitmunk .bmcert v1 verifier)"
echo "  lib/libbitmunk_core.a (slim core + OS + crypto runtime; zero net/tokio/AI)"
echo "  lib/libbitmunk_rt.a   (full native runtime: core + os + crypto + net)"
echo "  lib/libbitmunk_ai.a   (optional AI operator runtime)"
