#!/usr/bin/env bash
# Checks the optional local toolchain of OpenStrike. It never installs anything.
# Copyright (c) 2026 OpenStrike Project
# bootstrap.sh is part of OpenStrike.
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <https://www.gnu.org/licenses/>.
#
# Usage (from the repository root):
#   scripts/bootstrap.sh            report every required and optional tool
#   scripts/bootstrap.sh --checks   run the local equivalent of the CI gate
#   scripts/bootstrap.sh --help
#
# It only LOOKS: every missing item is printed with the command you may run
# yourself. No package manager is called, nothing is downloaded, `rustup` is
# never asked to install a toolchain.
#
# Exit status: 0 when nothing required is missing (with --checks: when the
# checks also passed), 1 otherwise.

set -uo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd -P)"
cd "$ROOT" || exit 1

REQUIRED_MISSING=0
WIN7_MISSING=0
OPTIONAL_MISSING=0
CHECKS_FAILED=0

pass() { printf '  ok    %s\n' "$1"; }
miss() {
    printf '  MISS  %s\n' "$1"
    if [ -n "${2:-}" ]; then printf '        %s\n' "$2"; fi
    REQUIRED_MISSING=$((REQUIRED_MISSING + 1))
}
need_win7() {
    printf '  todo  %s\n' "$1"
    if [ -n "${2:-}" ]; then printf '        %s\n' "$2"; fi
    WIN7_MISSING=$((WIN7_MISSING + 1))
}
warn() {
    printf '  warn  %s\n' "$1"
    if [ -n "${2:-}" ]; then printf '        %s\n' "$2"; fi
    OPTIONAL_MISSING=$((OPTIONAL_MISSING + 1))
}
section() { printf '\n%s\n' "$1"; }
has() { command -v "$1" >/dev/null 2>&1; }

case "$(uname -s)" in
    Linux) OS=linux ;;
    Darwin) OS=macos ;;
    MINGW* | MSYS* | CYGWIN*) OS=windows ;;
    *) OS=unknown ;;
esac

usage() {
    sed -n '18,25p' "$0" | sed 's/^# \{0,1\}//'
}

# ---------------------------------------------------------------------------
# --checks: the local equivalent of the CI jobs that fit on one machine
# ---------------------------------------------------------------------------
run_check() {
    local desc="$1"
    shift
    printf '\n== %s\n' "$desc"
    if "$@"; then
        printf '   ok\n'
    else
        printf '   FAILED: %s\n' "$desc"
        CHECKS_FAILED=$((CHECKS_FAILED + 1))
    fi
}

run_checks() {
    section "Local equivalent of the CI gate ($ROOT)"
    run_check "cargo fmt --all --check" cargo fmt --all --check
    run_check "cargo clippy --workspace --all-targets --locked -- -D warnings" \
        cargo clippy --workspace --all-targets --locked -- -D warnings
    if [ -n "${VCPKG_ROOT:-}" ]; then
        run_check "cargo test --workspace --locked --features openstrike/sdl2-vcpkg" \
            cargo test --workspace --locked --features openstrike/sdl2-vcpkg
    else
        run_check "cargo test --workspace --locked" cargo test --workspace --locked
    fi
    run_check "cargo test -p openstrike-core --locked --release --test no_alloc" \
        cargo test -p openstrike-core --locked --release --test no_alloc
    if has cargo-deny; then
        run_check "cargo deny check licenses" cargo deny check licenses
    else
        warn "cargo-deny not installed: the job 'deny' was not run" \
            "cargo install cargo-deny --version 0.14 --locked"
    fi
    if has bash; then
        run_check "bash scripts/check_version.sh" bash scripts/check_version.sh
    else
        warn "bash not installed: scripts/check_version.sh was not run" \
            "the version job needs bash (Git Bash on Windows)"
    fi

    printf '\n'
    if [ "$CHECKS_FAILED" -eq 0 ]; then
        printf 'bootstrap --checks: every check passed.\n'
    else
        printf 'bootstrap --checks: %s check(s) FAILED.\n' "$CHECKS_FAILED"
    fi
    printf 'Not covered here (each needs its own setup): the Windows 7 build, ASan,\n'
    printf 'gl-smoke under Xvfb + Mesa and the fuzz runs. See docs/BUILD.md section 6.\n'
    [ "$CHECKS_FAILED" -eq 0 ] && return 0
    return 1
}

# ---------------------------------------------------------------------------
# Argument handling
# ---------------------------------------------------------------------------
case "${1:-}" in
    --checks) run_checks; exit $? ;;
    --help | -h) usage; exit 0 ;;
    "") ;;
    *)
        printf 'bootstrap: unknown argument "%s" (try --help)\n' "$1" >&2
        exit 2
        ;;
esac

# ---------------------------------------------------------------------------
# Rust toolchain (required: this is what compiles the game)
# ---------------------------------------------------------------------------
section "Rust toolchain"
CHANNEL="$(sed -n 's/^channel[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p' rust-toolchain.toml 2>/dev/null | head -n 1)"
if [ -n "$CHANNEL" ]; then
    pass "pinned channel: $CHANNEL (rust-toolchain.toml)"
else
    miss "rust-toolchain.toml is missing or has no channel" \
        "run this script from the repository root"
fi

if has rustup; then
    pass "rustup: $(command -v rustup)"
    if [ -n "$CHANNEL" ]; then
        if rustup toolchain list 2>/dev/null | grep -q -- "$CHANNEL"; then
            pass "toolchain $CHANNEL is installed"
            INSTALLED="$(rustup component list --installed --toolchain "$CHANNEL" 2>/dev/null || true)"
            for component in rust-src clippy rustfmt miri; do
                if printf '%s\n' "$INSTALLED" | grep -Eq "^${component}(-|$)"; then
                    pass "component $component"
                else
                    miss "component $component is missing" \
                        "rustup component add $component --toolchain $CHANNEL"
                fi
            done
        else
            miss "toolchain $CHANNEL is not installed" \
                "rustup toolchain install $CHANNEL   (the first cargo command does it too)"
        fi
    fi
