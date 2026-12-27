# Portable fail-closed PreToolUse guard for run_command (blocks dangerous git operations & secret commits).
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($raw)) {
    Write-Output '{"decision":"deny","reason":"Git safety guard received empty input and blocked the command."}'
    exit 0
}

function Deny([string]$msg) {
    Write-Output (@{ decision = "deny"; reason = $msg } | ConvertTo-Json -Compress)
    exit 0
}

function Split-ShellSegments([string]$text) {
    $list = New-Object System.Collections.Generic.List[string]
    $sb = New-Object System.Text.StringBuilder
    $quote = [char]0
    for ($i = 0; $i -lt $text.Length; $i++) {
        $ch = $text[$i]
        if ($quote -ne [char]0) {
            if ($quote -eq '"' -and $ch -eq '\' -and ($i + 1) -lt $text.Length) {
                [void]$sb.Append($ch); $i++; [void]$sb.Append($text[$i]); continue
            }
            if ($ch -eq $quote) { $quote = [char]0 }
            [void]$sb.Append($ch); continue
        }
        if ($ch -eq '"' -or $ch -eq "'") {
            $quote = $ch; [void]$sb.Append($ch)
        } elseif ($ch -eq ';' -or $ch -eq '|' -or $ch -eq '&' -or $ch -eq "`r" -or $ch -eq "`n") {
            if ($sb.Length -gt 0) { $list.Add($sb.ToString()); [void]$sb.Clear() }
        } else {
            [void]$sb.Append($ch)
        }
    }
    if ($sb.Length -gt 0) { $list.Add($sb.ToString()) }
    return @($list)
}

function Test-ForbiddenPath([string]$relPath) {
    if ([string]::IsNullOrWhiteSpace($relPath)) { return $false }
    $norm = $relPath.Replace('\', '/').TrimStart('/')
    if ($norm -match '(?i)(^|/)\.env\.(example|template|sample)$') { return $false }
    return ($norm -match '(?i)(^|/)\.env($|\.)|(^|/)\.nordarch(/|$)|(^|/)secrets(/|$)|\.(pem|key|p12|pfx|kdbx)$|(^|/)(id_rsa|id_ed25519|id_ecdsa|id_dsa|credentials\.json|secrets\.json|\.npmrc|\.pypirc)$')
}

function Find-SecretHit([string]$text) {
    if ([string]::IsNullOrWhiteSpace($text)) { return $null }
    $patterns = @(
        @{ Label = "private key"; Pattern = ('-----BEG' + 'IN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----') },
        @{ Label = "GitHub token"; Pattern = '\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,})\b' },
        @{ Label = "AWS key"; Pattern = '\bAKIA[0-9A-Z]{16}\b' },
        @{ Label = "API secret"; Pattern = '\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b' }
    )
    foreach ($entry in $patterns) {
        if ([regex]::IsMatch($text, $entry.Pattern)) { return $entry.Label }
    }
    return $null
}

function Get-GitTargetRepo([string]$segment, [string]$fallbackRoot) {
    $m = [regex]::Match($segment, '(?i)\bgit\s+(?:(?:-c\s+(?:"[^"]+"|''[^'']+''|\S+)\s+)*)-C\s+(?:"([^"]+)"|''([^'']+)''|(\S+))')
    if ($m.Success) {
        $cand = if ($m.Groups[1].Success) { $m.Groups[1].Value } elseif ($m.Groups[2].Success) { $m.Groups[2].Value } else { $m.Groups[3].Value }
        if ($cand -and (Test-Path -LiteralPath $cand)) { return $cand }
    }
    return $fallbackRoot
}

function Strip-CommitMessages([string]$segment) {
    $cleaned = [regex]::Replace($segment, '(?i)(--message|-[a-z]*m)\s*=\s*(?:"(?:\\.|[^"])*"|''[^'']*''|\S+)', '$1 ')
    return [regex]::Replace($cleaned, '(?i)(--message|-[a-z]*m)\s+(?:"(?:\\.|[^"])*"|''[^'']*''|\S+)', '$1 ')
}

try {
    $repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
    $payload = $raw | ConvertFrom-Json
    $cmd = [string]$payload.toolCall.args.CommandLine
    if ([string]::IsNullOrWhiteSpace($cmd)) { Write-Output '{"decision":"allow"}'; exit 0 }

    $gitPrefix = '(?i)\bgit(?:\s+(?:-C|-c)\s+(?:"[^"]+"|''[^'']+''|\S+))*'
    foreach ($seg in (Split-ShellSegments $cmd)) {
        $s = $seg.Trim()
        if ([string]::IsNullOrWhiteSpace($s)) { continue }

        if ($s -match "$gitPrefix\s+push\b.*(--force|-f\b|--mirror|--all|--prune|--no-verify|\bmain\b|\bmaster\b)") {
            Deny "Force-push, --no-verify, mirror/prune/all push, and direct push to main/master are blocked."
        }
        if ($s -match '(?i)(Remove-Item|\brm\b|\bdel\b|\brd\b|\brmdir\b)' -and $s -match '(?i)(?:^|[\s"''\\/])\.git(?:[\\/\s"''`]|$)') {
            Deny "Deleting the .git folder via shell is blocked."
        }
        if ($s -match "$gitPrefix\s+(add|commit)\b") {
            $argsOnly = if ($s -match "$gitPrefix\s+commit\b") { Strip-CommitMessages $s } else { $s }
            $argsSlash = $argsOnly.Replace('\', '/')
            if ($argsSlash -match '(?i)(?:^|[\s"''/])(?:\.nordarch|secrets)(?:$|[\s"''/])|(?:^|[\s"''/])\.env(?:$|[\s"''.]|\.(?!(?:example|template|sample)(?:$|[\s"''])))|\.(?:pem|key|p12|pfx|kdbx)(?:$|[\s"''])|(?:^|[\s"''/])(?:id_rsa|id_ed25519|id_ecdsa|id_dsa|credentials\.json|secrets\.json|\.npmrc|\.pypirc)(?:$|[\s"''])') {
                Deny "Secret/key files and .nordarch/ must never be added or committed to Git."
            }
        }
        if ($s -match "$gitPrefix\s+commit\b" -and (Get-Command git -ErrorAction SilentlyContinue)) {
            $targetRepo = Get-GitTargetRepo $s $repoRoot
            $staged = & git -C $targetRepo -c core.quotepath=false diff --cached --name-only --diff-filter=ACMR 2>$null
            foreach ($f in $staged) {
                if (Test-ForbiddenPath $f) {
                    Deny "Staged file '$f' is forbidden in Git (secret, key file, or .nordarch/)."
                }
            }
            $diffLines = & git -C $targetRepo -c core.quotepath=false diff --cached --no-color --diff-filter=ACMR -U0 2>$null
            $addedText = (($diffLines | Where-Object { $_ -like '+*' -and $_ -notlike '+++*' }) -join "`n")
            $hit = Find-SecretHit $addedText
            if ($hit) {
                Deny "Staged diff appears to contain an embedded secret ($hit) and was blocked."
            }
        }
    }
} catch {
    Deny "Git safety guard failed to parse command and blocked execution."
}

Write-Output '{"decision":"allow"}'
