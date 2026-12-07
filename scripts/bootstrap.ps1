# Checks the optional local toolchain of OpenStrike. It never installs anything.
# Copyright (c) 2026 OpenStrike Project
# bootstrap.ps1 is part of OpenStrike.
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
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bootstrap.ps1
#   powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bootstrap.ps1 -Checks
#
# It only LOOKS: every missing item is printed with the command you may run
# yourself. No package manager is called, nothing is downloaded, `rustup` is
# never asked to install a toolchain.
#
# Exit status: 0 when nothing required is missing (with -Checks: when the checks
# also passed), 1 otherwise.

param([switch]$Checks)

$ErrorActionPreference = 'Continue'

$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

$script:requiredMissing = 0
$script:win7Missing = 0
$script:optionalMissing = 0
$script:checksFailed = 0

function Pass($message) {
    Write-Host "  ok    $message"
}

function Missing($message, $hint) {
    Write-Host "  MISS  $message"
    if ($hint) { Write-Host "        $hint" }
    $script:requiredMissing++
}

function TodoWin7($message, $hint) {
    Write-Host "  todo  $message"
    if ($hint) { Write-Host "        $hint" }
    $script:win7Missing++
}

function Warn($message, $hint) {
    Write-Host "  warn  $message"
    if ($hint) { Write-Host "        $hint" }
    $script:optionalMissing++
}

function Section($title) {
    Write-Host ""
    Write-Host $title
}

# Runs one command of the CI gate and records its exit status.
function Run-Native {
    param([string]$Description, [string[]]$Command)

    Write-Host ""
    Write-Host "== $Description"
    $exe = $Command[0]
    if (-not (Get-Command $exe -ErrorAction SilentlyContinue)) {
        Write-Host "   FAILED: $Description ($exe not found)"
        $script:checksFailed++
        return
    }
    $arguments = @()
    if ($Command.Length -gt 1) { $arguments = $Command[1..($Command.Length - 1)] }
    & $exe @arguments
    if ($LASTEXITCODE -ne 0) {
        Write-Host "   FAILED: $Description"
        $script:checksFailed++
    }
    else {
        Write-Host "   ok"
    }
}

# ---------------------------------------------------------------------------
# -Checks: the local equivalent of the CI jobs that fit on one machine
# ---------------------------------------------------------------------------
function Run-Checks {
    Section "Local equivalent of the CI gate ($root)"

    Run-Native 'cargo fmt --all --check' @('cargo', 'fmt', '--all', '--check')

    Run-Native 'cargo clippy --workspace --all-targets --locked -- -D warnings' `
        @('cargo', 'clippy', '--workspace', '--all-targets', '--locked', '--', '-D', 'warnings')

    if ($env:VCPKG_ROOT) {
        Run-Native 'cargo test --workspace --locked --features openstrike/sdl2-vcpkg' `
            @('cargo', 'test', '--workspace', '--locked', '--features', 'openstrike/sdl2-vcpkg')
    }
    else {
        Run-Native 'cargo test --workspace --locked' @('cargo', 'test', '--workspace', '--locked')
    }

    Run-Native 'cargo test -p openstrike-core --locked --release --test no_alloc' `
        @('cargo', 'test', '-p', 'openstrike-core', '--locked', '--release', '--test', 'no_alloc')

    if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
        Run-Native 'cargo deny check licenses' @('cargo', 'deny', 'check', 'licenses')
    }
    else {
        Warn "cargo-deny not installed: the job 'deny' was not run" `
            'cargo install cargo-deny --version 0.14 --locked'
    }

    if (Get-Command bash -ErrorAction SilentlyContinue) {
        Run-Native 'bash scripts/check_version.sh' @('bash', 'scripts/check_version.sh')
    }
    else {
        Warn 'bash not installed: scripts/check_version.sh was not run' `
            'Git Bash provides it'
    }

    Write-Host ""
    if ($script:checksFailed -eq 0) {
        Write-Host 'bootstrap -Checks: every check passed.'
    }
    else {
        Write-Host ("bootstrap -Checks: {0} check(s) FAILED." -f $script:checksFailed)
    }
    Write-Host 'Not covered here (each needs its own setup): the Windows 7 build, ASan,'
    Write-Host 'gl-smoke under Xvfb + Mesa and the fuzz runs. See docs/BUILD.md section 6.'

    if ($script:checksFailed -eq 0) { exit 0 }
    exit 1
}

if ($Checks) { Run-Checks }

# ---------------------------------------------------------------------------
# Rust toolchain (required: this is what compiles the game)
# ---------------------------------------------------------------------------
Section 'Rust toolchain'

$channel = ''
if (Test-Path 'rust-toolchain.toml') {
    $match = Select-String -Path 'rust-toolchain.toml' -Pattern '^\s*channel\s*=\s*"([^"]+)"' |
        Select-Object -First 1
    if ($match) { $channel = $match.Matches[0].Groups[1].Value }
}
if ($channel) {
    Pass "pinned channel: $channel (rust-toolchain.toml)"
}
else {
    Missing 'rust-toolchain.toml is missing or has no channel' `
        'run this script from the repository root'
}

