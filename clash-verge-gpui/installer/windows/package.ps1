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

Write-Output "VERSION=$version"
Write-Output "SIDECARS=$($sidecarFound -join '; ')"
Write-Output "RESOURCES=$($resFound -join ', ')"

# Build portable zip
$portableZip = Join-Path $bundleRoot "Clash.Verge.GPUI_${version}_x64-portable.zip"
if (Test-Path $portableZip) { Remove-Item -Force $portableZip }
Compress-Archive -Path (Join-Path $stageDir "*") -DestinationPath $portableZip -CompressionLevel Optimal
Write-Output "PORTABLE_ZIP=$portableZip"

# Build NSIS installer
$makensis = @(
    "C:\Program Files (x86)\NSIS\makensis.exe",
    "C:\Program Files\NSIS\makensis.exe",
    (Join-Path $env:LOCALAPPDATA "tauri\NSIS\makensis.exe")
) | Where-Object { Test-Path $_ } | Select-Object -First 1

if (-not $makensis) {
    throw "makensis.exe not found"
}

$iconSrc = Join-Path $repoRoot "src-tauri\icons\icon.ico"
$outExe = Join-Path $bundleRoot "Clash.Verge.GPUI_${version}_x64-setup.exe"
if (Test-Path $outExe) { Remove-Item -Force $outExe }

# Copy installer script + icon into a pure-ASCII temp dir if needed so NSIS avoids ANSI path quirks
$nsisWork = Join-Path $env:TEMP "clash-verge-gpui-nsis"
if (Test-Path $nsisWork) { Remove-Item -Recurse -Force $nsisWork }
New-Item -ItemType Directory -Force -Path $nsisWork | Out-Null
$nsisStage = Join-Path $nsisWork "stage"
Copy-Item -Path $stageDir -Destination $nsisStage -Recurse -Force
Copy-Item -Path $iconSrc -Destination (Join-Path $nsisWork "app.ico") -Force
Copy-Item -Path (Join-Path $PSScriptRoot "installer.nsi") -Destination (Join-Path $nsisWork "installer.nsi") -Force
$nsisOut = Join-Path $nsisWork "Clash.Verge.GPUI_${version}_x64-setup.exe"

& $makensis /NOCD "/DVERSION=$version" "/DSTAGE_DIR=$nsisStage" "/DICON_FILE=$nsisWork\app.ico" "/DOUT_FILE=$nsisOut" (Join-Path $nsisWork "installer.nsi")
if ($LASTEXITCODE -ne 0) {
    throw "makensis failed with exit code $LASTEXITCODE"
}

Move-Item -Path $nsisOut -Destination $outExe -Force
Remove-Item -Recurse -Force $nsisWork

$setupSizeMB = [Math]::Round((Get-Item $outExe).Length / 1MB, 2)
$zipSizeMB = [Math]::Round((Get-Item $portableZip).Length / 1MB, 2)
Write-Output "SETUP_EXE=$outExe (${setupSizeMB} MB)"
Write-Output "PORTABLE_SIZE=${zipSizeMB} MB"
