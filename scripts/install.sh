#!/bin/sh
set -eu

# Install prebuilt Bitmunk compiler (`bitmunk`) and Acorn package manager (`acorn`)
# from GitHub Releases without requiring a Rust toolchain.
#
# Usage:
#   curl -fsSL https://github.com/bitmunk-ai/bitmunk/releases/latest/download/install.sh | sh
#
# Options (via environment variables or flags):
#   BITMUNK_VERSION     Release tag to install (default: latest, e.g. v0.6.7)
#   BITMUNK_INSTALL_DIR Installation root (default: $HOME/.bitmunk)
#   BITMUNK_REPO        GitHub repository (default: bitmunk-ai/bitmunk)
#   --check             Check if an update is available (exit 0 up-to-date, 10 update available)
#   --force             Re-download and reinstall even if already at target version
#   --quiet             Suppress informational stdout messages (errors still go to stderr)

REPO="${BITMUNK_REPO:-bitmunk-ai/bitmunk}"
VERSION="${BITMUNK_VERSION:-latest}"
INSTALL_DIR="${BITMUNK_INSTALL_DIR:-$HOME/.bitmunk}"
CHECK_ONLY=0
FORCE=0
QUIET=0

while [ "$#" -gt 0 ]; do
    case "$1" in
        --version)
            VERSION="${2:?missing value for --version}"
            shift 2
            ;;
        --dir|--prefix)
            INSTALL_DIR="${2:?missing value for $1}"
            shift 2
            ;;
        --repo)
            REPO="${2:?missing value for --repo}"
            shift 2
            ;;
        --check)
            CHECK_ONLY=1
            shift
            ;;
        --force)
            FORCE=1
            shift
            ;;
        --quiet)
            QUIET=1
            shift
            ;;
        -h|--help)
            cat <<'EOF'
Install or update prebuilt Bitmunk compiler (`bitmunk`) and Acorn package manager
(`acorn`) from GitHub Releases without requiring a Rust toolchain.

Usage:
  curl -fsSL https://github.com/bitmunk-ai/bitmunk/releases/latest/download/install.sh | sh

Options (via environment variables or flags):
  BITMUNK_VERSION / --version <tag>   Release tag to install (default: latest, e.g. v0.6.7)
  BITMUNK_INSTALL_DIR / --dir <path>  Installation root (default: $HOME/.bitmunk)
  BITMUNK_REPO / --repo <owner/repo>  GitHub repository (default: bitmunk-ai/bitmunk)
  --check                             Check for updates without downloading (exit 0 current, 10 update available)
  --force                             Re-download and reinstall even if already at target version
  --quiet                             Suppress informational stdout messages
EOF
            exit 0
            ;;
        *)
            echo "error: unknown option: $1" >&2
            exit 1
            ;;
    esac
done

info() {
    if [ "$QUIET" != "1" ]; then
        printf '%s\n' "$*"
    fi
}

need_cmd() {
    if ! command -v "$1" >/dev/null 2>&1; then
        echo "error: required command '$1' was not found" >&2
        exit 1
    fi
}

write_update_stamp() {
    STAMP_DIR="${ACORN_HOME:-$HOME/.acorn}"
    mkdir -p "$STAMP_DIR"
    date +%s > "${STAMP_DIR}/toolchain_update_check.txt.tmp.$$"
    mv "${STAMP_DIR}/toolchain_update_check.txt.tmp.$$" "${STAMP_DIR}/toolchain_update_check.txt"
}

installed_semver() {
    if [ ! -x "${INSTALL_DIR}/bin/bitmunk" ]; then
        return 0
    fi
    INSTALLED_LINE="$(BITMUNK_NO_AUTO_UPDATE=1 "${INSTALL_DIR}/bin/bitmunk" --version 2>/dev/null || true)"
    INSTALLED_TOK="$(printf '%s\n' "$INSTALLED_LINE" | awk 'NR==1 { print $2 }')"
    printf '%s' "${INSTALLED_TOK#v}"
}

need_cmd curl
need_cmd awk

