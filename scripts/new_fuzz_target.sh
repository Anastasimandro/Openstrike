#!/usr/bin/env bash
# Copyright (c) 2026 OpenStrike Project
# new_fuzz_target.sh is part of OpenStrike.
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
# Creates a cargo-fuzz target for a new decoder or parser (task I-1).
# Every new decoder adds its target in its own task (04_REFERENCIA_C99.md §12):
#
#   scripts/new_fuzz_target.sh fuzz_decode_input "the input packet decoder"
#
# The scheduled workflow (.github/workflows/fuzz.yml) discovers
# fuzz/fuzz_targets/*.rs by itself, so nothing else needs editing for the long
# runs; the 60 s smoke run of ci.yml is still per target.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"

if [ "$#" -lt 1 ]; then
  echo "usage: scripts/new_fuzz_target.sh <fuzz_target_name> [what it fuzzes]" >&2
  exit 2
fi

NAME="$1"
DESCRIPTION="${2:-the decoder this target covers}"

case "$NAME" in
  fuzz_[a-z0-9_]*) ;;
  *)
    echo "error: the name must match ^fuzz_[a-z0-9_]+$ (got '$NAME')" >&2
    exit 1
    ;;
esac

TARGET="$ROOT/fuzz/fuzz_targets/$NAME.rs"
CORPUS="$ROOT/fuzz/corpus/$NAME"

if [ -e "$TARGET" ]; then
  echo "error: $TARGET already exists" >&2
  exit 1
fi

mkdir -p "$CORPUS"
: > "$CORPUS/.gitkeep"

cat > "$TARGET" <<RS
// Copyright (c) 2026 OpenStrike Project
// $NAME.rs is part of OpenStrike.
//
// This program is free software: you can redistribute it and/or modify
// it under the terms of the GNU General Public License as published by
// the Free Software Foundation, either version 3 of the License, or
// (at your option) any later version.
//
// This program is distributed in the hope that it will be useful,
// but WITHOUT ANY WARRANTY; without even the implied warranty of
// MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
// GNU General Public License for more details.
//
// You should have received a copy of the GNU General Public License
// along with this program.  If not, see <https://www.gnu.org/licenses/>.

//! Fuzz target: $DESCRIPTION.
//!
//! Arbitrary bytes must always produce \`Ok\` or \`Err\`, never a panic
//! (\`04_REFERENCIA_C99.md\` §10).

#![no_main]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|data: &[u8]| {
    // TODO: call the decoder with \`data\` and drop the result.
    let _ = data;
});
RS

if ! grep -q "^name = \"$NAME\"" "$ROOT/fuzz/Cargo.toml"; then
  cat >> "$ROOT/fuzz/Cargo.toml" <<TOML

[[bin]]
name = "$NAME"
path = "fuzz_targets/$NAME.rs"
test = false
doc = false
bench = false
TOML
fi

cat <<INFO
created $TARGET
corpus   $CORPUS
next:
  1. call the decoder from the fuzz_target! body
  2. add one valid and one truncated seed to $CORPUS (keep them small)
  3. add the 60 s run to the fuzz-smoke job of .github/workflows/ci.yml
the weekly fuzz.yml picks the new target up with no further edit.
INFO
