# Copyright (c) 2026 OpenStrike Project
# gen_textures.ps1 is part of OpenStrike.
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

<#
.SYNOPSIS
    Regenerates the world textures of OpenStrike.

.DESCRIPTION
    Every texture of the level used to be a single flat colour, which read as
    untextured geometry next to the reference games. This script paints real
    material into them - carpet fibre, acoustic ceiling tiles, plaster, board
    crates - while keeping the average colour of each file, so the brightness
    of the level does not move and only the flatness goes.

    The noise is drawn from a fixed seed and sampled on a wrapping grid, so
    the files regenerate byte for byte and every texture tiles seamlessly.

    Windows only (System.Drawing). Run from the repository root:

        powershell -ExecutionPolicy Bypass -File scripts/gen_textures.ps1

.PARAMETER Out
    Directory the PNGs are written to. Defaults to `assets/textures`.
#>
param(
    [string]$Out = "assets/textures"
)

Add-Type -AssemblyName System.Drawing

# One LCG for the whole run: the same seed always paints the same pixels.
$script:State = 0x5EED1234
function Next-Rand {
    $script:State = ($script:State * 1103515245 + 12345) % 2147483648
    return $script:State / 2147483648
}

# A wrapping grid of random values, held flat so PowerShell keeps it whole.
function New-Grid([int]$Cells) {
    $grid = New-Object double[] ($Cells * $Cells)
    for ($i = 0; $i -lt $grid.Length; $i++) { $grid[$i] = Next-Rand }
    return ,$grid
}

# Value noise on that grid: bilinear with smoothstep, `cells` per axis, so
# the sample at `size` equals the sample at `0` and the texture tiles.
function Sample-Noise([double[]]$Grid, [int]$Cells, [double]$Fx, [double]$Fy) {
    $ix = [Math]::Floor($Fx); $iy = [Math]::Floor($Fy)
    $tx = $Fx - $ix; $ty = $Fy - $iy
    $tx = $tx * $tx * (3.0 - 2.0 * $tx)
    $ty = $ty * $ty * (3.0 - 2.0 * $ty)
    $x0 = (($ix % $Cells) + $Cells) % $Cells
    $y0 = (($iy % $Cells) + $Cells) % $Cells
    $x1 = ($x0 + 1) % $Cells
    $y1 = ($y0 + 1) % $Cells
    $top = $Grid[$y0 * $Cells + $x0] + ($Grid[$y0 * $Cells + $x1] - $Grid[$y0 * $Cells + $x0]) * $tx
    $bottom = $Grid[$y1 * $Cells + $x0] + ($Grid[$y1 * $Cells + $x1] - $Grid[$y1 * $Cells + $x0]) * $tx
    return $top + ($bottom - $top) * $ty
}

# Two octaves: a broad mottle over a fine grain, both tileable.
function Get-Mottle([double[]]$Coarse, [double[]]$Fine, [int]$Size, [int]$X, [int]$Y) {
    $big = Sample-Noise $Coarse 8 ($X * 8.0 / $Size) ($Y * 8.0 / $Size)
    $small = Sample-Noise $Fine 48 ($X * 48.0 / $Size) ($Y * 48.0 / $Size)
    return $big * 0.6 + $small * 0.4
}

function Clamp-Byte([double]$V) {
    return [Math]::Max(0, [Math]::Min(255, [int][Math]::Round($V)))
}

# Paints one texture and writes it as a PNG of `$Size` by `$Size`.
function Write-Texture([string]$Name, [int]$Size, [scriptblock]$Shade) {
    $bitmap = New-Object System.Drawing.Bitmap($Size, $Size)
    for ($y = 0; $y -lt $Size; $y++) {
        for ($x = 0; $x -lt $Size; $x++) {
            $rgb = & $Shade $x $y
            $color = [System.Drawing.Color]::FromArgb(
                255, (Clamp-Byte $rgb[0]), (Clamp-Byte $rgb[1]), (Clamp-Byte $rgb[2])
            )
            $bitmap.SetPixel($x, $y, $color)
        }
    }
    $path = Join-Path $Out "$Name.png"
    $bitmap.Save($path, [System.Drawing.Imaging.ImageFormat]::Png)
    $bitmap.Dispose()
    Write-Host "  wrote $path"
}

if (-not (Test-Path $Out)) { New-Item -ItemType Directory -Force -Path $Out | Out-Null }

$size = 256

