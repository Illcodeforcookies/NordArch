# Säker Git-backup — NordArch
# Användning:
#   Första gången (koppla privat GitHub/GitLab-repo):
#     .\scripts\backup-git.ps1 -RemoteUrl "https://github.com/<användare>/<repo>.git" -Message "Initial backup"
#   Testkör utan att ändra något (visar exakt vilka filer som skulle tas med):
#     .\scripts\backup-git.ps1 -DryRun
#   Löpande backup efter milstolpe:
#     .\scripts\backup-git.ps1 -Message "Etapp 1 klar"
#   Valfri extra backup-fjärr (dubbel Git-backup):
#     .\scripts\backup-git.ps1 -BackupRemoteUrl "https://gitlab.com/<användare>/<repo>.git"
param(
    [string]$RemoteUrl = "",
    [string]$BackupRemoteUrl = "",
    [string]$Message = "",
    [string]$Branch = "",
    [switch]$DryRun
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

# --- PROJEKTANPASSNING: extra förbjudna mönster i Git ---
$extraForbiddenPattern = '(?i)(^|/)\.nordarch(/|$)'
# ---------------------------------------------------------

$alwaysForbiddenPattern = '(?i)(^|/)\.env($|\.)|(^|/)tests/data/lokal(/|$)|(^|/)secrets(/|$)|(^|/)logs(/|$)|(^|/)\.cache(/|$)|(^|/)user-settings\.json$|\.(bak|tmp|pem|key|p12|pfx|kdbx)$|(^|/)(id_rsa|id_ed25519|id_ecdsa|id_dsa|credentials\.json|secrets\.json|\.npmrc|\.pypirc)$'
$secretContentPatterns = @(
    @{ Label = "privat nyckel"; Pattern = ('-----BEG' + 'IN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----') },
    @{ Label = "GitHub-token"; Pattern = '\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,})\b' },
    @{ Label = "AWS-nyckel"; Pattern = '\bAKIA[0-9A-Z]{16}\b' },
    @{ Label = "API-hemlighet"; Pattern = '\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b' }
)
$binaryExts = @(".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif", ".ico", ".pdf", ".zip", ".gz", ".tar", ".7z", ".exe", ".dll", ".so", ".dylib", ".woff", ".woff2", ".ttf", ".otf", ".mp4", ".wav", ".bin", ".db", ".sqlite", ".sqlite3")

function Find-GitExe {
    $cmd = Get-Command git -ErrorAction SilentlyContinue
    if ($cmd) { return $cmd.Source }
    $candidates = @(
        "C:\Program Files\Git\cmd\git.exe",
        "C:\Program Files\Git\bin\git.exe",
        "C:\Program Files (x86)\Git\cmd\git.exe",
        "D:\Git\cmd\git.exe"
    )
    foreach ($p in $candidates) {
        if (Test-Path $p) { return $p }
    }
    throw "Hittade inte Git på datorn. Installera Git for Windows och kör skriptet igen."
}

function Invoke-Git {
    param([string[]]$GitArgs)
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        & $script:GitExe -c "safe.directory=$script:SafeRoot" -C $root @GitArgs
        $code = $LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $prev
    }
    if ($code -ne 0) {
        throw "Git-kommando misslyckades (kod $code): git $($GitArgs -join ' ')"
    }
}

function Get-GitOutput {
    param([string[]]$GitArgs)
    $prev = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $out = & $script:GitExe -c "safe.directory=$script:SafeRoot" -C $root @GitArgs 2>$null
        $code = $LASTEXITCODE
    }
    finally {
        $ErrorActionPreference = $prev
    }
    return [PSCustomObject]@{ ExitCode = $code; Lines = @($out) }
}

