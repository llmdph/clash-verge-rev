param(
    [switch]$SkipBuild,
    [string]$ResourceSource = ""
)

$ErrorActionPreference = 'Stop'

$repoRoot = (Resolve-Path (Join-Path $PSScriptRoot "..\..\..")).Path
$gpuiDir = Join-Path $repoRoot "clash-verge-gpui"
$cargoToml = Get-Content (Join-Path $gpuiDir "Cargo.toml") -Raw
$version = if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') { $Matches[1] } else { "2.6.0" }

if (-not $SkipBuild) {
    Push-Location $repoRoot
    try {
        cargo build --release -p clash-verge-gpui
        if ($LASTEXITCODE -ne 0) { throw "cargo build --release failed with exit code $LASTEXITCODE" }
    } finally {
        Pop-Location
    }
}

$exePath = Join-Path $repoRoot "target\release\clash-verge-gpui.exe"
if (-not (Test-Path $exePath)) {
    throw "Release binary not found at $exePath"
}

$bundleRoot = Join-Path $repoRoot "target\release\bundle"
$stageDir = Join-Path $bundleRoot "stage"
if (Test-Path $stageDir) { Remove-Item -Recurse -Force $stageDir }
New-Item -ItemType Directory -Force -Path $stageDir | Out-Null

Copy-Item -Path $exePath -Destination (Join-Path $stageDir "clash-verge-gpui.exe") -Force

# Locate sidecars and resources (prefer repo src-tauri, fall back to local Clash Verge install)
$candidates = @()
if ($ResourceSource -and (Test-Path $ResourceSource)) { $candidates += $ResourceSource }
$candidates += @(
    (Join-Path $repoRoot "src-tauri"),
    "D:\Program Files\Clash Verge",
    "C:\Program Files\Clash Verge",
    (Join-Path $env:LOCALAPPDATA "Programs\Clash Verge")
)

$sidecarFound = @()
foreach ($bin in @("verge-mihomo.exe", "verge-mihomo-alpha.exe")) {
    $copied = $false
    foreach ($dir in $candidates) {
        $probePaths = @(
            (Join-Path $dir $bin),
            (Join-Path $dir "sidecar\$($bin -replace '\.exe$','-x86_64-pc-windows-msvc.exe')"),
            (Join-Path $dir "sidecar\$bin")
        )
        foreach ($src in $probePaths) {
            if (Test-Path $src) {
                Copy-Item -Path $src -Destination (Join-Path $stageDir $bin) -Force
                $sidecarFound += "$bin <- $src"
                $copied = $true
                break
            }
        }
        if ($copied) { break }
    }
}

if (-not (Test-Path (Join-Path $stageDir "verge-mihomo.exe"))) {
    throw "Required sidecar verge-mihomo.exe not found in staging ($stageDir). Pass -ResourceSource <dir> or populate src-tauri sidecars."
}

$resDst = Join-Path $stageDir "resources"
New-Item -ItemType Directory -Force -Path $resDst | Out-Null
$resFiles = @(
    "ASN.mmdb",
    "Country.mmdb",
    "geoip.dat",
    "geosite.dat",
    "clash-verge-service.exe",
    "clash-verge-service-install.exe",
    "clash-verge-service-uninstall.exe",
    "enableLoopback.exe"
)
$resFound = @()
foreach ($rf in $resFiles) {
    foreach ($dir in $candidates) {
        $src = Join-Path $dir "resources\$rf"
        if (Test-Path $src) {
            Copy-Item -Path $src -Destination (Join-Path $resDst $rf) -Force
            $resFound += $rf
            break
        }
    }
}

$numericVer = ($version -split '[-+]')[0]
$verParts = @($numericVer -split '\.' | ForEach-Object {
    $n = 0
    if ([int]::TryParse($_, [ref]$n) -and $n -ge 0 -and $n -le 65535) { $n } else { 0 }
})
while ($verParts.Count -lt 4) { $verParts += 0 }
$viVersion = ($verParts[0..3] -join '.')

Write-Output "VERSION=$version"
Write-Output "VI_VERSION=$viVersion"
Write-Output "SIDECARS=$($sidecarFound -join '; ')"
Write-Output "RESOURCES=$($resFound -join ', ')"

$makensis = @(
    "C:\Program Files (x86)\NSIS\makensis.exe",
    "C:\Program Files\NSIS\makensis.exe",
    (Join-Path $env:LOCALAPPDATA "tauri\NSIS\makensis.exe")
) | Where-Object { Test-Path $_ } | Select-Object -First 1

if (-not $makensis) {
    throw "makensis.exe not found"
}

$iconSrc = Join-Path $repoRoot "src-tauri\icons\icon.ico"
if (-not (Test-Path $iconSrc)) {
    throw "Installer icon not found at $iconSrc"
}

$portableZip = Join-Path $bundleRoot "Clash.Verge.GPUI_${version}_x64-portable.zip"
if (Test-Path $portableZip) { Remove-Item -Force $portableZip }

$outExe = Join-Path $bundleRoot "Clash.Verge.GPUI_${version}_x64-setup.exe"
if (Test-Path $outExe) { Remove-Item -Force $outExe }

# Use a unique pure-ASCII temp dir so concurrent builds never collide and NSIS avoids ANSI path quirks
$nsisWork = Join-Path $env:TEMP ("clash-verge-gpui-nsis-" + [guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $nsisWork | Out-Null
try {
    # Build portable zip rooted under Clash-Verge-GPUI\ with .config\PORTABLE marker (not in NSIS stage)
    $portableRoot = Join-Path $nsisWork "portable\Clash-Verge-GPUI"
    Copy-Item -Path $stageDir -Destination $portableRoot -Recurse -Force
    $portableConfig = Join-Path $portableRoot ".config"
    New-Item -ItemType Directory -Force -Path $portableConfig | Out-Null
    New-Item -ItemType File -Force -Path (Join-Path $portableConfig "PORTABLE") | Out-Null

    Compress-Archive -Path $portableRoot -DestinationPath $portableZip -CompressionLevel Optimal
    Write-Output "PORTABLE_ZIP=$portableZip"

    # Build NSIS installer
    $nsisStage = Join-Path $nsisWork "stage"
    Copy-Item -Path $stageDir -Destination $nsisStage -Recurse -Force
    Copy-Item -Path $iconSrc -Destination (Join-Path $nsisWork "app.ico") -Force
    Copy-Item -Path (Join-Path $PSScriptRoot "installer.nsi") -Destination (Join-Path $nsisWork "installer.nsi") -Force
    $nsisOut = Join-Path $nsisWork "Clash.Verge.GPUI_${version}_x64-setup.exe"

    & $makensis /NOCD "/DVERSION=$version" "/DVI_VERSION=$viVersion" "/DSTAGE_DIR=$nsisStage" "/DICON_FILE=$nsisWork\app.ico" "/DOUT_FILE=$nsisOut" (Join-Path $nsisWork "installer.nsi")
    if ($LASTEXITCODE -ne 0) {
        throw "makensis failed with exit code $LASTEXITCODE"
    }

    Move-Item -Path $nsisOut -Destination $outExe -Force
} finally {
    if (Test-Path $nsisWork) {
        Remove-Item -Recurse -Force $nsisWork -ErrorAction SilentlyContinue
    }
}

$setupSizeMB = [Math]::Round((Get-Item $outExe).Length / 1MB, 2)
$zipSizeMB = [Math]::Round((Get-Item $portableZip).Length / 1MB, 2)
Write-Output "SETUP_EXE=$outExe (${setupSizeMB} MB)"
Write-Output "PORTABLE_SIZE=${zipSizeMB} MB"
