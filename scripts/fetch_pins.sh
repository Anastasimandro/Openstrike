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
# Usage: fetch_verify VAR_NAME DEST_PATH EXTRACT_FUNCTION_NAME [IS_FILE]
# The EXTRACT_FUNCTION_NAME is a function that takes the temp_file as $1
# IS_FILE: if "true", dest_path is a file path; if "false" or empty, dest_path is a directory
fetch_verify() {
    local var_name="$1"
    local dest_path="$2"
    local extract_func="${3:-}"
    local is_file="${4:-}"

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

    if [ -n "$extract_func" ]; then
        echo "Extracting to $dest_path..."
        if [ "$is_file" = "true" ]; then
            # dest_path is a file, create parent directory only
            mkdir -p "$(dirname "$dest_path")"
        else
            # dest_path is a directory
            mkdir -p "$dest_path"
        fi
        # Call the extraction function with temp_file as $1
        "$extract_func" "$temp_file" "$dest_path" "$DEST_DIR"
    else
        mkdir -p "$(dirname "$dest_path")"
        mv "$temp_file" "$dest_path"
        echo "Saved to $dest_path"
    fi

    return 0
}

# Extraction functions
extract_sdl2() {
    local temp_file="$1"
    local dest_path="$2"
    local root_dir="$3"
    # SDL2 archive: SDL2-2.28.5/x86_64-w64-mingw32/{bin,lib,include,share}
    tar -xzf "$temp_file" -C "$dest_path" --strip-components=1
    echo "SDL2 extraction complete, listing contents:"
    ls -la "$dest_path/" || true
}

extract_sdl2_mixer() {
    local temp_file="$1"
    local dest_path="$2"
    local root_dir="$3"
    # SDL2_mixer archive: SDL2_mixer-2.8.0/x86_64-w64-mingw32/{bin,lib,include,share}
    # Extract to a temp location first, then move
    local tmp_extract
    tmp_extract=$(mktemp -d)
    tar -xzf "$temp_file" -C "$tmp_extract"
    echo "SDL2_mixer archive contents:"
    find "$tmp_extract" -type f | head -30 || true
    # Find the x86_64-w64-mingw32 directory and move its contents
    local mingw_dir
    mingw_dir=$(find "$tmp_extract" -type d -name "x86_64-w64-mingw32" | head -1)
    if [ -n "$mingw_dir" ] && [ -d "$mingw_dir" ]; then
        echo "Found mingw dir: $mingw_dir"
        cp -r "$mingw_dir"/* "$dest_path/"
    else
        echo "ERROR: x86_64-w64-mingw32 directory not found in SDL2_mixer archive"
        rm -rf "$tmp_extract"
        return 1
    fi
    rm -rf "$tmp_extract"
    echo "SDL2_mixer extraction complete, listing contents:"
    ls -la "$dest_path/" || true
}

extract_sdl2_ttf() {
    local temp_file="$1"
    local dest_path="$2"
    local root_dir="$3"
    # SDL2_ttf archive: SDL2_ttf-2.22.0/x86_64-w64-mingw32/{bin,lib,include,share}
    local tmp_extract
    tmp_extract=$(mktemp -d)
    tar -xzf "$temp_file" -C "$tmp_extract"
    echo "SDL2_ttf archive contents:"
    find "$tmp_extract" -type f | head -30 || true
    # Find the x86_64-w64-mingw32 directory and move its contents
    local mingw_dir
    mingw_dir=$(find "$tmp_extract" -type d -name "x86_64-w64-mingw32" | head -1)
    if [ -n "$mingw_dir" ] && [ -d "$mingw_dir" ]; then
        echo "Found mingw dir: $mingw_dir"
        cp -r "$mingw_dir"/* "$dest_path/"
    else
        echo "ERROR: x86_64-w64-mingw32 directory not found in SDL2_ttf archive"
        rm -rf "$tmp_extract"
        return 1
    fi
    rm -rf "$tmp_extract"
    echo "SDL2_ttf extraction complete, listing contents:"
    ls -la "$dest_path/" || true
}

extract_libxmp() {
    local temp_file="$1"
    local dest_path="$2"
    local root_dir="$3"
    # MSYS2 package: mingw64/bin/libxmp.dll
    local dest_dir
    dest_dir=$(dirname "$dest_path")
    local tmp_extract
    tmp_extract=$(mktemp -d)
    zstd -d -c "$temp_file" | tar -x -C "$tmp_extract"
    echo "libxmp package contents:"
    find "$tmp_extract" -type f | head -30 || true
    if [ -f "$tmp_extract/mingw64/bin/libxmp.dll" ]; then
        cp "$tmp_extract/mingw64/bin/libxmp.dll" "$dest_path"
    else
        echo "ERROR: libxmp.dll not found in package"
        rm -rf "$tmp_extract"
        return 1
    fi
    rm -rf "$tmp_extract"
    echo "libxmp.dll extraction complete"
}

# SDL2 (MinGW x86_64)
# We expect the archive to contain x86_64-w64-mingw32/{bin,lib,include,share}
fetch_verify "SDL2_MINGW_URL" "$DEST_DIR/SDL2" extract_sdl2

# SDL2_mixer (MinGW x86_64)
# Archive contains SDL2_mixer-<version>/x86_64-w64-mingw32/
fetch_verify "SDL2_MIXER_MINGW_URL" "$DEST_DIR/SDL2_mixer" extract_sdl2_mixer

# SDL2_ttf (MinGW x86_64)
fetch_verify "SDL2_TTF_MINGW_URL" "$DEST_DIR/SDL2_ttf" extract_sdl2_ttf

# libxmp.dll (MSYS2 package, .tar.zst)
# The package contains mingw64/bin/libxmp.dll
fetch_verify "LIBXMP_MINGW_URL" "$DEST_DIR/libxmp.dll" extract_libxmp true

echo "All pinned binaries fetched and verified successfully."