resolve_latest_version() {
    CAND="$(curl -fsSL --max-time 10 "https://github.com/${REPO}/releases/latest/download/VERSION" 2>/dev/null | tr -d '[:space:]' || true)"
    case "$CAND" in
        v[0-9]*)
            printf '%s' "$CAND"
            return 0
            ;;
    esac
    CAND="$(curl -fsSL --max-time 10 "https://github.com/${REPO}/releases/latest/download/SHA256SUMS.txt" 2>/dev/null | awk '{ name=$2; sub(/^\*/, "", name); if (match(name, /^bitmunk-v[0-9][^-]*/)) { print substr(name, 9, RLENGTH - 8); exit } }' || true)"
    case "$CAND" in
        v[0-9]*)
            printf '%s' "$CAND"
            return 0
            ;;
    esac
    LATEST_URL="$(curl -fsSLI --max-time 10 -o /dev/null -w '%{url_effective}' "https://github.com/${REPO}/releases/latest" 2>/dev/null || true)"
    CAND="${LATEST_URL##*/}"
    case "$CAND" in
        v[0-9]*)
            printf '%s' "$CAND"
            return 0
            ;;
    esac
    return 1
}

if [ "$VERSION" = "latest" ]; then
    VERSION="$(resolve_latest_version || true)"
    if [ -z "$VERSION" ] || [ "$VERSION" = "releases" ] || [ "$VERSION" = "latest" ]; then
        echo "error: could not resolve latest release tag for ${REPO}; specify BITMUNK_VERSION (e.g. v0.6.7)" >&2
        exit 1
    fi
fi

TARGET_SEMVER="${VERSION#v}"
INSTALLED_SEMVER="$(installed_semver)"

if [ "$CHECK_ONLY" = "1" ]; then
    if [ -n "$INSTALLED_SEMVER" ] && [ "$INSTALLED_SEMVER" = "$TARGET_SEMVER" ]; then
        info "Bitmunk ${VERSION} is already up to date (${INSTALL_DIR})"
        exit 0
    fi
    if [ -n "$INSTALLED_SEMVER" ]; then
        info "Update available: Bitmunk v${INSTALLED_SEMVER} -> ${VERSION} (${INSTALL_DIR})"
    else
        info "Bitmunk is not installed at ${INSTALL_DIR}; target release is ${VERSION}"
    fi
    exit 10
fi

if [ "$FORCE" != "1" ] && [ -x "${INSTALL_DIR}/bin/bitmunk" ]; then
    if [ "$INSTALLED_SEMVER" = "$TARGET_SEMVER" ]; then
        info "Bitmunk ${VERSION} is already up to date (${INSTALL_DIR})"
        write_update_stamp
        exit 0
    fi
    if [ -n "$INSTALLED_SEMVER" ]; then
        info "Updating Bitmunk v${INSTALLED_SEMVER} -> ${VERSION}..."
    fi
fi

need_cmd tar
need_cmd uname

OS="$(uname -s)"
ARCH="$(uname -m)"

case "$OS" in
    Linux)
        case "$ARCH" in
            x86_64|amd64) TARGET="x86_64-unknown-linux-gnu" ;;
            aarch64|arm64) TARGET="aarch64-unknown-linux-gnu" ;;
            *)
                echo "error: unsupported Linux architecture: $ARCH" >&2
                exit 1
                ;;
        esac
        ;;
    Darwin)
        case "$ARCH" in
            arm64|aarch64) TARGET="aarch64-apple-darwin" ;;
            x86_64) TARGET="x86_64-apple-darwin" ;;
            *)
                echo "error: unsupported macOS architecture: $ARCH" >&2
                exit 1
                ;;
        esac
        ;;
    *)
        echo "error: unsupported operating system: $OS" >&2
        exit 1
        ;;
esac

ARCHIVE="bitmunk-${VERSION}-${TARGET}.tar.gz"
BASE_URL="https://github.com/${REPO}/releases/download/${VERSION}"
ARCHIVE_URL="${BASE_URL}/${ARCHIVE}"
CHECKSUMS_URL="${BASE_URL}/SHA256SUMS.txt"

TMP_DIR="$(mktemp -d)"
STAGE_DIR=""
cleanup() {
    rm -rf "$TMP_DIR"
    if [ -n "$STAGE_DIR" ]; then
        rm -rf "$STAGE_DIR"
    fi
}
trap cleanup EXIT INT TERM

info "Downloading Bitmunk ${VERSION} (${TARGET})..."
curl -fsSL "$ARCHIVE_URL" -o "${TMP_DIR}/${ARCHIVE}"