function Test-IsForbiddenBackupPath([string]$relPath) {
    if ([string]::IsNullOrWhiteSpace($relPath)) { return $false }
    $normalized = $relPath.Replace('\', '/').TrimStart('/')
    if ($normalized -match '(?i)(^|/)\.env\.(example|template|sample)$') { return $false }
    if ($normalized -match $alwaysForbiddenPattern) { return $true }
    if (-not [string]::IsNullOrWhiteSpace($extraForbiddenPattern) -and $normalized -match $extraForbiddenPattern) {
        return $true
    }
    return $false
}

function Assert-FileSafeForGit([string]$relPath) {
    if (Test-IsForbiddenBackupPath $relPath) {
        throw "STOPP! Förbjuden/känslig fil hittades och släpps INTE in i Git: $relPath"
    }
    $full = Join-Path $root ($relPath.Replace('/', '\'))
    if (-not (Test-Path -LiteralPath $full -PathType Leaf)) { return }
    $ext = [System.IO.Path]::GetExtension($full).ToLowerInvariant()
    $fi = Get-Item -LiteralPath $full -ErrorAction SilentlyContinue
    if ($fi -and $fi.Length -le 2097152 -and ($binaryExts -notcontains $ext)) {
        $txt = [System.IO.File]::ReadAllText($full, [System.Text.Encoding]::UTF8)
        foreach ($sp in $secretContentPatterns) {
            if ([regex]::IsMatch($txt, $sp.Pattern)) {
                throw "STOPP! Inbäddad hemlighet ($($sp.Label)) hittades i '$relPath' och släpps INTE in i Git."
            }
        }
    }
}

function Get-PorcelainCandidatePaths([string[]]$statusLines) {
    $found = New-Object System.Collections.Generic.List[string]
    foreach ($line in $statusLines) {
        if ($line.Length -lt 4) { continue }
        $xy = $line.Substring(0, 2)
        if ($xy -match '^(?:D | D|DD)$') { continue }
        $body = $line.Substring(3).Trim()
        if ($body -match ' -> ') {
            $found.Add((($body -split ' -> ')[-1]).Trim().Trim('"'))
        } else {
            $found.Add($body.Trim('"'))
        }
    }
    return @($found)
}

$script:GitExe = Find-GitExe
$script:SafeRoot = ($root -replace '\\', '/')
Write-Host "Använder Git: $script:GitExe" -ForegroundColor Cyan

# -DryRun ska aldrig mutera global Git-konfiguration, skapa repo eller ändra remotes
if ($DryRun) {
    Write-Host "`n=== DRY RUN (skrivskyddad — inget initieras, sparas eller pushas) ===" -ForegroundColor Yellow
    if (Test-Path (Join-Path $root ".git")) {
        $stRes = Get-GitOutput @("-c", "core.quotepath=false", "status", "--short", "--untracked-files=all")
        if ($stRes.ExitCode -ne 0) { throw "Kunde inte läsa git status i $root." }
        foreach ($p in (Get-PorcelainCandidatePaths $stRes.Lines)) { Assert-FileSafeForGit $p }
        if ($stRes.Lines.Count -eq 0) {
            Write-Host "Inga ändringar att backa upp." -ForegroundColor Green
        } else {
            $stRes.Lines | ForEach-Object { Write-Host $_ }
            Write-Host "`nTotalt antal poster: $($stRes.Lines.Count). Säkerhetskontrollen mot hemligheter/kunddata: OK." -ForegroundColor Green
        }
    } else {
        $diskFiles = @(Get-ChildItem -Path $root -Recurse -Force -File |
            Where-Object { $_.FullName -notmatch '\\(\.git|bin|obj|node_modules|dist|build|target|\.venv|venv|__pycache__|\.nordarch)\\' })
        foreach ($f in $diskFiles) {
            $rel = $f.FullName.Substring($root.Length + 1).Replace('\', '/')
            Assert-FileSafeForGit $rel
        }
        Write-Host "Inget .git-repo ännu (skapas först utan -DryRun). Skannade $($diskFiles.Count) filer: Säkerhetskontroll OK." -ForegroundColor Green
    }
    exit 0
}

# Säkerställ att flyttbar disk (exFAT/USB) alltid godkänns av Git
$safeDirs = (Get-GitOutput @("config", "--global", "--get-all", "safe.directory")).Lines
if (-not ($safeDirs -contains $script:SafeRoot)) {
    Invoke-Git @("config", "--global", "--add", "safe.directory", $script:SafeRoot)
}

$initBranch = if ([string]::IsNullOrWhiteSpace($Branch)) { "main" } else { $Branch }
if (-not (Test-Path (Join-Path $root ".git"))) {
    Write-Host "Initierar nytt lokalt Git-repo på branch '$initBranch'..." -ForegroundColor Cyan
    Invoke-Git @("init", "-b", $initBranch)
}

$existingRemotes = (Get-GitOutput @("remote")).Lines
if (-not [string]::IsNullOrWhiteSpace($RemoteUrl)) {
    if ($existingRemotes -contains "origin") { Invoke-Git @("remote", "set-url", "origin", $RemoteUrl) }
    else { Invoke-Git @("remote", "add", "origin", $RemoteUrl) }
    Write-Host "Kopplad 'origin' -> $RemoteUrl" -ForegroundColor Green
}
if (-not [string]::IsNullOrWhiteSpace($BackupRemoteUrl)) {
    if ($existingRemotes -contains "backup") { Invoke-Git @("remote", "set-url", "backup", $BackupRemoteUrl) }
    else { Invoke-Git @("remote", "add", "backup", $BackupRemoteUrl) }
    Write-Host "Kopplad extra 'backup' -> $BackupRemoteUrl" -ForegroundColor Green
}

$stRes = Get-GitOutput @("-c", "core.quotepath=false", "status", "--short", "--untracked-files=all")
if ($stRes.ExitCode -ne 0) { throw "Kunde inte läsa git status i $root." }
foreach ($p in (Get-PorcelainCandidatePaths $stRes.Lines)) { Assert-FileSafeForGit $p }

Invoke-Git @("add", "--all")

$staged = (Get-GitOutput @("-c", "core.quotepath=false", "diff", "--cached", "--name-only")).Lines
$badStaged = New-Object System.Collections.Generic.List[string]
foreach ($f in $staged) {
    try { Assert-FileSafeForGit $f } catch { $badStaged.Add("$f ($($_.Exception.Message))") }
}
if ($badStaged.Count -gt 0) {
    $hasHead = ((Get-GitOutput @("rev-parse", "--verify", "HEAD")).ExitCode -eq 0)
    foreach ($f in $staged) {
        if ($hasHead) { [void](Get-GitOutput @("reset", "HEAD", "--", $f)) }
        else { [void](Get-GitOutput @("rm", "--cached", "-f", "--", $f)) }
    }
    throw "STOPP! Förbjudna filer/hemligheter fastnade i staging-skyddet och avstageades: $($badStaged -join '; ')"
}

if ($staged.Count -gt 0) {
    $gitName = ((Get-GitOutput @("config", "--get", "user.name")).Lines -join "").Trim()
    $gitEmail = ((Get-GitOutput @("config", "--get", "user.email")).Lines -join "").Trim()
    if ([string]::IsNullOrWhiteSpace($gitName) -or [string]::IsNullOrWhiteSpace($gitEmail)) {
        throw "Git saknar namn/e-post på denna dator. Kör en gång: git config --global user.name `"Ditt Namn`" och git config --global user.email `"din@epost.se`""
    }
    if ([string]::IsNullOrWhiteSpace($Message)) {
        $Message = "Backup $(Get-Date -Format 'yyyy-MM-dd HH:mm')"
    }
    Write-Host "Sparar commit ($($staged.Count) ändrade filer): $Message" -ForegroundColor Cyan
    Invoke-Git @("commit", "-m", $Message)
} else {
    Write-Host "Inga nya lokala ändringar att committa." -ForegroundColor Yellow
}

$activeBranch = ((Get-GitOutput @("rev-parse", "--abbrev-ref", "HEAD")).Lines -join "").Trim()
$pushBranch = if (-not [string]::IsNullOrWhiteSpace($Branch)) { $Branch } elseif (-not [string]::IsNullOrWhiteSpace($activeBranch) -and $activeBranch -ne "HEAD") { $activeBranch } else { "main" }

$remotes = (Get-GitOutput @("remote")).Lines
if ($remotes -contains "origin") {
    Write-Host "Pushar backup till 'origin' ($pushBranch)..." -ForegroundColor Cyan
    Invoke-Git @("push", "-u", "origin", $pushBranch)
    Write-Host "Backup till 'origin' klar!" -ForegroundColor Green
} else {
    Write-Host "Ingen 'origin'-fjärr kopplad ännu. Kör med -RemoteUrl `"https://github.com/<användare>/<repo>.git`" för att ladda upp." -ForegroundColor Yellow
}
if ($remotes -contains "backup") {
    Write-Host "Pushar dubbel-backup till 'backup' ($pushBranch)..." -ForegroundColor Cyan
    Invoke-Git @("push", "backup", $pushBranch)
    Write-Host "Dubbel-backup till 'backup' klar!" -ForegroundColor Green
}
