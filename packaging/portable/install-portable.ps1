# 1-klicks installation för portabel NordArch-mapp (Windows PowerShell 5.1)
param(
    [switch]$NoPathUpdate,
    [switch]$NoShortcut
)

Set-StrictMode -Version Latest
$ErrorActionPreference = "Stop"

$appDir = $PSScriptRoot
if ($appDir.Length -gt 3) {
    $appDir = $appDir.TrimEnd('\', '/')
}
$cliExe = Join-Path $appDir "nordarch.exe"
$appExe = Join-Path $appDir "nordarch-app.exe"

if (-not (Test-Path -LiteralPath $cliExe) -or -not (Test-Path -LiteralPath $appExe)) {
    throw "Hittade inte nordarch.exe och nordarch-app.exe i $appDir."
}

function Normalize-PathEntry([string]$entry) {
    if ([string]::IsNullOrWhiteSpace($entry)) { return "" }
    $trimmed = $entry.Trim()
    if ($trimmed.Length -gt 3) {
        return $trimmed.TrimEnd('\', '/')
    }
    return $trimmed
}

if (-not $NoPathUpdate) {
    $userPath = [Environment]::GetEnvironmentVariable("Path", "User")
    $needle = Normalize-PathEntry $appDir
    $present = $false
    if (-not [string]::IsNullOrWhiteSpace($userPath)) {
        foreach ($item in ($userPath -split ';')) {
            if ((Normalize-PathEntry $item).Equals($needle, [System.StringComparison]::OrdinalIgnoreCase)) {
                $present = $true
                break
            }
        }
    }
    if (-not $present) {
        $newPath = if ([string]::IsNullOrWhiteSpace($userPath)) {
            $appDir
        } else {
            $userPath.TrimEnd(';') + ";" + $appDir
        }
        [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
        Write-Host "La till i användarens PATH: $appDir" -ForegroundColor Cyan
    } else {
        Write-Host "Användarens PATH innehåller redan: $appDir" -ForegroundColor DarkGray
    }
}

if (-not $NoShortcut) {
    $programsDir = [Environment]::GetFolderPath("Programs")
    $lnkPath = Join-Path $programsDir "NordArch.lnk"
    $shell = New-Object -ComObject WScript.Shell
    $sc = $shell.CreateShortcut($lnkPath)
    $sc.TargetPath = $appExe
    $sc.WorkingDirectory = $appDir
    $sc.IconLocation = "$appExe,0"
    $sc.Description = "NordArch — Stadsplan för kodarkitektur"
    $sc.Save()
    Write-Host "Skapade Startmeny-genväg: $lnkPath" -ForegroundColor Green
}

$versionOut = (& $cliExe --version | Out-String).Trim()
Write-Host "Klart! NordArch installerad från: $appDir ($versionOut)" -ForegroundColor Green
Write-Host "Tips: Starta om terminalen om 'nordarch' inte hittas direkt." -ForegroundColor Yellow