if curl -fsSL "$CHECKSUMS_URL" -o "${TMP_DIR}/SHA256SUMS.txt" 2>/dev/null; then
    EXPECTED="$(awk -v file="$ARCHIVE" '{ name=$2; sub(/^\*/, "", name); if (name == file) { print $1; exit } }' "${TMP_DIR}/SHA256SUMS.txt")"
    if [ -n "$EXPECTED" ]; then
        if command -v sha256sum >/dev/null 2>&1; then
            ACTUAL="$(sha256sum "${TMP_DIR}/${ARCHIVE}" | awk '{ print $1 }')"
        elif command -v shasum >/dev/null 2>&1; then
            ACTUAL="$(shasum -a 256 "${TMP_DIR}/${ARCHIVE}" | awk '{ print $1 }')"
        else
            echo "error: neither 'sha256sum' nor 'shasum' is available to verify ${ARCHIVE}" >&2
            exit 1
        fi
        if [ "$ACTUAL" != "$EXPECTED" ]; then
            echo "error: SHA-256 mismatch for ${ARCHIVE}" >&2
            echo "  expected: ${EXPECTED}" >&2
            echo "  actual:   ${ACTUAL}" >&2
            exit 1
        fi
        info "Verified SHA-256 checksum."
    fi
fi

tar -xzf "${TMP_DIR}/${ARCHIVE}" -C "$TMP_DIR"
EXTRACTED="${TMP_DIR}/bitmunk-${VERSION}-${TARGET}"

mkdir -p "${INSTALL_DIR}"
STAGE_DIR="${INSTALL_DIR}/.stage.$$"
rm -rf "$STAGE_DIR"
mkdir -p "$STAGE_DIR"

cp -PR "${EXTRACTED}/bin" "${STAGE_DIR}/bin"
cp -R "${EXTRACTED}/lib" "${STAGE_DIR}/lib"
cp -R "${EXTRACTED}/include" "${STAGE_DIR}/include"

chmod 0755 "${STAGE_DIR}/bin/bitmunk"
if [ -f "${STAGE_DIR}/bin/acorn" ] && [ ! -L "${STAGE_DIR}/bin/acorn" ]; then
    chmod 0755 "${STAGE_DIR}/bin/acorn"
fi
if [ -f "${STAGE_DIR}/bin/bitmunk-core" ]; then
    chmod 0755 "${STAGE_DIR}/bin/bitmunk-core"
fi
if [ -f "${STAGE_DIR}/bin/bmdock" ]; then
    chmod 0755 "${STAGE_DIR}/bin/bmdock"
fi

for d in bin lib include; do
    OLD_DIR="${INSTALL_DIR}/${d}.old.$$"
    rm -rf "$OLD_DIR"
    if [ -e "${INSTALL_DIR}/${d}" ] || [ -L "${INSTALL_DIR}/${d}" ]; then
        mv "${INSTALL_DIR}/${d}" "$OLD_DIR"
    fi
    if ! mv "${STAGE_DIR}/${d}" "${INSTALL_DIR}/${d}"; then
        if [ -e "$OLD_DIR" ] || [ -L "$OLD_DIR" ]; then
            mv "$OLD_DIR" "${INSTALL_DIR}/${d}"
        fi
        echo "error: failed to install ${INSTALL_DIR}/${d}" >&2
        exit 1
    fi
    rm -rf "$OLD_DIR"
done

rm -rf "$STAGE_DIR"
STAGE_DIR=""

if [ -f "${EXTRACTED}/README.md" ]; then
    cp "${EXTRACTED}/README.md" "${INSTALL_DIR}/README.md.tmp.$$"
    mv "${INSTALL_DIR}/README.md.tmp.$$" "${INSTALL_DIR}/README.md"
fi

write_update_stamp

if [ "$QUIET" != "1" ]; then
    echo ""
    echo "Installed Bitmunk ${VERSION} to ${INSTALL_DIR}"
    echo "  bitmunk:  ${INSTALL_DIR}/bin/bitmunk (offline self-hosted)"
    echo "  acorn:    ${INSTALL_DIR}/bin/acorn (standalone package manager)"
    if [ -f "${INSTALL_DIR}/bin/bitmunk-core" ]; then
        echo "  verifier: ${INSTALL_DIR}/bin/bitmunk-core (pure-Bitmunk proof checker)"
    fi
    if [ -f "${INSTALL_DIR}/bin/bmdock" ]; then
        echo "  bmdock:   ${INSTALL_DIR}/bin/bmdock"
    fi

    case ":${PATH}:" in
        *":${INSTALL_DIR}/bin:"*) ;;
        *)
            echo ""
            echo "Add Bitmunk to your PATH:"
            echo "  export PATH=\"${INSTALL_DIR}/bin:\$PATH\""
            ;;
    esac

    if ! command -v clang >/dev/null 2>&1; then
        echo ""
        echo "Note: 'clang' was not found in PATH. Bitmunk requires clang to link native binaries:"
        if [ "$OS" = "Darwin" ]; then
            echo "  xcode-select --install"
        else
            echo "  sudo apt-get install clang   # Debian / Ubuntu"
        fi
    fi
fi