else
    miss "rustup not found" "install rustup from https://rustup.rs, then re-run this script"
fi

if has cargo; then
    pass "cargo: $(command -v cargo)"
else
    miss "cargo not found" "cargo ships with rustup; make sure ~/.cargo/bin is on PATH"
fi

# ---------------------------------------------------------------------------
# SDL2 and OpenGL development files
# ---------------------------------------------------------------------------
section "SDL2 and OpenGL development files"
if [ "$OS" = windows ]; then
    if [ -d "deps/windows/SDL2/x86_64-w64-mingw32/lib" ] &&
        [ -d "deps/windows/SDL2_mixer/lib" ] &&
        [ -d "deps/windows/SDL2_ttf/lib" ]; then
        pass "pinned MinGW SDL2 / SDL2_mixer / SDL2_ttf in deps/windows (for cargo win7)"
    else
        need_win7 "deps/windows has no SDL2 libraries" \
            "bash scripts/fetch_pins.sh   (pinned downloads, SHA-256 verified)"
    fi
    if [ -n "${VCPKG_ROOT:-}" ] && [ -d "$VCPKG_ROOT/installed/x64-windows/include/SDL2" ]; then
        pass "vcpkg SDL2 in $VCPKG_ROOT (for the MSVC build)"
    else
        warn "vcpkg SDL2 not found (VCPKG_ROOT unset or the triplet is not installed)" \
            "vcpkg install sdl2:x64-windows sdl2-mixer:x64-windows sdl2-ttf:x64-windows; then set VCPKG_ROOT and VCPKGRS_DYNAMIC=1"
    fi
else
    if has pkg-config; then
        for pkg in sdl2 SDL2_mixer SDL2_ttf gl; do
            if pkg-config --exists "$pkg" 2>/dev/null; then
                pass "pkg-config $pkg $(pkg-config --modversion "$pkg" 2>/dev/null)"
            else
                miss "pkg-config cannot find $pkg" \
                    "sudo apt-get install -y libsdl2-dev libsdl2-mixer-dev libsdl2-ttf-dev libgl-dev pkg-config"
            fi
        done
    else
        miss "pkg-config not found" \
            "sudo apt-get install -y pkg-config libsdl2-dev libsdl2-mixer-dev libsdl2-ttf-dev libgl-dev"
    fi
fi

# ---------------------------------------------------------------------------
# Windows 7 cross build (only needed for `cargo win7`)
# ---------------------------------------------------------------------------
section "Windows 7 cross build (only needed for 'cargo win7')"
for tool in x86_64-w64-mingw32-gcc x86_64-w64-mingw32-objdump zstd; do
    if has "$tool"; then
        pass "$tool: $(command -v "$tool")"
    else
        need_win7 "$tool not found" \
            "sudo apt-get install -y gcc-mingw-w64-x86-64-posix binutils-mingw-w64-x86-64 zstd"
    fi
done

# ---------------------------------------------------------------------------
# Optional tools of individual CI jobs
# ---------------------------------------------------------------------------
section "Optional tools (they only back individual CI jobs)"
if has cargo-deny; then
    pass "cargo-deny: $(command -v cargo-deny)"
else
    warn "cargo-deny not installed: the job 'deny' cannot be reproduced" \
        "cargo install cargo-deny --version 0.14 --locked"
fi
if has cargo-fuzz; then
    pass "cargo-fuzz: $(command -v cargo-fuzz)"
else
    warn "cargo-fuzz not installed: the job 'fuzz-smoke' cannot be reproduced" \
        "cargo install cargo-fuzz --locked"
fi
if has bash; then
    pass "bash: $(command -v bash)"
else
    warn "bash not found: scripts/check_version.sh and fetch_pins.sh are bash" \
        "Git Bash on Windows provides it"
fi

# ---------------------------------------------------------------------------
# Repository bookkeeping (cheap and read-only)
# ---------------------------------------------------------------------------
section "Version consistency"
if has bash && [ -f scripts/check_version.sh ]; then
    if OUT="$(bash scripts/check_version.sh 2>&1)"; then
        pass "$OUT"
    else
        miss "scripts/check_version.sh failed" \
            "fix VERSION, CHANGELOG.md, Cargo.toml and GUIDE_VERSION together (10_VERSIONES.md section 7): $OUT"
    fi
else
    warn "scripts/check_version.sh not run" "it needs bash"
fi

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------
printf '\n'
if [ "$REQUIRED_MISSING" -eq 0 ]; then
    printf 'bootstrap: the local build and test toolchain is complete.\n'
else
    printf 'bootstrap: %s required item(s) missing. Nothing was installed.\n' "$REQUIRED_MISSING"
fi
if [ "$WIN7_MISSING" -gt 0 ]; then
    printf 'bootstrap: %s item(s) of the Windows 7 build missing (only for cargo win7).\n' "$WIN7_MISSING"
fi
if [ "$OPTIONAL_MISSING" -gt 0 ]; then
    printf 'bootstrap: %s optional tool(s) missing (single CI jobs only).\n' "$OPTIONAL_MISSING"
fi
printf 'bootstrap: run scripts/bootstrap.sh --checks for the local equivalent of CI.\n'

[ "$REQUIRED_MISSING" -eq 0 ] && exit 0
exit 1
