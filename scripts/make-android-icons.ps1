# Rasterize the 512 px app icon into the Android launcher mipmaps.
#
#   powershell -NoProfile -File scripts/make-android-icons.ps1
#
# The SVG master and the PNG set belong to scripts/make-app-icon.ps1; this script only resizes
# app-icon-512.png into the five launcher densities, so the APK carries its own icon and the
# build never reads assets/ at run time.
param([string]$OutDir)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing

$root = Split-Path -Parent $PSScriptRoot
if (-not $OutDir) { $OutDir = Join-Path $root 'android/res' }
$source = Join-Path $root 'assets/app-icon/app-icon-512.png'
if (-not (Test-Path -LiteralPath $source)) {
    throw "missing $source - run scripts/make-app-icon.ps1 first"
}

$sizes = [ordered]@{ mdpi = 48; hdpi = 72; xhdpi = 96; xxhdpi = 144; xxxhdpi = 192 }
$image = [System.Drawing.Image]::FromFile($source)
try {
    foreach ($density in $sizes.Keys) {
        $size = $sizes[$density]
        $dir = Join-Path $OutDir "mipmap-$density"
        New-Item -ItemType Directory -Force -Path $dir | Out-Null
        $bitmap = New-Object System.Drawing.Bitmap $size, $size, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
        try {
            $graphics = [System.Drawing.Graphics]::FromImage($bitmap)
            try {
                $graphics.CompositingMode = [System.Drawing.Drawing2D.CompositingMode]::SourceCopy
                $graphics.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::HighQualityBicubic
                $graphics.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
                $graphics.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
                $target = New-Object System.Drawing.Rectangle 0, 0, $size, $size
                $graphics.DrawImage($image, $target)
            }
            finally { $graphics.Dispose() }
            $bitmap.Save((Join-Path $dir 'ic_launcher.png'), [System.Drawing.Imaging.ImageFormat]::Png)
        }
        finally { $bitmap.Dispose() }
        Write-Output ("mipmap-{0}/ic_launcher.png ({1}px)" -f $density, $size)
    }
}
finally { $image.Dispose() }
