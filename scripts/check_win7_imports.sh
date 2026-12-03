#!/usr/bin/env bash
# Windows 7 import table gate for OpenStrike
# Checks that the built binaries do not import Windows 8+/10+ APIs.
# Runs in CI after the win7 build.
# Copyright (c) 2026 OpenStrike Project
# check_win7_imports.sh is part of OpenStrike.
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

# Denylist of Windows 8/10+ only APIs (symbol names)
# Extend this list in the same commit if a new offending import is found.
DENYLIST=(
    "ProcessPrng"
    "GetSystemTimePreciseAsFileTime"
    "WaitOnAddress"
    "WakeByAddressSingle"
    "WakeByAddressAll"
    "SetThreadDescription"
    "CreateFile2"
    "GetOverlappedResultEx"
    "InitializeCriticalSectionEx"
    "CreateThreadpoolTimer"
    "SetThreadpoolTimer"
    "WaitForThreadpoolTimerCallbacks"
    "CloseThreadpoolTimer"
    "CreateThreadpoolWait"
    "SetThreadpoolWait"
    "CloseThreadpoolWait"
    "CreateThreadpoolWork"
    "SubmitThreadpoolWork"
    "CloseThreadpoolWork"
    "CreateThreadpoolIo"
    "StartThreadpoolIo"
    "CancelThreadpoolIo"
    "CloseThreadpoolIo"
    "GetTickCount64"
    "GetSystemTimePreciseAsFileTime"
    "InitializeConditionVariable"
    "SleepConditionVariableCS"
    "WakeConditionVariable"
    "WakeAllConditionVariable"
    "InitializeSRWLock"
    "AcquireSRWLockExclusive"
    "ReleaseSRWLockExclusive"
    "AcquireSRWLockShared"
    "ReleaseSRWLockShared"
)

# Denylist of DLLs that indicate Windows 8+ dependency
# api-ms-win-crt-*.dll and ucrtbase.dll require the Universal CRT update on Windows 7.
# If these appear, we fail unless a documented exception exists.
UCRT_DLLS=(
    "api-ms-win-crt-runtime-l1-1-0.dll"
    "api-ms-win-crt-heap-l1-1-0.dll"
    "api-ms-win-crt-stdio-l1-1-0.dll"
    "api-ms-win-crt-string-l1-1-0.dll"
    "api-ms-win-crt-math-l1-1-0.dll"
    "api-ms-win-crt-time-l1-1-0.dll"
    "api-ms-win-crt-convert-l1-1-0.dll"
    "api-ms-win-crt-locale-l1-1-0.dll"
    "api-ms-win-crt-filesystem-l1-1-0.dll"
    "api-ms-win-crt-environment-l1-1-0.dll"
    "api-ms-win-crt-utility-l1-1-0.dll"
    "ucrtbase.dll"
)

OBJDUMP="${OBJDUMP:-x86_64-w64-mingw32-objdump}"
ARTIFACT_DIR="${1:-}"

if [ -z "$ARTIFACT_DIR" ]; then
    echo "Usage: $0 <artifact-directory>"
    echo "  artifact-directory must contain openstrike.exe and the shipped DLLs"
    exit 1
fi

if [ ! -d "$ARTIFACT_DIR" ]; then
    echo "ERROR: Artifact directory '$ARTIFACT_DIR' does not exist"
    exit 1
fi

if ! command -v "$OBJDUMP" >/dev/null 2>&1; then
    echo "ERROR: $OBJDUMP not found in PATH"
    exit 1
fi

FAILED=0
ALL_IMPORTS=""

echo "=== Windows 7 Import Table Gate ==="
echo "Checking binaries in: $ARTIFACT_DIR"
echo "Using objdump: $OBJDUMP"
echo

# Find all .exe and .dll files in the artifact directory
mapfile -t BINARIES < <(find "$ARTIFACT_DIR" -maxdepth 1 -type f \( -name "*.exe" -o -name "*.dll" \) | sort)

if [ ${#BINARIES[@]} -eq 0 ]; then
    echo "ERROR: No .exe or .dll files found in $ARTIFACT_DIR"
    exit 1
fi

echo "Found ${#BINARIES[@]} binaries to check"
for BIN in "${BINARIES[@]}"; do
    BASENAME=$(basename "$BIN")
    echo "--- Checking $BASENAME ---"

    # Get full objdump output for debugging
    OBJDUMP_OUT=$("$OBJDUMP" -p "$BIN" 2>&1)
    OBJDUMP_EXIT=$?
    if [ $OBJDUMP_EXIT -ne 0 ]; then
        echo "  WARNING: objdump exited with code $OBJDUMP_EXIT"
        echo "  objdump output:"
        echo "$OBJDUMP_OUT" | sed 's/^/    /'
    fi

    # Extract DLL names - objdump -p format: "DLL Name: kernel32.dll"
    DLL_NAMES=$(echo "$OBJDUMP_OUT" | grep "DLL Name:" | sed 's/.*DLL Name: *//' || true)
    echo "Imported DLLs:"
    if [ -n "$DLL_NAMES" ]; then
        echo "$DLL_NAMES" | sed 's/^/  /'
    else
        echo "  (none found)"
    fi

    # Check for UCRT DLLs
    echo "  Checking for UCRT DLLs..."
    UCRT_COUNT=0
    while IFS= read -r dll; do
        if [ -n "$dll" ]; then
            UCRT_COUNT=$((UCRT_COUNT + 1))
            for ucrt in "${UCRT_DLLS[@]}"; do
                if [ "$dll" = "$ucrt" ]; then
                    echo "  FAIL: UCRT DLL '$dll' imported (requires Windows 7 Universal CRT update)"
                    FAILED=1
                fi
            done
        fi
    done <<< "$DLL_NAMES"
    echo "  UCRT check complete, checked $UCRT_COUNT DLLs"

    # Check for denylisted symbols
    echo "  Checking for denylisted symbols..."
    # objdump -p lists imported symbols under each DLL section
    # Format: [ordinal] name
    # Use || true to prevent set -e from exiting when grep finds no matches
    SYMBOLS=$(echo "$OBJDUMP_OUT" | grep -E "^\s+\[\s*[0-9]+\]\s+" | sed 's/^\s*\[\s*[0-9]\+\]\s*//' | awk '{print $1}' || true)
    SYMBOL_COUNT=0
    for sym in $SYMBOLS; do
        SYMBOL_COUNT=$((SYMBOL_COUNT + 1))
        for denied in "${DENYLIST[@]}"; do
            if [ "$sym" = "$denied" ]; then
                echo "  FAIL: Denied symbol '$sym' imported by $BASENAME"
                FAILED=1
            fi
        done
    done
    echo "  Symbol check complete, checked $SYMBOL_COUNT symbols"

    # Collect all imports for summary
    ALL_IMPORTS="$ALL_IMPORTS$BASENAME:\n$OBJDUMP_OUT\n\n"
done

echo
echo "=== Summary ==="
if [ $FAILED -eq 1 ]; then
    echo "FAIL: Import table gate failed. See details above."
    echo
    echo "All imports:"
    echo -e "$ALL_IMPORTS"
    exit 1
else
    echo "PASS: All binaries pass the Windows 7 import table gate."
    echo
    echo "All imports:"
    echo -e "$ALL_IMPORTS"
    exit 0
fi