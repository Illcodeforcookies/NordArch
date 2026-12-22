# Reproducerbar Windows-paketering av NordArch (portabel .zip + Inno Setup-installer + SHA256SUMS.txt)
param(
    [switch]$SkipBuild,
    [switch]$SkipInstaller,
    [string]$InnoCompilerPath = ""
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot

# Håll Cargo-cache på D:\ (aldrig C:\ i onödan)
if ([string]::IsNullOrWhiteSpace($env:CARGO_HOME)) {
    $env:CARGO_HOME = "D:\.cargo"
}

function Read-CargoVersion([string]$cargoTomlPath) {
    $inPackage = $false
    foreach ($line in [System.IO.File]::ReadAllLines($cargoTomlPath, [System.Text.Encoding]::UTF8)) {
        $trimmed = $line.Trim()
        if ($trimmed -match '^\[(.+)\]$') {
            $inPackage = ($Matches[1] -eq "package")
            continue
        }
        if ($inPackage -and $trimmed -match '^version\s*=\s*"([^"]+)"') {
            return $Matches[1]
        }
    }
    throw "Kunde inte läsa version ur $cargoTomlPath."
}

function Find-InnoCompiler([string]$explicitPath) {
    if (-not [string]::IsNullOrWhiteSpace($explicitPath)) {
        if (Test-Path -LiteralPath $explicitPath) { return $explicitPath }
        throw "Angiven Inno Setup-kompilator finns inte: $explicitPath"
    }

    $candidates = @(
        "D:\Tools\Inno Setup 6\ISCC.exe"
    )
    $inPath = Get-Command iscc -ErrorAction SilentlyContinue
    if ($null -ne $inPath) {
        $candidates += $inPath.Source
    }
    $candidates += @(
        "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
        "C:\Program Files\Inno Setup 6\ISCC.exe"
    )

    foreach ($cand in $candidates) {
        if (Test-Path -LiteralPath $cand -ErrorAction SilentlyContinue) {
            return $cand
        }
    }
    return $null
}

$version = Read-CargoVersion (Join-Path $repoRoot "Cargo.toml")
Write-Host "Paketerar NordArch $version..." -ForegroundColor Cyan

# 1. Bygg release-binärer om inte -SkipBuild angivits
if (-not $SkipBuild) {
    Write-Host "Bygger release-binärer (cargo build --release --quiet)..." -ForegroundColor Cyan
    Push-Location $repoRoot
    try {
        $global:LASTEXITCODE = 0
        & cargo build --release --quiet
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build --release misslyckades (exitkod $LASTEXITCODE)."
        }
    } finally {
        Pop-Location
    }
} else {
    Write-Host "Hoppar över bygge (-SkipBuild)." -ForegroundColor Cyan
}

$releaseDir = Join-Path $repoRoot "target\release"
$cliExe = Join-Path $releaseDir "nordarch.exe"
$appExe = Join-Path $releaseDir "nordarch-app.exe"
if (-not (Test-Path -LiteralPath $cliExe) -or -not (Test-Path -LiteralPath $appExe)) {
    throw "Saknar release-binärer i $releaseDir (kör utan -SkipBuild)."
}

$global:LASTEXITCODE = 0
$versionOut = (& $cliExe --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    throw "nordarch.exe --version misslyckades (exitkod $LASTEXITCODE)."
}
$expectedVersion = "nordarch $version"
if ($versionOut -ne $expectedVersion) {
    throw "Oväntad versionsutdata: fick '$versionOut', förväntade '$expectedVersion'."
}

# 2. Förbered dist\
$distDir = Join-Path $repoRoot "dist"
if (-not (Test-Path -LiteralPath $distDir)) {
    New-Item -ItemType Directory -Path $distDir -Force | Out-Null
}

$portableName = "NordArch-$version-win-x64-portable.zip"
$portableZip = Join-Path $distDir $portableName
$stageDir = Join-Path $distDir "_portable_stage"
if (Test-Path -LiteralPath $stageDir) {
    Remove-Item -LiteralPath $stageDir -Recurse -Force
}
if (Test-Path -LiteralPath $portableZip) {
    Remove-Item -LiteralPath $portableZip -Force
}

