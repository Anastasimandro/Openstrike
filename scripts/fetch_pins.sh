#!/usr/bin/env bash
# Fetches and verifies pinned external binaries for the OpenStrike Windows build.
# Reads ci/pins.env for URL and SHA-256 pairs.
# Copyright (c) 2026 OpenStrike Project
# fetch_pins.sh is part of OpenStrike.
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY OR FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <https://www.gnu.org/licenses/>.

set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PINS_FILE="$ROOT/ci/pins.env"
DEST_DIR="${1:-$ROOT/deps/windows}"

if [ ! -f "$PINS_FILE" ]; then
    echo "ERROR: pins.env not found at $PINS_FILE"
    exit 1
fi

mkdir -p "$DEST_DIR"

# Source the pins file to get VAR_NAME="URL SHA256" pairs
# shellcheck source=/dev/null
source "$PINS_FILE"

# Function to download and verify a file
# Usage: fetch_verify VAR_NAME DEST_PATH [EXTRACT_CMD]
# The EXTRACT_CMD receives the temp_file path as $1
fetch_verify() {
    local var_name="$1"
    local dest_path="$2"
    local extract_cmd="${3:-}"

    local value="${!var_name:-}"
    if [ -z "$value" ]; then
        echo "ERROR: $var_name not set in $PINS_FILE"
        return 1
    fi

    local url sha256
    url=$(echo "$value" | awk '{print $1}')
    sha256=$(echo "$value" | awk '{print $2}')

    if [ -z "$url" ] || [ -z "$sha256" ]; then
        echo "ERROR: $var_name malformed (expected 'URL SHA256')"
        return 1
    fi

    local filename
    filename=$(basename "$url")
    local temp_file
    temp_file=$(mktemp)

    echo "Fetching $var_name from $url"
    if ! curl -fsSL "$url" -o "$temp_file"; then
        echo "ERROR: Failed to download $url"
        rm -f "$temp_file"
        return 1
    fi

    echo "Verifying SHA-256..."
    local actual_sha256
    actual_sha256=$(sha256sum "$temp_file" | cut -d' ' -f1)

    if [ "$actual_sha256" != "$sha256" ]; then
        echo "ERROR: SHA-256 mismatch for $var_name"
        echo "  Expected: $sha256"
        echo "  Actual:   $actual_sha256"
        rm -f "$temp_file"
        return 1
    fi

    echo "Checksum OK: $actual_sha256"

    if [ -n "$extract_cmd" ]; then
        echo "Extracting to $dest_path..."
        mkdir -p "$dest_path"
        # Run extraction command with temp_file as $1
        eval "$extract_cmd" "$temp_file"
    else
        mkdir -p "$(dirname "$dest_path")"
        mv "$temp_file" "$dest_path"
        echo "Saved to $dest_path"
    fi

    return 0
}

# SDL2 (MinGW x86_64)
# We expect the archive to contain x86_64-w64-mingw32/{bin,lib,include,share}
fetch_verify "SDL2_MINGW_URL" "$DEST_DIR/SDL2" \
    'tar -xzf "$1" -C "$DEST_DIR/SDL2" --strip-components=1'

# SDL2_mixer (MinGW x86_64)
# Archive contains SDL2_mixer-<version>/x86_64-w64-mingw32/
fetch_verify "SDL2_MIXER_MINGW_URL" "$DEST_DIR/SDL2_mixer" \
    'tar -xzf "$1" -C "$DEST_DIR/SDL2_mixer" --strip-components=2 '\''*/x86_64-w64-mingw32/*'\'''

# SDL2_ttf (MinGW x86_64)
fetch_verify "SDL2_TTF_MINGW_URL" "$DEST_DIR/SDL2_ttf" \
    'tar -xzf "$1" -C "$DEST_DIR/SDL2_ttf" --strip-components=2 '\''*/x86_64-w64-mingw32/*'\'''

# libxmp.dll (MSYS2 package, .tar.zst)
# The package contains mingw64/bin/libxmp.dll
fetch_verify "LIBXMP_MINGW_URL" "$DEST_DIR/libxmp.dll" \
    'zstd -d -c "$1" | tar -x -C "$DEST_DIR" mingw64/bin/libxmp.dll && mv "$DEST_DIR/mingw64/bin/libxmp.dll" "$DEST_DIR/libxmp.dll" && rm -rf "$DEST_DIR/mingw64"'

echo "All pinned binaries fetched and verified successfully."