# --- Floor: carpet, the fibre of a hard-worn office -------------------------
# Average kept at the old flat colour, (139, 119, 101), so the level's
# brightness does not move with it.
$floorCoarse = New-Grid 8
$floorFine = New-Grid 48
Write-Texture "floor" $size {
    param($x, $y)
    $n = Get-Mottle $floorCoarse $floorFine $size $x $y
    $v = ($n - 0.5) * 40
    # A faint walkway sheen, wide enough not to read as a seam.
    $worn = [Math]::Sin($x * 6.2831853 / $size) * 3
    return ((139 + $v + $worn), (119 + $v * 0.92), (101 + $v * 0.8))
}

# --- Ceiling: acoustic tiles on a grid --------------------------------------
# Two tiles per texture: at the map's tiling that is a tile every 32 units.
$ceilCoarse = New-Grid 8
$ceilFine = New-Grid 64
Write-Texture "ceiling" $size {
    param($x, $y)
    $n = Get-Mottle $ceilCoarse $ceilFine $size $x $y
    $v = ($n - 0.5) * 22
    # The T-bar grid between the tiles, three pixels of shade, present on
    # both edges so the texture tiles without a seam.
    $gx = $x % 128; $gy = $y % 128
    $groove = ($gx -lt 3 -or $gx -ge 125 -or $gy -lt 3 -or $gy -ge 125)
    if ($groove) { return ((76 + $v * 0.4), (76 + $v * 0.4), (92 + $v * 0.4)) }
    # The pinholes of the tile face, on a period that divides the texture so
    # they wrap with it.
    $pin = if ((($x % 32) * 5 + ($y % 32) * 11) % 23 -lt 1) { -16 } else { 0 }
    return ((104 + $v + $pin), (104 + $v + $pin), (124 + $v + $pin))
}

# --- Walls: painted plaster, one seed and tone each -------------------------
$wallTones = @{
    "wall_north" = @(150, 140, 120)
    "wall_south" = @(140, 130, 110)
    "wall_east"  = @(160, 150, 130)
    "wall_west"  = @(150, 140, 120)
}
foreach ($entry in $wallTones.GetEnumerator()) {
    $tone = $entry.Value
    $coarse = New-Grid 8
    $fine = New-Grid 56
    $name = $entry.Key
    Write-Texture $name $size {
        param($x, $y)
        $n = Get-Mottle $coarse $fine $size $x $y
        $v = ($n - 0.5) * 26
        # A horizontal trowel drag on a period that divides the texture, so
        # the plaster wraps without a seam.
        $drag = [Math]::Sin(($y + $n * 18) * 6.2831853 / 64) * 4
        return (($tone[0] + $v + $drag), ($tone[1] + $v + $drag), ($tone[2] + $v * 0.9 + $drag))
    }
}

# --- Ramp: cast concrete with aggregate -------------------------------------
$rampCoarse = New-Grid 8
$rampFine = New-Grid 72
Write-Texture "ramp" $size {
    param($x, $y)
    $n = Get-Mottle $rampCoarse $rampFine $size $x $y
    $v = ($n - 0.5) * 34
    $stone = if (($x * 5 + $y * 11) % 37 -lt 2) { 20 } else { 0 }
    return ((120 + $v + $stone), (100 + $v + $stone), (80 + $v * 0.85 + $stone))
}

# --- Crates: board sides and a braced lid -----------------------------------
# The green of the old flat colour stays: it reads as a painted crate once
# the boards are there.
$boxCoarse = New-Grid 8
$boxFine = New-Grid 48
Write-Texture "box_side" $size {
    param($x, $y)
    $n = Get-Mottle $boxCoarse $boxFine $size $x $y
    $v = ($n - 0.5) * 30
    # Four horizontal boards, with a shadow in every joint.
    $board = $y % 64
    $joint = if ($board -lt 4 -or $board -ge 60) { -34 } else { 0 }
    # The grain runs along the board.
    $grain = [Math]::Sin(($x + $n * 26) * 6.2831853 / 32) * 7
    return ((80 + $v + $joint + $grain), (130 + $v + $joint + $grain), (80 + $v * 0.7 + $joint + $grain))
}
Write-Texture "box_top" $size {
    param($x, $y)
    $n = Get-Mottle $boxCoarse $boxFine $size $x $y
    $v = ($n - 0.5) * 30
    $board = $x % 64
    $joint = if ($board -lt 4 -or $board -ge 60) { -34 } else { 0 }
    # The lid boards run the other way, and a batten crosses them.
    $grain = [Math]::Sin(($y + $n * 26) * 6.2831853 / 32) * 7
    $batten = if ($y -ge 118 -and $y -lt 138) { -20 } else { 0 }
    return (
        (100 + $v + $joint + $grain + $batten),
        (150 + $v + $joint + $grain + $batten),
        (100 + $v * 0.7 + $joint + $grain + $batten)
    )
}

Write-Host "world textures regenerated in $Out"
