# 1-klicks avinstallation för portabel NordArch-mapp (Windows PowerShell 5.1)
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
    if (-not [string]::IsNullOrWhiteSpace($userPath)) {
        $kept = @($userPath -split ';' | Where-Object {
            $n = Normalize-PathEntry $_
            $n -ne "" -and -not $n.Equals($needle, [System.StringComparison]::OrdinalIgnoreCase)
        })
        $newPath = $kept -join ';'
        if ($newPath -ne $userPath) {
            [Environment]::SetEnvironmentVariable("Path", $newPath, "User")
            Write-Host "Tog bort från användarens PATH: $appDir" -ForegroundColor Cyan
        } else {
            Write-Host "Hittade inte '$appDir' i användarens PATH." -ForegroundColor DarkGray
        }
    }
}

if (-not $NoShortcut) {
    $programsDir = [Environment]::GetFolderPath("Programs")
    $lnkPath = Join-Path $programsDir "NordArch.lnk"
    if (Test-Path -LiteralPath $lnkPath) {
        Remove-Item -LiteralPath $lnkPath -Force
        Write-Host "Tog bort Startmeny-genväg: $lnkPath" -ForegroundColor Green
    }
}

Write-Host "Klart! Du kan nu radera mappen '$appDir' manuellt om du vill ta bort programfilerna." -ForegroundColor Green