New-Item -ItemType Directory -Path $stageDir -Force | Out-Null
try {
    $copyList = @(
        @{ Src = $cliExe; Dst = "nordarch.exe" },
        @{ Src = $appExe; Dst = "nordarch-app.exe" },
        @{ Src = (Join-Path $repoRoot "packaging\portable\install-portable.ps1"); Dst = "install-portable.ps1" },
        @{ Src = (Join-Path $repoRoot "packaging\portable\uninstall-portable.ps1"); Dst = "uninstall-portable.ps1" },
        @{ Src = (Join-Path $repoRoot "LICENSE"); Dst = "LICENSE" },
        @{ Src = (Join-Path $repoRoot "THIRD_PARTY_NOTICES.md"); Dst = "THIRD_PARTY_NOTICES.md" },
        @{ Src = (Join-Path $repoRoot "README.sv.md"); Dst = "README.sv.md" },
        @{ Src = (Join-Path $repoRoot "README.md"); Dst = "README.md" }
    )
    foreach ($item in $copyList) {
        if (-not (Test-Path -LiteralPath $item.Src)) {
            throw "Saknar fil för portabelt paket: $($item.Src)"
        }
        Copy-Item -LiteralPath $item.Src -Destination (Join-Path $stageDir $item.Dst) -Force
    }
    Compress-Archive -Path (Join-Path $stageDir "*") -DestinationPath $portableZip -CompressionLevel Optimal -Force
    Write-Host "Skapade portabelt paket: $portableZip" -ForegroundColor Green
} finally {
    if (Test-Path -LiteralPath $stageDir) {
        Remove-Item -LiteralPath $stageDir -Recurse -Force
    }
}

$artifacts = @($portableZip)

# 3. Bygg Inno Setup-installer
if (-not $SkipInstaller) {
    $iscc = Find-InnoCompiler $InnoCompilerPath
    if ($null -eq $iscc) {
        throw "Hittade inte Inno Setup 6 (ISCC.exe). Installera till D:\Tools\Inno Setup 6 eller kör med -SkipInstaller."
    }
    $issPath = Join-Path $repoRoot "packaging\nordarch.iss"
    $setupName = "NordArch-Setup-$version-x64.exe"
    $setupExe = Join-Path $distDir $setupName
    if (Test-Path -LiteralPath $setupExe) {
        Remove-Item -LiteralPath $setupExe -Force
    }
    Write-Host "Bygger installer med $iscc..." -ForegroundColor Cyan
    $global:LASTEXITCODE = 0
    & $iscc "/DMyAppVersion=$version" $issPath
    if ($LASTEXITCODE -ne 0) {
        throw "ISCC.exe misslyckades (exitkod $LASTEXITCODE)."
    }
    if (-not (Test-Path -LiteralPath $setupExe)) {
        throw "Förväntad installer saknas efter bygge: $setupExe"
    }
    Write-Host "Skapade installer: $setupExe" -ForegroundColor Green
    $artifacts += $setupExe
} else {
    Write-Host "Hoppar över installer (-SkipInstaller)." -ForegroundColor Cyan
}

# 4. Skriv SHA256SUMS.txt (maskinneutralt UTF-8 utan BOM)
$sumLines = New-Object System.Collections.Generic.List[string]
foreach ($art in $artifacts) {
    $hash = (Get-FileHash -LiteralPath $art -Algorithm SHA256).Hash.ToLowerInvariant()
    $name = [System.IO.Path]::GetFileName($art)
    $sumLines.Add("$hash  $name")
}
$sumsPath = Join-Path $distDir "SHA256SUMS.txt"
$utf8NoBom = New-Object System.Text.UTF8Encoding($false)
[System.IO.File]::WriteAllLines($sumsPath, $sumLines, $utf8NoBom)
Write-Host "Skrev checksums: $sumsPath" -ForegroundColor Green
foreach ($line in $sumLines) {
    Write-Host "  $line" -ForegroundColor DarkGray
}
