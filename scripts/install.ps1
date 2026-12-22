# 1-klicks installation av NordArch CLI (Windows PowerShell 5.1)
param(
    [string]$TargetDir = "D:\.cargo\bin",
    [switch]$SkipBuild,
    [switch]$DryRun,
    [switch]$NoPathUpdate,
    [switch]$CreateShortcut
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$repoRoot = Split-Path -Parent $PSScriptRoot

# Håll Cargo-cache på D:\ (aldrig C:\ i onödan)
if ([string]::IsNullOrWhiteSpace($env:CARGO_HOME)) {
    $env:CARGO_HOME = "D:\.cargo"
}

$cleanTargetDir = $TargetDir.Trim()
if ($cleanTargetDir.Length -gt 3) {
    $cleanTargetDir = $cleanTargetDir.TrimEnd('\', '/')
}
if ([string]::IsNullOrWhiteSpace($cleanTargetDir)) {
    throw "Ogiltig målmapp (-TargetDir får inte vara tom)."
}

$sourceExe = Join-Path $repoRoot "target\release\nordarch.exe"
$targetExe = Join-Path $cleanTargetDir "nordarch.exe"
$sourceAppExe = Join-Path $repoRoot "target\release\nordarch-app.exe"
$targetAppExe = Join-Path $cleanTargetDir "nordarch-app.exe"

function Normalize-PathEntry([string]$entry) {
    if ([string]::IsNullOrWhiteSpace($entry)) { return "" }
    $trimmed = $entry.Trim()
    if ($trimmed.Length -gt 3) {
        return $trimmed.TrimEnd('\', '/')
    }
    return $trimmed
}

function Test-PathEntryPresent([string]$pathList, [string]$dir) {
    if ([string]::IsNullOrWhiteSpace($pathList)) { return $false }
    $needle = Normalize-PathEntry $dir
    foreach ($item in ($pathList -split ';')) {
        if ((Normalize-PathEntry $item).Equals($needle, [System.StringComparison]::OrdinalIgnoreCase)) {
            return $true
        }
    }
    return $false
}

# 1. Bygg release-binär om inte -SkipBuild angivits
if (-not $SkipBuild) {
    if ($DryRun) {
        Write-Host "[DryRun] Skulle bygga release-binär i ${repoRoot}: cargo build --release --quiet (CARGO_HOME=$env:CARGO_HOME)" -ForegroundColor Yellow
    } else {
        Write-Host "Bygger NordArch (release)..." -ForegroundColor Cyan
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
    }
} else {
    Write-Host "Hoppar över bygge (-SkipBuild)." -ForegroundColor Cyan
}

# 2. Kontrollera och kopiera nordarch.exe samt nordarch-app.exe
$sourceExists = Test-Path -LiteralPath $sourceExe
$sourceAppExists = Test-Path -LiteralPath $sourceAppExe
if ($DryRun) {
    $existsText = if ($sourceExists) { "finns" } else { "saknas ännu" }
    $appExistsText = if ($sourceAppExists) { "finns" } else { "saknas ännu" }
    Write-Host "[DryRun] Källa: $sourceExe ($existsText)" -ForegroundColor Yellow
    Write-Host "[DryRun] Källa: $sourceAppExe ($appExistsText)" -ForegroundColor Yellow
    Write-Host "[DryRun] Skulle skapa mapp (om saknas) och kopiera till: $targetExe samt $targetAppExe" -ForegroundColor Yellow
} else {
    if (-not $sourceExists) {
        throw "Hittade inte release-binären: $sourceExe (kör utan -SkipBuild för att bygga först)."
    }
    if (-not (Test-Path -LiteralPath $cleanTargetDir)) {
        New-Item -ItemType Directory -Path $cleanTargetDir -Force | Out-Null
    }
    Copy-Item -LiteralPath $sourceExe -Destination $targetExe -Force
    Write-Host "Kopierade: $targetExe" -ForegroundColor Green
    if ($sourceAppExists) {
        Copy-Item -LiteralPath $sourceAppExe -Destination $targetAppExe -Force
        Write-Host "Kopierade: $targetAppExe" -ForegroundColor Green
    }
}

if ($CreateShortcut) {
    $programsDir = [Environment]::GetFolderPath("Programs")
    $lnkPath = Join-Path $programsDir "NordArch.lnk"
    if ($DryRun) {
        Write-Host "[DryRun] Skulle skapa Startmeny-genväg: $lnkPath -> $targetAppExe" -ForegroundColor Yellow
    } elseif (Test-Path -LiteralPath $targetAppExe) {
        $shell = New-Object -ComObject WScript.Shell
        $sc = $shell.CreateShortcut($lnkPath)
        $sc.TargetPath = $targetAppExe
        $sc.WorkingDirectory = $cleanTargetDir
        $sc.IconLocation = "$targetAppExe,0"
        $sc.Description = "NordArch — Stadsplan för kodarkitektur"
        $sc.Save()
        Write-Host "Skapade Startmeny-genväg: $lnkPath" -ForegroundColor Green
    }
}

# 3. Uppdatera användarens PATH idempotent
if (-not $NoPathUpdate) {
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $inUserPath = Test-PathEntryPresent $userPath $cleanTargetDir
    if ($DryRun) {
        if ($inUserPath) {
            Write-Host "[DryRun] Användarens PATH innehåller redan: $cleanTargetDir" -ForegroundColor Yellow
        } else {
            Write-Host "[DryRun] Skulle lägga till i användarens PATH: $cleanTargetDir" -ForegroundColor Yellow
        }
    } else {
        if (-not $inUserPath) {
            $newUserPath = if ([string]::IsNullOrWhiteSpace($userPath)) {
                $cleanTargetDir
            } else {
                $userPath.TrimEnd(';') + ";" + $cleanTargetDir
            }
            [Environment]::SetEnvironmentVariable("Path", $newUserPath, "User")
            Write-Host "La till i användarens PATH: $cleanTargetDir" -ForegroundColor Cyan
        } else {
            Write-Host "Användarens PATH innehåller redan: $cleanTargetDir" -ForegroundColor DarkGray
        }
        if (-not (Test-PathEntryPresent $env:Path $cleanTargetDir)) {
            $env:Path = if ([string]::IsNullOrWhiteSpace($env:Path)) {
                $cleanTargetDir
            } else {
                $env:Path.TrimEnd(';') + ";" + $cleanTargetDir
            }
        }
    }
} else {
    Write-Host "Hoppar över PATH-uppdatering (-NoPathUpdate)." -ForegroundColor Cyan
}

# 4. Kvitto
if ($DryRun) {
    Write-Host "[DryRun] Klart — inga filer eller PATH-poster ändrades." -ForegroundColor Green
    exit 0
}

$global:LASTEXITCODE = 0
$versionOut = (& $targetExe --version | Out-String).Trim()
if ($LASTEXITCODE -ne 0) {
    throw "Kunde inte köra '$targetExe --version' (exitkod $LASTEXITCODE)."
}
Write-Host "Klart! Installerad version: $versionOut ($targetExe)" -ForegroundColor Green
