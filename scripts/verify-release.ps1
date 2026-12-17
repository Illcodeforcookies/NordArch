# 1-klicks Release-verifiering — NordArch
# Kör filstorlekskontroll (<= 600 rader), nyckel-/hemlighetsskydd, UTF-8 mojibake-kontroll
# samt projektets konfigurerade bygg-, test- och startkontroll.
param(
    [switch]$SkipSmokeTest
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot

# Håll Cargo-cache på D:\ (aldrig C:\ i onödan)
if ([string]::IsNullOrWhiteSpace($env:CARGO_HOME)) {
    $env:CARGO_HOME = "D:\.cargo"
}

# --- PROJEKTANPASSNING (Etapp 1 aktiverad) ---
$buildCommand = {
    cargo clippy --all-targets -- -D warnings
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    cargo build --release --quiet
}
$testCommand = { cargo test }
# Aktiveras i Etapp 3: $extraTestCommand = { .\target\release\nordarch.exe check --strict }
$extraTestCommand = $null
$smokeTestCommand = {
    $exe = Join-Path $root "target\release\nordarch.exe"
    if (-not (Test-Path -LiteralPath $exe)) { throw "Saknar release-binär: $exe" }
    $times = New-Object System.Collections.Generic.List[double]
    $lastOut = ""
    for ($i = 0; $i -lt 3; $i++) {
        $sw = [System.Diagnostics.Stopwatch]::StartNew()
        $rawOut = & $exe --version
        $sw.Stop()
        if ($LASTEXITCODE -ne 0) { throw "nordarch.exe --version misslyckades med kod $LASTEXITCODE" }
        $lastOut = ($rawOut | Out-String).Trim()
        if ($lastOut -notmatch '^nordarch \d+\.\d+\.\d+$') { throw "Oväntad --version-utdata: '$lastOut'" }
        $times.Add([Math]::Round($sw.Elapsed.TotalMilliseconds, 2))
    }
    $sorted = @($times | Sort-Object)
    $medianMs = $sorted[1]
    Write-Host "Release CLI: '$lastOut' median $medianMs ms (körningar: $($times -join ', ') ms; gräns < 50 ms)" -ForegroundColor Cyan
    if ($medianMs -ge 50.0) { throw "CLI-svarstid $medianMs ms överskred 50 ms-gränsen." }
}

$maxSourceLines = 600
$sourceExtensions = @(
    "*.rs", "*.html", "*.css", "*.js", "*.mjs",
    "*.cs", "*.axaml", "*.xaml",
    "*.ts", "*.tsx", "*.jsx", "*.vue", "*.svelte",
    "*.py", "*.go", "*.java", "*.kt", "*.swift",
    "*.cpp", "*.c", "*.h", "*.hpp",
    "*.ps1", "*.sh"
)
$checkedDirs = @("src", "ui", "tests", "scripts")
# -----------------------------------------------------------

function Invoke-ConfiguredStep([string]$title, [scriptblock]$action) {
    Write-Host "`n=== $title ===" -ForegroundColor Cyan
    if ($null -eq $action) {
        Write-Host "Ej konfigurerat ännu (hoppas över)." -ForegroundColor Yellow
        return
    }
    Push-Location $root
    try {
        $global:LASTEXITCODE = 0
        & $action
        if ($LASTEXITCODE -and $LASTEXITCODE -ne 0) {
            throw "Steget '$title' misslyckades (exitkod $LASTEXITCODE)."
        }
    } finally {
        Pop-Location
    }
    Write-Host "OK: $title" -ForegroundColor Green
}

Invoke-ConfiguredStep "1/6 BYGG (0 varningar krav)" $buildCommand
Invoke-ConfiguredStep "2/6 TESTER" $testCommand
Invoke-ConfiguredStep "3/6 EXTRA TESTER (t.ex. nordarch check --strict / UI-klick)" $extraTestCommand

Write-Host "`n=== 4/6 FILSTORLEKSKONTROLL (max $maxSourceLines rader per käll-, UI-, test- och skriptfil) ===" -ForegroundColor Cyan
$checkedFiles = @()
foreach ($relDir in $checkedDirs) {
    $dirPath = Join-Path $root $relDir
    if (Test-Path $dirPath) {
        $checkedFiles += @(Get-ChildItem -Recurse -File -Path $dirPath -Include $sourceExtensions |
            Where-Object {
                $rel = "\" + $_.FullName.Substring($root.Length + 1)
                $rel -notmatch '(?i)\\(bin|obj|node_modules|dist|build|target|vendor|third_party|\.venv|venv|__pycache__|\.nordarch)\\'
            })
    }
}
if ($checkedFiles.Count -gt 0) {
    $tooBig = @($checkedFiles |
        ForEach-Object {
            [PSCustomObject]@{
                Lines = @([System.IO.File]::ReadAllLines($_.FullName, [System.Text.Encoding]::UTF8)).Count
                File  = $_.FullName.Substring($root.Length + 1)
            }
        } |
        Where-Object { $_.Lines -gt $maxSourceLines })
    if ($tooBig.Count -gt 0) {
        $tooBig | Format-Table -AutoSize
        throw "En eller flera käll-, UI-, test- eller skriptfiler överstiger $maxSourceLines rader."
    }
    Write-Host "OK: Alla $($checkedFiles.Count) egna käll-, UI-, test- och skriptfiler är <= $maxSourceLines rader." -ForegroundColor Green
} else {
    Write-Host "Inga käll-, UI-, test- eller skriptfiler ännu (hoppas över)." -ForegroundColor Yellow
}

Write-Host "`n=== 5/6 SÄKERHET & TECKENKODNING (0 nycklar/tokens, 0 mojibake) ===" -ForegroundColor Cyan
$secretKeys = @(Get-ChildItem -Recurse -Force -File -Path $root -Include "*.pem", "*.key", "*.p12", "*.pfx", "*.kdbx", "id_rsa", "id_ed25519", "id_ecdsa", "id_dsa", "credentials.json", "secrets.json", ".npmrc", ".pypirc" -ErrorAction SilentlyContinue |
    Where-Object {
        $rel = "\" + $_.FullName.Substring($root.Length + 1)
        $rel -notmatch '(?i)\\(\.git|bin|obj|node_modules|dist|build|target|\.venv|venv|\.nordarch)\\'
    })
if ($secretKeys.Count -gt 0) {
    $secretKeys | ForEach-Object { Write-Host "FÖRBJUDEN FIL: $($_.FullName)" -ForegroundColor Red }
    throw "Hittade privata nyckel- eller hemlighetsfiler i repot."
}

# Lokala .env-filer som ignoreras av .gitignore tillåts under utveckling, men spårade eller oignorerade .env stoppas
if ((Test-Path (Join-Path $root ".git")) -and (Get-Command git -ErrorAction SilentlyContinue)) {
    $prevEap = $ErrorActionPreference
    $ErrorActionPreference = "Continue"
    try {
        $tracked = @(& git -C $root -c core.quotepath=false ls-files 2>$null)
        $unignored = @(& git -C $root -c core.quotepath=false status --porcelain --ignored=no --untracked-files=all 2>$null |
            ForEach-Object { if ($_.Length -ge 4 -and $_.Substring(0, 2) -notmatch '^(?:D | D|DD)$') { (($_.Substring(3).Trim() -split ' -> ')[-1]).Trim().Trim('"') } })
    } finally {
        $ErrorActionPreference = $prevEap
    }
    $exposedEnv = @(@($tracked + $unignored) | Sort-Object -Unique | Where-Object {
        $_ -and ($_ -replace '\\', '/') -match '(?i)(^|/)\.env($|\.)' -and ($_ -replace '\\', '/') -notmatch '(?i)(^|/)\.env\.(example|template|sample)$'
    })
    if ($exposedEnv.Count -gt 0) {
        $exposedEnv | ForEach-Object { Write-Host "EXPONERAD .ENV I GIT: $_" -ForegroundColor Red }
        throw "Hittade spårade eller oignorerade .env-filer i Git: $($exposedEnv -join ', ')"
    }
}

$scanFiles = New-Object System.Collections.Generic.List[System.IO.FileInfo]
$seenPaths = New-Object System.Collections.Generic.HashSet[string]([System.StringComparer]::OrdinalIgnoreCase)
foreach ($f in $checkedFiles) {
    if ($seenPaths.Add($f.FullName)) { $scanFiles.Add($f) }
}
foreach ($extraDir in @("docs", ".agents")) {
    $ep = Join-Path $root $extraDir
    if (Test-Path $ep) {
        foreach ($f in @(Get-ChildItem -Recurse -File -Path $ep -Include "*.md", "*.ps1", "*.json")) {
            if ($seenPaths.Add($f.FullName)) { $scanFiles.Add($f) }
        }
    }
}
foreach ($f in @(Get-ChildItem -File -Path $root -Filter "*.md")) {
    if ($seenPaths.Add($f.FullName)) { $scanFiles.Add($f) }
}

# Täcker både Latin-1- och Windows-1252-korrumperad UTF-8 (inkl. Å/Ä/Ö/å/ä/ö/pilar/citat) samt U+FFFD
$mojibakeRx = [regex]'(?:\u00C3[\u0084\u0085\u0096\u00A4\u00A5\u00B6\u00A9\u201E\u2026\u2013\u2030]|\u00E2\u2020[\u2019\u201D]|\u00E2\u20AC[\u201C\u201D\u00A2\u2013\u2014]|\uFFFD)'
$secretContentPatterns = @(
    @{ Label = "privat nyckel"; Pattern = ('-----BEG' + 'IN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----') },
    @{ Label = "GitHub-token"; Pattern = '\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,})\b' },
    @{ Label = "AWS-nyckel"; Pattern = '\bAKIA[0-9A-Z]{16}\b' },
    @{ Label = "API-hemlighet"; Pattern = '\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b' }
)
$mojibakeHits = New-Object System.Collections.Generic.List[string]
$secretHits = New-Object System.Collections.Generic.List[string]
foreach ($f in $scanFiles) {
    $rel = $f.FullName.Substring($root.Length + 1)
    $text = [System.IO.File]::ReadAllText($f.FullName, [System.Text.Encoding]::UTF8)
    if ($mojibakeRx.IsMatch($text)) {
        $mojibakeHits.Add($rel)
    }
    foreach ($sp in $secretContentPatterns) {
        if ([regex]::IsMatch($text, $sp.Pattern)) {
            $secretHits.Add("$rel ($($sp.Label))")
        }
    }
}
if ($secretHits.Count -gt 0) {
    throw "Hittade inbäddade hemligheter i: $($secretHits -join ', ')"
}
if ($mojibakeHits.Count -gt 0) {
    throw "Hittade UTF-8 mojibake (trasiga svenska tecken/pilar) i: $($mojibakeHits -join ', ')"
}
Write-Host "OK: 0 hemligheter och 0 mojibake-träffar i $($scanFiles.Count) skannade filer." -ForegroundColor Green

if (-not $SkipSmokeTest) {
    Invoke-ConfiguredStep "6/6 STARTKONTROLL & LOGGVERIFIERING" $smokeTestCommand
}

Write-Host "`n=== RELEASE-KVITTO: GODKÄND ===" -ForegroundColor Green
