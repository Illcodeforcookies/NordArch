param([string]$EventName = "")
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()

if ([string]::IsNullOrWhiteSpace($raw)) {
    if ($EventName -eq "Stop") { Write-Output '{}'; exit 0 }
    Write-Output '{"decision":"deny","reason":"Kvalitetskontrollen fick tom indata."}'
    exit 0
}

# --- PROJEKTANPASSNING — NordArch (Etapp 1 aktiverad) ---
$testExe = "cargo"
$testArgs = @("test", "--quiet")
$preCommitArgs = @("test", "--quiet")
$watchedPaths = @("src", "ui", "tests", "Cargo.toml", "docs/arch.json")
$extraEnv = @{ CARGO_HOME = "D:\.cargo" }
# --------------------------------------------------------

$repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)

function Invoke-QualityCheck([string[]]$runArgs, [string]$workDir) {
    foreach ($kv in $extraEnv.GetEnumerator()) {
        Set-Item -Path ("Env:" + $kv.Key) -Value $kv.Value
    }
    Push-Location $workDir
    try {
        $global:LASTEXITCODE = 0
        $out = & $testExe @runArgs 2>&1
        $code = $LASTEXITCODE
    } finally {
        Pop-Location
    }
    return [PSCustomObject]@{
        ExitCode = $code
        Tail     = (($out | Select-Object -Last 8) | Out-String).Trim()
    }
}

function Get-GitTargetRepo([string]$segment, [string]$fallbackRoot) {
    $cMatch = [regex]::Match($segment, '(?i)\bgit\s+(?:(?:-c\s+(?:"[^"]+"|''[^'']+''|\S+)\s+)*)-C\s+(?:"([^"]+)"|''([^'']+)''|(\S+))')
    if ($cMatch.Success) {
        $cand = if ($cMatch.Groups[1].Success) { $cMatch.Groups[1].Value } elseif ($cMatch.Groups[2].Success) { $cMatch.Groups[2].Value } else { $cMatch.Groups[3].Value }
        if ($cand -and (Test-Path -LiteralPath $cand)) { return $cand }
    }
    return $fallbackRoot
}

try {
    $payload = $raw | ConvertFrom-Json
    $ev = if ($EventName) { $EventName } else { [string]$payload.hookEventName }

    # Om inget testkommando är konfigurerat ännu (t.ex. före Etapp 1): släpp igenom rent
    if ([string]::IsNullOrWhiteSpace($testExe)) {
        if ($ev -eq "Stop") { Write-Output '{}'; exit 0 }
        Write-Output '{"decision":"allow"}'
        exit 0
    }

    if ($ev -eq "Stop") {
        if ($payload.continuationActive -eq $true -or ($payload.terminationReason -and $payload.terminationReason -ne "NO_TOOL_CALL")) {
            Write-Output '{}'
            exit 0
        }

        $changed = $false
        $usedFallbackMarker = $false
        $marker = Join-Path $repoRoot ".agents\hooks\.last-stop-check"
        if ((Test-Path (Join-Path $repoRoot ".git")) -and (Get-Command git -ErrorAction SilentlyContinue)) {
            $existingWatched = @($watchedPaths | Where-Object { Test-Path (Join-Path $repoRoot $_) })
            if ($existingWatched.Count -gt 0) {
                $st = & git -C $repoRoot status --porcelain -- @existingWatched 2>$null
                $changed = ($st | Measure-Object).Count -gt 0
            }
        } else {
            $usedFallbackMarker = $true
            $since = if (Test-Path $marker) { (Get-Item $marker).LastWriteTimeUtc } else { [DateTime]::UtcNow.AddMinutes(-10) }
            foreach ($wp in $watchedPaths) {
                $fullWp = Join-Path $repoRoot $wp
                if (-not (Test-Path -LiteralPath $fullWp)) { continue }
                if (Test-Path -LiteralPath $fullWp -PathType Leaf) {
                    if ((Get-Item -LiteralPath $fullWp).LastWriteTimeUtc -gt $since) { $changed = $true; break }
                } else {
                    $hits = Get-ChildItem -LiteralPath $fullWp -Recurse -File | Where-Object { $_.LastWriteTimeUtc -gt $since }
                    if (($hits | Measure-Object).Count -gt 0) { $changed = $true; break }
                }
            }
        }

        if (-not $changed) {
            Write-Output '{}'
            exit 0
        }

        $res = Invoke-QualityCheck $testArgs $repoRoot
        if ($res.ExitCode -ne 0) {
            Write-Output (@{ decision = "continue"; reason = "Kvalitetstester föll efter senaste kodändring. Åtgärda innan avslut:`n$($res.Tail)" } | ConvertTo-Json -Compress)
            exit 0
        }
        if ($usedFallbackMarker) {
            [System.IO.File]::WriteAllText($marker, [DateTime]::UtcNow.ToString("O"))
        }
        Write-Output '{}'
        exit 0
    }

    # PreToolUse på run_command
    $cmd = [string]$payload.toolCall.args.CommandLine
    $gitCommitRx = '(?i)\bgit(?:\s+(?:-C|-c)\s+(?:"[^"]+"|''[^'']+''|\S+))*\s+commit\b'
    foreach ($seg in @($cmd -split '[;\r\n&|]+')) {
        $s = $seg.Trim()
        if ($s -match $gitCommitRx) {
            $targetRepo = Get-GitTargetRepo $s $repoRoot
            $argsToRun = if ($preCommitArgs.Count -gt 0) { $preCommitArgs } else { $testArgs }
            $res = Invoke-QualityCheck $argsToRun $targetRepo
            if ($res.ExitCode -ne 0) {
                Write-Output (@{ decision = "deny"; reason = "Kvalitetstester föll före commit i '$targetRepo':`n$($res.Tail)" } | ConvertTo-Json -Compress)
                exit 0
            }
        }
    }
    Write-Output '{"decision":"allow"}'
} catch {
    if ($EventName -eq "Stop") { Write-Output '{}'; exit 0 }
    Write-Output '{"decision":"deny","reason":"Kvalitetskontrollen kunde inte köras."}'
}