if (Get-Command rustup -ErrorAction SilentlyContinue) {
    Pass "rustup: $((Get-Command rustup).Source)"
    if ($channel) {
        $toolchains = & rustup toolchain list 2>$null
        if ($toolchains -match [regex]::Escape($channel)) {
            Pass "toolchain $channel is installed"
            $installed = & rustup component list --installed --toolchain $channel 2>$null
            foreach ($component in @('rust-src', 'clippy', 'rustfmt', 'miri')) {
                if ($installed -match ("^" + [regex]::Escape($component) + "(-|$)")) {
                    Pass "component $component"
                }
                else {
                    Missing "component $component is missing" `
                        "rustup component add $component --toolchain $channel"
                }
            }
        }
        else {
            Missing "toolchain $channel is not installed" `
                "rustup toolchain install $channel   (the first cargo command does it too)"
        }
    }
}
else {
    Missing 'rustup not found' 'install rustup from https://rustup.rs, then re-run this script'
}

if (Get-Command cargo -ErrorAction SilentlyContinue) {
    Pass "cargo: $((Get-Command cargo).Source)"
}
else {
    Missing 'cargo not found' 'cargo ships with rustup; make sure %USERPROFILE%\.cargo\bin is on PATH'
}

# ---------------------------------------------------------------------------
# SDL2 (the MSVC build links it through vcpkg, the Windows 7 build from deps/)
# ---------------------------------------------------------------------------
Section 'SDL2'

$vcpkgSdl = $false
if ($env:VCPKG_ROOT) {
    $vcpkgSdl = Test-Path (Join-Path $env:VCPKG_ROOT 'installed\x64-windows\include\SDL2\SDL.h')
}
if ($vcpkgSdl) {
    Pass "vcpkg SDL2 in $env:VCPKG_ROOT (for the MSVC build)"
}
else {
    Warn 'vcpkg SDL2 not found (VCPKG_ROOT unset or the triplet is not installed)' `
        'vcpkg install sdl2:x64-windows sdl2-mixer:x64-windows sdl2-ttf:x64-windows; then set VCPKG_ROOT and VCPKGRS_DYNAMIC=1'
}

$mingwSdl = (Test-Path 'deps\windows\SDL2\x86_64-w64-mingw32\lib') -and
    (Test-Path 'deps\windows\SDL2_mixer\lib') -and
    (Test-Path 'deps\windows\SDL2_ttf\lib')
if ($mingwSdl) {
    Pass 'pinned MinGW SDL2 / SDL2_mixer / SDL2_ttf in deps\windows (for cargo win7)'
}
else {
    TodoWin7 'deps\windows has no SDL2 libraries' `
        'bash scripts/fetch_pins.sh   (pinned downloads, SHA-256 verified)'
}

# ---------------------------------------------------------------------------
# Windows 7 cross build (only needed for `cargo win7`)
# ---------------------------------------------------------------------------
Section "Windows 7 cross build (only needed for 'cargo win7')"

foreach ($tool in @('x86_64-w64-mingw32-gcc', 'x86_64-w64-mingw32-objdump', 'zstd')) {
    $found = Get-Command $tool -ErrorAction SilentlyContinue
    if ($found) {
        Pass "$tool`: $($found.Source)"
    }
    else {
        TodoWin7 "$tool not found" `
            'install MinGW-w64 (x86_64-w64-mingw32-gcc, objdump) and zstd, e.g. with scoop or MSYS2'
    }
}

# ---------------------------------------------------------------------------
# Optional tools of individual CI jobs
# ---------------------------------------------------------------------------
Section 'Optional tools (they only back individual CI jobs)'

if (Get-Command cargo-deny -ErrorAction SilentlyContinue) {
    Pass "cargo-deny: $((Get-Command cargo-deny).Source)"
}
else {
    Warn "cargo-deny not installed: the job 'deny' cannot be reproduced" `
        'cargo install cargo-deny --version 0.14 --locked'
}

if (Get-Command cargo-fuzz -ErrorAction SilentlyContinue) {
    Pass "cargo-fuzz: $((Get-Command cargo-fuzz).Source)"
}
else {
    Warn "cargo-fuzz not installed: the job 'fuzz-smoke' cannot be reproduced" `
        'cargo install cargo-fuzz --locked'
}

$bash = Get-Command bash -ErrorAction SilentlyContinue
if ($bash) {
    Pass "bash: $($bash.Source)"
}
else {
    Warn 'bash not found: scripts/check_version.sh and fetch_pins.sh are bash' `
        'Git Bash provides it'
}

# ---------------------------------------------------------------------------
# Repository bookkeeping (cheap and read-only)
# ---------------------------------------------------------------------------
Section 'Version consistency'

if ($bash -and (Test-Path 'scripts\check_version.sh')) {
    $output = & bash scripts/check_version.sh 2>&1
    if ($LASTEXITCODE -eq 0) {
        Pass "$output"
    }
    else {
        Missing 'scripts/check_version.sh failed' `
            "fix VERSION, CHANGELOG.md, Cargo.toml and GUIDE_VERSION together (10_VERSIONES.md section 7): $output"
    }
}
else {
    Warn 'scripts/check_version.sh not run' 'it needs bash'
}

# ---------------------------------------------------------------------------
# Summary
# ---------------------------------------------------------------------------
Write-Host ""
if ($script:requiredMissing -eq 0) {
    Write-Host 'bootstrap: the local build and test toolchain is complete.'
}
else {
    Write-Host ("bootstrap: {0} required item(s) missing. Nothing was installed." -f $script:requiredMissing)
}
if ($script:win7Missing -gt 0) {
    Write-Host ("bootstrap: {0} item(s) of the Windows 7 build missing (only for cargo win7)." -f $script:win7Missing)
}
if ($script:optionalMissing -gt 0) {
    Write-Host ("bootstrap: {0} optional tool(s) missing (single CI jobs only)." -f $script:optionalMissing)
}
Write-Host 'bootstrap: run scripts\bootstrap.ps1 -Checks for the local equivalent of CI.'

if ($script:requiredMissing -eq 0) { exit 0 }
exit 1
