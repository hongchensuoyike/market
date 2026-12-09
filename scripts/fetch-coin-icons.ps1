# Rebuild assets/coin-icons for the coins Binance and OKX list today.
#
# Sources (all MIT/CC0; each logo stays its project's trademark):
#   https://github.com/0xa3k5/web3icons                    branded SVGs, keyed by ticker
#   https://github.com/spothq/cryptocurrency-icons         colour SVGs, keyed by ticker
#   https://github.com/ErikThiart/cryptocurrency-icons     64 px PNGs, keyed by slug
# A ticker takes the first source that has it. Erik's map repeats symbols, so it is only used
# for a unique symbol match or an exact name match against CoinGecko's top 1000.
# Adding an icon by hand is dropping <ticker>.svg or <ticker>.png into the directory.
param([string]$Ref = "master")
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$dest = Join-Path $root "assets/coin-icons"
$tmp = Join-Path ([System.IO.Path]::GetTempPath()) ("coin-icons-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force $tmp | Out-Null
$ProgressPreference = "SilentlyContinue"

# A logo whose only ink is white disappears on the light theme, so it gets the same mark on
# its opaque badge instead. Gradients count as colour; no paint attributes means "unknown".
function Test-WhiteOnly($path) {
    $paint = 0
    foreach ($match in [regex]::Matches((Get-Content $path -Raw), '(?:fill|stroke|stop-color)="([^"]+)"')) {
        $value = $match.Groups[1].Value.Trim().ToLowerInvariant()
        if ($value -like 'url(*' -or $value -in @('none', 'currentcolor', 'transparent')) { continue }
        $paint++
        if ($value -notin @('#fff', '#ffffff', 'white')) { return $false }
    }
    return $paint -gt 0
}

function Save-Zip($url, $name) {
    $zip = Join-Path $tmp "$name.zip"
    Invoke-WebRequest -UseBasicParsing $url -OutFile $zip -TimeoutSec 300
    Expand-Archive -Path $zip -DestinationPath (Join-Path $tmp $name)
    return (Get-ChildItem (Join-Path $tmp $name) -Directory | Select-Object -First 1).FullName
}

try {
    # 1. The tickers the exchanges list right now.
    $binance = Invoke-RestMethod "https://api.binance.com/api/v3/exchangeInfo" -TimeoutSec 120
    $bases = @($binance.symbols | Where-Object { $_.status -eq 'TRADING' } | ForEach-Object { $_.baseAsset })
    $okx = Invoke-RestMethod "https://www.okx.com/api/v5/public/instruments?instType=SPOT" -TimeoutSec 120
    $bases += @($okx.data | Where-Object { $_.state -eq 'live' } | ForEach-Object { ($_.instId -split '-')[0] })
    $bases = $bases | ForEach-Object { $_.ToUpperInvariant() } | Where-Object { $_ -match '^[A-Z0-9]{1,20}$' } | Sort-Object -Unique

    # 2. Ticker-keyed SVG sets.
    $webRoot = Save-Zip "https://codeload.github.com/0xa3k5/web3icons/zip/refs/heads/main" "web3icons"
    $webDir = Join-Path $webRoot "packages/core/src/svgs/tokens/branded"
    $bgDir = Join-Path $webRoot "packages/core/src/svgs/tokens/background"
    $spRoot = Save-Zip "https://codeload.github.com/spothq/cryptocurrency-icons/zip/refs/heads/$Ref" "spothq"
    $spDir = Join-Path $spRoot "svg/color"
    if (-not (Test-Path $spDir)) { $spDir = Join-Path $spRoot "svg/colour" }

    $web = @{}
    Get-ChildItem $webDir -Filter *.svg | ForEach-Object { $web[$_.BaseName.ToUpperInvariant()] = $_.FullName }
    $bg = @{}
    Get-ChildItem $bgDir -Filter *.svg | ForEach-Object { $bg[$_.BaseName.ToUpperInvariant()] = $_.FullName }
    $sp = @{}
    Get-ChildItem $spDir -Filter *.svg | ForEach-Object { $sp[$_.BaseName.ToUpperInvariant()] = $_.FullName }

    # 3. Slug-keyed PNGs and their symbol map.
    $mapFile = Join-Path $tmp "coin_map.json"
    Invoke-WebRequest -UseBasicParsing "https://raw.githubusercontent.com/ErikThiart/cryptocurrency-icons/master/coin_map.json" -OutFile $mapFile -TimeoutSec 300
    $map = Get-Content $mapFile -Raw | ConvertFrom-Json
    $bySymbol = @{}
    $byName = @{}
    foreach ($coin in $map) {
        $name = [string]$coin.name
        if (-not $byName.ContainsKey($name)) { $byName[$name] = @() }
        $byName[$name] += [string]$coin.slug
        if (-not $coin.symbol) { continue }
        $symbol = $coin.symbol.ToUpperInvariant()
        if (-not $bySymbol.ContainsKey($symbol)) { $bySymbol[$symbol] = @() }
        $bySymbol[$symbol] += , @($coin.slug, $name)
    }

    # 4. CoinGecko's top 1000 supplies the name a repeated symbol resolves to.
    $rankedName = @{}
    for ($page = 1; $page -le 4; $page++) {
        for ($attempt = 1; $attempt -le 3; $attempt++) {
            try {
                $coins = Invoke-RestMethod "https://api.coingecko.com/api/v3/coins/markets?vs_currency=usd&order=market_cap_desc&per_page=250&page=$page" -TimeoutSec 120
                foreach ($coin in $coins) {
                    $symbol = $coin.symbol.ToUpperInvariant()
                    if (-not $rankedName.ContainsKey($symbol)) { $rankedName[$symbol] = [string]$coin.name }
                }
                break
            }
            catch {
                if ($attempt -eq 3) { Write-Warning "CoinGecko page $page unavailable: $($_.Exception.Message)" }
                else { Start-Sleep -Seconds 20 }
            }
        }
        Start-Sleep -Seconds 6
    }

    if (Test-Path $dest) { Get-ChildItem $dest -File | Where-Object { $_.Extension -in '.svg', '.png' } | Remove-Item -Force }
    New-Item -ItemType Directory -Force $dest | Out-Null

    $png = @()
    $fromWeb = 0
    $fromSp = 0
    foreach ($base in $bases) {
        $lower = $base.ToLowerInvariant()
        if ($web.ContainsKey($base)) {
            $source = $web[$base]
            if ($bg.ContainsKey($base) -and (Test-WhiteOnly $source)) { $source = $bg[$base] }
            Copy-Item $source (Join-Path $dest "$lower.svg") -Force
            $fromWeb++
            continue
        }
        if ($sp.ContainsKey($base)) {
            Copy-Item $sp[$base] (Join-Path $dest "$lower.svg") -Force
            $fromSp++
            continue
        }
        $stripped = ($base -replace '^[0-9]+', '')
        if ($stripped -match '^M') { $stripped = $stripped.Substring(1) }
        $slug = $null
        foreach ($candidate in @($base, $stripped)) {
            if (-not $candidate -or -not $bySymbol.ContainsKey($candidate)) { continue }
            $options = $bySymbol[$candidate]
            if ($options.Count -eq 1) { $slug = $options[0][0]; break }
            if ($rankedName.ContainsKey($base)) {
                $named = @($options | Where-Object { $_[1] -eq $rankedName[$base] })
                if ($named.Count -eq 1) { $slug = $named[0][0]; break }
            }
        }
        if (-not $slug -and $rankedName.ContainsKey($base) -and $byName.ContainsKey($rankedName[$base])) {
            $named = $byName[$rankedName[$base]]
            if ($named.Count -eq 1) { $slug = $named[0] }
        }
        if ($slug) { $png += "$slug|$lower" }
    }

    if ($png.Count -gt 0) {
        $config = Join-Path $tmp "curl.cfg"
        $lines = New-Object System.Collections.Generic.List[string]
        foreach ($entry in $png) {
            $slug, $name = $entry -split '\|'
            if ($lines.Count -gt 0) { $lines.Add("next") }
            $lines.Add("url = " + [char]34 + "https://raw.githubusercontent.com/ErikThiart/cryptocurrency-icons/master/64/$slug.png" + [char]34)
            $lines.Add("output = " + [char]34 + ($dest.Replace('\','/')) + "/$name.png" + [char]34)
        }
        [System.IO.File]::WriteAllText($config, (($lines -join "`r`n") + "`r`n"))
        & curl.exe --config $config --parallel --parallel-max 8 --fail --silent --show-error --retry 3
        if ($LASTEXITCODE -ne 0) { throw "curl exited $LASTEXITCODE while fetching PNG icons" }
    }

    $svgs = (Get-ChildItem $dest -Filter *.svg).Count
    $pngs = (Get-ChildItem $dest -Filter *.png).Count
    $bytes = (Get-ChildItem $dest -File | Measure-Object Length -Sum).Sum
    Write-Output "$($bases.Count) listed tickers -> $svgs SVG ($fromWeb web3icons, $fromSp spothq), $pngs PNG, $bytes bytes"
}
finally {
    Remove-Item -Recurse -Force $tmp -ErrorAction SilentlyContinue
}