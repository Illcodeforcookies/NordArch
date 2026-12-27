# Fail-closed commit gate powered by NordArch (standalone CLI/CI or PreToolUse hook via -HookMode).
param(
    [string]$RepoRoot = "",
    [string]$BaseBranch = "main",
    [switch]$HookMode
)

[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$ErrorActionPreference = "Stop"

function Exit-Hook([string]$decision, [string]$reason = "") {
    if ([string]::IsNullOrWhiteSpace($reason)) {
        Write-Output (@{ decision = $decision } | ConvertTo-Json -Compress)
    } else {
        Write-Output (@{ decision = $decision; reason = $reason } | ConvertTo-Json -Compress)
    }
    exit 0
}

function Fail-Gate([string]$message) {
    if ($HookMode) { Exit-Hook "deny" $message }
    Write-Error $message
    exit 1
}

if ([string]::IsNullOrWhiteSpace($RepoRoot)) {
    $RepoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
}

if ($HookMode) {
    $raw = [Console]::In.ReadToEnd()
    if ([string]::IsNullOrWhiteSpace($raw)) {
        Exit-Hook "deny" "NordArch commit gate received empty hook input."
    }
    try {
        $payload = $raw | ConvertFrom-Json
        $cmd = [string]$payload.toolCall.args.CommandLine
    } catch {
        Exit-Hook "deny" "NordArch commit gate failed to parse hook payload."
    }
    if ($cmd -notmatch '(?i)\bgit(?:\s+(?:-[^\s]+|--[^\s]+)(?:\s+(?:"[^"]+"|''[^'']+''|[^\s;&|]+))?)*\s+commit\b') {
        Exit-Hook "allow"
    }
    if ($cmd -cmatch '\b[Gg][Ii][Tt]\s+-C\s+(?:"([^"]+)"|''([^'']+)''|([^\s;&|]+))') {
        $cDir = if ($Matches[1]) { $Matches[1] } elseif ($Matches[2]) { $Matches[2] } else { $Matches[3] }
        if (Test-Path -LiteralPath $cDir) { $RepoRoot = [System.IO.Path]::GetFullPath($cDir) }
    }
}

if (-not (Get-Command nordarch -ErrorAction SilentlyContinue)) {
    if ($env:ALLOW_MISSING_NORDARCH -eq "1") {
        if ($HookMode) { Exit-Hook "allow" }
        Write-Warning "nordarch not found in PATH (bypassed via ALLOW_MISSING_NORDARCH=1)."
        exit 0
    }
    Fail-Gate "FAIL-CLOSED: 'nordarch' is missing from PATH. Install nordarch or set ALLOW_MISSING_NORDARCH=1 explicitly."
}

$prevEap = $ErrorActionPreference
Push-Location $RepoRoot
try {
    $ErrorActionPreference = "Continue"
    $diffRaw = (& nordarch diff --base $BaseBranch --strict --json 2>&1 | Out-String)
    $diffCode = $LASTEXITCODE
    if ($diffCode -ne 0) {
        Fail-Gate "nordarch diff --base $BaseBranch --strict failed (exit=$diffCode):`n$diffRaw"
    }

    $reviewRaw = (& nordarch review --base $BaseBranch --strict --json 2>&1 | Out-String)
    $reviewCode = $LASTEXITCODE
    if ($reviewCode -ne 0) {
        Fail-Gate "nordarch review --base $BaseBranch --strict failed (exit=$reviewCode):`n$reviewRaw"
    }

    $checkRaw = (& nordarch check --root $RepoRoot --no-cache --json 2>&1 | Out-String)
    $checkCode = $LASTEXITCODE
    $ErrorActionPreference = $prevEap

    if ($checkCode -notin @(0, 1)) {
        Fail-Gate "nordarch check --no-cache --json exited unexpectedly ($checkCode):`n$checkRaw"
    }
    try {
        $checkJson = $checkRaw | ConvertFrom-Json
    } catch {
        Fail-Gate "nordarch check --no-cache --json returned invalid JSON:`n$checkRaw"
    }
    if ($null -eq $checkJson -or $null -eq $checkJson.PSObject.Properties['red_count']) {
        Fail-Gate "nordarch check JSON is missing 'red_count'."
    }
    if ($null -eq $checkJson.PSObject.Properties['findings'] -or -not ($checkJson.findings -is [System.Array])) {
        Fail-Gate "nordarch check JSON is missing a valid 'findings' array."
    }

    $allReds = @($checkJson.findings | Where-Object { $_.severity -eq 'red' })
    if ([int]$checkJson.red_count -ne $allReds.Count) {
        Fail-Gate "Inconsistent nordarch JSON: red_count=$($checkJson.red_count) but findings has $($allReds.Count) red items."
    }
    if ($allReds.Count -gt 0) {
        $details = ($allReds | ForEach-Object { "[$($_.block_id)] $($_.rule): $($_.message)" }) -join "`n"
        Fail-Gate "Blocked: $($allReds.Count) red NordArch findings:`n$details"
    }
} finally {
    $ErrorActionPreference = $prevEap
    Pop-Location
}

if ($HookMode) { Exit-Hook "allow" }
exit 0
