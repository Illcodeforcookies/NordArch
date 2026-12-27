# Portable PreToolUse write guard (full-file reconstruction + comment/string stripping).
# Customize $srcSubdirs for your repository layout.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($raw)) {
    Write-Output '{"decision":"deny","reason":"Write guard received empty input and blocked the edit."}'
    exit 0
}

# --- Customize for your project ---
$srcSubdirs = @("src", "ui", "app")
# ----------------------------------

function Deny([string]$msg) {
    Write-Output (@{ decision = "deny"; reason = $msg } | ConvertTo-Json -Compress)
    exit 0
}

function Remove-CommentsAndStrings([string]$src) {
    if ([string]::IsNullOrEmpty($src)) { return "" }
    $sb = New-Object System.Text.StringBuilder($src.Length)
    $i = 0; $n = $src.Length
    while ($i -lt $n) {
        $c = $src[$i]
        if ($c -eq '/' -and ($i + 1) -lt $n -and $src[$i + 1] -eq '/') {
            [void]$sb.Append(' '); $i += 2
            while ($i -lt $n -and $src[$i] -ne "`n") { $i++ }
            continue
        }
        if ($c -eq '/' -and ($i + 1) -lt $n -and $src[$i + 1] -eq '*') {
            [void]$sb.Append(' '); $i += 2
            while (($i + 1) -lt $n -and -not ($src[$i] -eq '*' -and $src[$i + 1] -eq '/')) {
                if ($src[$i] -eq "`n") { [void]$sb.Append("`n") }
                $i++
            }
            if (($i + 1) -lt $n) { $i += 2 }
            [void]$sb.Append(' '); continue
        }
        if ($c -eq '"' -or $c -eq "'") {
            $q = $c; $j = $i + 1
            while ($j -lt $n) {
                if ($src[$j] -eq '\' -and ($j + 1) -lt $n) { $j += 2; continue }
                if ($src[$j] -eq $q) { $j++; break }
                if ($src[$j] -eq "`n") { break }
                $j++
            }
            [void]$sb.Append('""'); $i = $j; continue
        }
        [void]$sb.Append($c); $i++
    }
    return $sb.ToString()
}

function Get-AddedMatches([string]$oldText, [string]$newText, [string]$pattern) {
    return ([regex]::Matches($newText, $pattern).Count - [regex]::Matches($oldText, $pattern).Count)
}

try {
    $repoRoot = [System.IO.Path]::GetFullPath((Split-Path -Parent (Split-Path -Parent $PSScriptRoot))).Replace("/", "\").TrimEnd("\")
    $payload = $raw | ConvertFrom-Json
    $toolArgs = $payload.toolCall.args
    $path = [string]$toolArgs.Path
    if ([string]::IsNullOrWhiteSpace($path)) { Write-Output '{"decision":"allow"}'; exit 0 }

    # Canonicalize path to defeat relative and .. traversal tricks
    $rawNorm = $path.Replace("/", "\")
    $candidate = if ([System.IO.Path]::IsPathRooted($rawNorm)) { $rawNorm } else { Join-Path $repoRoot $rawNorm }
    $norm = [System.IO.Path]::GetFullPath($candidate).Replace("/", "\")

    $repoEsc = [regex]::Escape($repoRoot)
    if ($norm -notmatch "^(?i)$repoEsc\\(.*)$") { Write-Output '{"decision":"allow"}'; exit 0 }
    $relPath = $Matches[1].Replace("\", "/")
    if ($relPath -match '(?i)(^|/)(?:\.git|bin|obj|target|dist|build|node_modules|vendor|third_party|\.venv|venv)(/|$)') {
        Write-Output '{"decision":"allow"}'; exit 0
    }

    # 1. Block secret/key files
    $fileName = [System.IO.Path]::GetFileName($norm)
    $isExampleEnv = ($fileName -match '(?i)^\.env\.(example|template|sample)$')
    if (-not $isExampleEnv -and (
        $fileName -match '(?i)^\.env($|\.)' -or
        $fileName -match '(?i)\.(pem|key|p12|pfx|kdbx)$' -or
        $fileName -match '(?i)^(id_rsa|id_ed25519|id_ecdsa|id_dsa|credentials\.json|secrets\.json|\.npmrc|\.pypirc)$'
    )) {
        Deny "Secret and key files (.env, .pem, .key, credentials.json, etc.) must never be written into the repo."
    }

    # 2. Reconstruct the full resulting file so partial edit_file calls cannot sneak past checks
    $isNewFile = -not (Test-Path -LiteralPath $norm -PathType Leaf)
    $existingText = if (-not $isNewFile) { [System.IO.File]::ReadAllText($norm, [System.Text.Encoding]::UTF8) } else { "" }
    $fullText = $existingText
    $pairs = @()
    if ($null -ne $toolArgs.Content) {
        $fullText = [string]$toolArgs.Content
        $pairs += [PSCustomObject]@{ Old = $existingText; New = $fullText }
    }
    if ($null -ne $toolArgs.Replacement) {
        $tgt = [string]$toolArgs.Target; $rep = [string]$toolArgs.Replacement
        $pairs += [PSCustomObject]@{ Old = $tgt; New = $rep }
        $fullText = if (-not $isNewFile -and -not [string]::IsNullOrEmpty($tgt)) { $fullText.Replace($tgt, $rep) } else { $rep }
    }
    if ($null -ne $toolArgs.Edits) {
        foreach ($ed in $toolArgs.Edits) {
            if ($null -ne $ed -and $null -ne $ed.Replacement) {
                $tgt = [string]$ed.Target; $rep = [string]$ed.Replacement
                $pairs += [PSCustomObject]@{ Old = $tgt; New = $rep }
                $fullText = if (-not $isNewFile -and -not [string]::IsNullOrEmpty($tgt)) { $fullText.Replace($tgt, $rep) } else { $fullText + "`n" + $rep }
            }
        }
    }

    # 3. Block newly added embedded secrets
    $secretPatterns = @(
        @{ Label = "private key"; Pattern = ('-----BEG' + 'IN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----') },
        @{ Label = "GitHub token"; Pattern = '\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,})\b' },
        @{ Label = "AWS key"; Pattern = '\bAKIA[0-9A-Z]{16}\b' },
        @{ Label = "API secret"; Pattern = '\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b' }
    )
    foreach ($p in $pairs) {
        foreach ($sp in $secretPatterns) {
            if ((Get-AddedMatches ([string]$p.Old) ([string]$p.New) $sp.Pattern) -gt 0) {
                Deny "Edit appears to embed a secret ($($sp.Label)) and was blocked."
            }
        }
    }

    # 4. Code hygiene in source dirs: block empty catch / except: pass and re-entrancy suppress flags from Day 1
    $inSrc = ($srcSubdirs | Where-Object { $relPath -match ("(?i)^" + [regex]::Escape($_.Trim("/")) + "/") }).Count -gt 0
    if ($inSrc) {
        $isCStyle = $relPath -match '(?i)\.(cs|ts|tsx|js|mjs|jsx|java|kt)$'
        $isPy = $relPath -match '(?i)\.py$'
        if ($isCStyle -or $isPy) {
            $oldSan = Remove-CommentsAndStrings $existingText
            $newSan = Remove-CommentsAndStrings $fullText
            $cCatchRx = '\bcatch(?:\s*\([^)]*\))?(?:\s+when\s*\([^)]*\))?\s*\{\s*\}'
            $pyExceptRx = '(?m)^\s*except(?:\s+[^:\r\n]+)?\s*:(?:[ \t]*pass\b|(?:[ \t]*(?:#[^\r\n]*)?\r?\n)+\s*pass\b)'
            if ($isCStyle -and (Get-AddedMatches $oldSan $newSan $cCatchRx) -gt 0) {
                Deny "New empty or silent catch blocks are forbidden — log the error or let it propagate."
            }
            if ($isPy -and (Get-AddedMatches $oldSan $newSan $pyExceptRx) -gt 0) {
                Deny "New silent 'except: pass' blocks are forbidden — log the error or let it propagate."
            }
            if ($newSan -match '(?i)(?<![A-Za-z0-9_])_(?:suppress|isSuppress|updating|isUpdating|isSyncing|syncing|skip|ignore)[A-Za-z0-9_]*\b') {
                Deny "Re-entrancy / suppress flags (_suppress*, _isUpdating*, _isSyncing*, _skip*, _ignore*) are forbidden — use an explicit state machine or unidirectional flow."
            }
        }
    }
} catch {
    Deny "Write guard failed to parse payload or path and blocked the edit."
}

Write-Output '{"decision":"allow"}'
