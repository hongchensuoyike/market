# Rasterize assets/app-icon/app-icon.svg into the PNG set and the Windows .ico.
#
# The SVG is the master. Every PNG is rendered at its own pixel size by headless Chrome or
# Edge on a transparent page, so nothing is resampled from a larger bitmap. The .ico holds
# uncompressed 32-bit BMP frames (16 to 256 px), which every reader accepts. Re-run after
# editing the SVG:
#
#   powershell -NoProfile -File scripts/make-app-icon.ps1
param([string]$OutDir)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
if (-not $OutDir) { $OutDir = Join-Path $root "assets/app-icon" }
$OutDir = (Resolve-Path $OutDir).Path
$svgPath = Join-Path $OutDir "app-icon.svg"
if (-not (Test-Path $svgPath)) { throw "missing icon master: $svgPath" }

$sizes = @(1024, 512, 256, 128, 64, 48, 32, 24, 16)
$browsers = @(
    "$env:ProgramFiles\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Google\Chrome\Application\chrome.exe",
    "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe",
    "$env:ProgramFiles\Microsoft\Edge\Application\msedge.exe"
)
$browser = $browsers | Where-Object { $_ -and (Test-Path $_) } | Select-Object -First 1
if (-not $browser) { throw "headless Chrome or Edge is required to rasterize $svgPath" }

$svg = Get-Content $svgPath -Raw
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("market-icon-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force $tmp | Out-Null

# One screenshot per size: the icon sits at the page origin at its native size and is cut out
# of a 1024 x 1024 transparent page. The page CSS overrides the SVG's own width/height, so the
# same master serves every size.
function Save-IconPng([int]$size) {
    $page = Join-Path $tmp "icon-$size.html"
    $shot = Join-Path $tmp "shot-$size.png"
    $html = '<!doctype html><meta charset="utf-8"><style>html,body{margin:0;background:transparent;overflow:hidden}svg{display:block;width:' + $size + 'px;height:' + $size + 'px}</style>' + $svg
    Set-Content -Path $page -Value $html -Encoding UTF8
    $profile = Join-Path $tmp "profile-$size"
    $url = "file:///" + $page.Replace("\", "/")
    # Chrome reports its screenshot on stderr; that is not an error here.
    $quiet = $ErrorActionPreference
    $ErrorActionPreference = "SilentlyContinue"
    & $browser --headless=new --disable-gpu --hide-scrollbars --no-first-run --force-device-scale-factor=1 --default-background-color=00000000 "--user-data-dir=$profile" --window-size=1024,1024 "--screenshot=$shot" $url 2>$null | Out-Null
    $ErrorActionPreference = $quiet
    if (-not (Test-Path $shot)) { throw "headless render failed at $size px" }
    $image = [System.Drawing.Bitmap]::FromFile($shot)
    try {
        if ($image.Width -lt $size -or $image.Height -lt $size) { throw "screenshot at $size px is $($image.Width)x$($image.Height)" }
        $rect = New-Object System.Drawing.Rectangle 0, 0, $size, $size
        $crop = $image.Clone($rect, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try { $crop.Save((Join-Path $OutDir "app-icon-$size.png"), [System.Drawing.Imaging.ImageFormat]::Png) }
        finally { $crop.Dispose() }
    }
    finally { $image.Dispose() }
    Remove-Item $shot -Force
    Remove-Item $page -Force
}

# A 32-bit bottom-up BMP frame for the .ico: BITMAPINFOHEADER, BGRA rows, then the 1-bit
# transparency mask (bit set = transparent) that pre-Vista readers use instead of alpha.
function Get-IcoBmp([int]$size) {
    $png = Join-Path $OutDir "app-icon-$size.png"
    $image = [System.Drawing.Bitmap]::FromFile($png)
    try {
        $w = $image.Width
        $h = $image.Height
        $stream = New-Object System.IO.MemoryStream
        $writer = New-Object System.IO.BinaryWriter $stream
        $writer.Write([int]40)
        $writer.Write([int]$w)
        $writer.Write([int]($h * 2))
        $writer.Write([int16]1)
        $writer.Write([int16]32)
        $writer.Write([int]0)
        $writer.Write([int]($w * $h * 4))
        $writer.Write([int]0)
        $writer.Write([int]0)
        $writer.Write([int]0)
        $writer.Write([int]0)
        $rect = New-Object System.Drawing.Rectangle 0, 0, $w, $h
        $locked = $image.LockBits($rect, [System.Drawing.Imaging.ImageLockMode]::ReadOnly, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $stride = $locked.Stride
            $row = New-Object byte[] $stride
            for ($y = $h - 1; $y -ge 0; $y--) {
                [System.Runtime.InteropServices.Marshal]::Copy([IntPtr]($locked.Scan0.ToInt64() + $stride * $y), $row, 0, $stride)
                $writer.Write($row, 0, $w * 4)
            }
        }
        finally { $image.UnlockBits($locked) }
        $maskStride = [int]([math]::Ceiling($w / 32.0) * 4)
        for ($y = $h - 1; $y -ge 0; $y--) {
            $mask = New-Object byte[] $maskStride
            for ($x = 0; $x -lt $w; $x++) {
                if ($image.GetPixel($x, $y).A -eq 0) { $mask[$x -shr 3] = $mask[$x -shr 3] -bor (1 -shl (7 - ($x -band 7))) }
            }
            $writer.Write($mask, 0, $maskStride)
        }
        $writer.Flush()
        return $stream.ToArray()
    }
    finally { $image.Dispose() }
}

try {
    foreach ($size in $sizes) { Save-IconPng $size }

    $frames = foreach ($size in @(256, 128, 64, 48, 32, 24, 16)) {
        # A PowerShell function unrolls a returned byte[]; cast it back before packing.
        [pscustomobject]@{ Size = $size; Bytes = [byte[]](Get-IcoBmp $size) }
    }

    $offset = 6 + 16 * $frames.Count
    $stream = New-Object System.IO.MemoryStream
    $writer = New-Object System.IO.BinaryWriter $stream
    $writer.Write([int16]0)
    $writer.Write([int16]1)
    $writer.Write([int16]$frames.Count)
    foreach ($frame in $frames) {
        $dim = if ($frame.Size -ge 256) { 0 } else { $frame.Size }
        $writer.Write([byte]$dim)
        $writer.Write([byte]$dim)
        $writer.Write([byte]0)
        $writer.Write([byte]0)
        $writer.Write([int16]1)
        $writer.Write([int16]32)
        $writer.Write([int]$frame.Bytes.Length)
        $writer.Write([int]$offset)
        $offset += $frame.Bytes.Length
    }
    foreach ($frame in $frames) { $writer.Write([byte[]]$frame.Bytes) }
    $writer.Flush()
    [System.IO.File]::WriteAllBytes((Join-Path $OutDir "app-icon.ico"), $stream.ToArray())

    $icon = New-Object System.Drawing.Icon (Join-Path $OutDir "app-icon.ico")
    try { if ($icon.Width -le 0) { throw "the .ico has no frames" } } finally { $icon.Dispose() }

    foreach ($size in $sizes) {
        $png = Join-Path $OutDir "app-icon-$size.png"
        $image = [System.Drawing.Image]::FromFile($png)
        try {
            if ($image.Width -ne $size -or $image.Height -ne $size) { throw "$png is $($image.Width)x$($image.Height)" }
        }
        finally { $image.Dispose() }
        Write-Output ("app-icon-{0}.png" -f $size)
    }
    Write-Output "app-icon.ico"
}
finally {
    Remove-Item $tmp -Recurse -Force -ErrorAction SilentlyContinue
}