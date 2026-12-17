[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($raw)) {
    Write-Output '{"decision":"deny","reason":"Säkerhetskontrollen fick tom indata och stoppade kommandot."}'
    exit 0
}

# --- PROJEKTANPASSNING — NordArch ---
$protectedSiblingDirs = @(
    "D:\Projects\NordCivil",
    "D:\Projects\NordCivil-Admin",
    "D:\Projects\NordCivil-Civil3D",
    "D:\Projects\NordCivil-Ref",
    "D:\Projects\NordCivil-Rules",
    "D:\Projects\NordCivil-Testdata",
    "D:\Projects\NordCivil-Testdata-Arbete",
    "D:\Projects\NordCivil-Worktrees",
    "D:\Projects\NorthImprove",
    "D:\Projects\NordPillar",
    "D:\Projects\_ProjektMall",
    "D:\Projects\_Ideer"
)
# Spärra även .nordarch/ (kodcache & AI-förslag får aldrig läggas i Git)
$extraForbiddenGitPattern = '(?i)(^|/)\.nordarch(/|$)'
# ------------------------------------

function Deny($msg) {
    Write-Output (@{ decision = "deny"; reason = $msg } | ConvertTo-Json -Compress)
    exit 0
}

function Split-ShellSegments([string]$text) {
    $result = New-Object System.Collections.Generic.List[string]
    $sb = New-Object System.Text.StringBuilder
    $quote = [char]0
    for ($i = 0; $i -lt $text.Length; $i++) {
        $ch = $text[$i]
        if ($quote -ne [char]0) {
            if ($quote -eq '"' -and $ch -eq '\' -and ($i + 1) -lt $text.Length) {
                [void]$sb.Append($ch); $i++; [void]$sb.Append($text[$i]); continue
            }
            if ($ch -eq $quote) { $quote = [char]0 }
            [void]$sb.Append($ch)
            continue
        }
        if ($ch -eq '"' -or $ch -eq "'") {
            $quote = $ch
            [void]$sb.Append($ch)
        } elseif ($ch -eq ';' -or $ch -eq '|' -or $ch -eq '&' -or $ch -eq "`r" -or $ch -eq "`n") {
            if ($sb.Length -gt 0) { $result.Add($sb.ToString()); [void]$sb.Clear() }
        } else {
            [void]$sb.Append($ch)
        }
    }
    if ($sb.Length -gt 0) { $result.Add($sb.ToString()) }
    return @($result)
}

function Test-ForbiddenStagedPath([string]$relPath) {
    if ([string]::IsNullOrWhiteSpace($relPath)) { return $false }
    $norm = $relPath.Replace('\', '/').TrimStart('/')
    if ($norm -match '(?i)(^|/)\.env\.(example|template|sample)$') { return $false }
    if ($norm -match '(?i)(^|/)\.env($|\.)|(^|/)tests/data/lokal(/|$)|(^|/)secrets(/|$)|\.(pem|key|p12|pfx|kdbx)$|(^|/)(id_rsa|id_ed25519|id_ecdsa|id_dsa|credentials\.json|secrets\.json|\.npmrc|\.pypirc)$') {
        return $true
    }
    if (-not [string]::IsNullOrWhiteSpace($extraForbiddenGitPattern) -and $norm -match $extraForbiddenGitPattern) {
        return $true
    }
    return $false
}

$secretContentPatterns = @(
    @{ Label = "privat nyckel"; Pattern = ('-----BEG' + 'IN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----') },
    @{ Label = "GitHub-token"; Pattern = '\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,})\b' },
    @{ Label = "AWS-nyckel"; Pattern = '\bAKIA[0-9A-Z]{16}\b' },
    @{ Label = "API-hemlighet"; Pattern = '\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b' }
)
$binaryExts = @(".png", ".jpg", ".jpeg", ".webp", ".bmp", ".gif", ".ico", ".pdf", ".zip", ".gz", ".tar", ".7z", ".exe", ".dll", ".so", ".dylib", ".woff", ".woff2", ".ttf", ".otf", ".mp4", ".wav", ".bin", ".db", ".sqlite", ".sqlite3")

function Find-SecretContentHit([string]$text) {
    if ([string]::IsNullOrWhiteSpace($text)) { return $null }
    foreach ($entry in $secretContentPatterns) {
        if ([regex]::IsMatch($text, $entry.Pattern)) {
            return $entry.Label
        }
    }
    return $null
}

function Get-GitTargetRepo([string]$segment, [string]$fallbackRoot) {
    $cMatch = [regex]::Match($segment, '(?i)\bgit\s+(?:(?:-c\s+(?:"[^"]+"|''[^'']+''|\S+)\s+)*)-C\s+(?:"([^"]+)"|''([^'']+)''|(\S+))')
    if ($cMatch.Success) {
        $cand = if ($cMatch.Groups[1].Success) { $cMatch.Groups[1].Value } elseif ($cMatch.Groups[2].Success) { $cMatch.Groups[2].Value } else { $cMatch.Groups[3].Value }
        if ($cand -and (Test-Path -LiteralPath $cand)) { return $cand }
    }
    return $fallbackRoot
}

function Strip-GitCommitMessages([string]$segment) {
    # Behåller flaggan (t.ex. -am) men rensar själva meddelandetexten så ord i commit-texten inte ger falska träffar
    $cleaned = [regex]::Replace($segment, '(?i)(--message|-[a-z]*m)\s*=\s*(?:"(?:\\.|[^"])*"|''[^'']*''|\S+)', '$1 ')
    $cleaned = [regex]::Replace($cleaned, '(?i)(--message|-[a-z]*m)\s+(?:"(?:\\.|[^"])*"|''[^'']*''|\S+)', '$1 ')
    return $cleaned
}

function Test-WorkingTreeCandidates([string]$targetRepo, [bool]$includeUntracked) {
    $mode = if ($includeUntracked) { "all" } else { "no" }
    $rawStatus = & git -C $targetRepo -c core.quotepath=false status --porcelain --untracked-files=$mode 2>$null
    foreach ($line in $rawStatus) {
        if ($line.Length -lt 4) { continue }
        $xy = $line.Substring(0, 2)
        if ($xy -match '^(?:D | D|DD)$') { continue }
        $body = $line.Substring(3).Trim()
        $rel = if ($body -match ' -> ') { (($body -split ' -> ')[-1]).Trim().Trim('"') } else { $body.Trim('"') }
        if (Test-ForbiddenStagedPath $rel) {
            Deny "Arbetskopian innehåller förbjuden fil '$rel' som inte får hamna i Git."
        }
        $full = Join-Path $targetRepo ($rel.Replace('/', '\'))
        if (Test-Path -LiteralPath $full -PathType Leaf) {
            $ext = [System.IO.Path]::GetExtension($full).ToLowerInvariant()
            $fi = Get-Item -LiteralPath $full -ErrorAction SilentlyContinue
            if ($fi -and $fi.Length -le 2097152 -and ($binaryExts -notcontains $ext)) {
                $txt = [System.IO.File]::ReadAllText($full, [System.Text.Encoding]::UTF8)
                $hit = Find-SecretContentHit $txt
                if ($hit) {
                    Deny "Filen '$rel' ser ut att innehålla en inbäddad hemlighet ($hit) och får inte committas."
                }
            }
        }
    }
}

try {
    $repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
    $payload = $raw | ConvertFrom-Json
    $cmd = [string]$payload.toolCall.args.CommandLine
    if ([string]::IsNullOrWhiteSpace($cmd)) { Write-Output '{"decision":"allow"}'; exit 0 }

    $gitPrefix = '(?i)\bgit(?:\s+(?:-C|-c)\s+(?:"[^"]+"|''[^'']+''|\S+))*'
    $segments = Split-ShellSegments $cmd
    $hasGitAddInCmd = $false

    # 1. Blockera kopiering/flytt eller Git-operationer mot hela NordCivil*-familjen och skyddade syskonmappar
    $cmdNorm = $cmd.Replace('/', '\')
    if ($cmdNorm -match '(?i)D:\\Projects\\NordCivil(?:-[^\\/\s"'']*)?') {
        if ($cmdNorm -match '(?i)(Copy-Item|xcopy|robocopy|Move-Item|\bcp\b|\bmv\b)') {
            Deny "NordCivil-mappar får aldrig kopieras eller flyttas in i projektrepot."
        }
        if ($cmdNorm -match '(?i)\bgit\b') {
            Deny "NordCivil-mappar får aldrig läggas i Git."
        }
    }
    foreach ($dir in $protectedSiblingDirs) {
        if ([string]::IsNullOrWhiteSpace($dir)) { continue }
        $esc = [regex]::Escape($dir.Replace('/', '\').TrimEnd('\'))
        if ($cmdNorm -match "(?i)$esc" -and $cmdNorm -match '(?i)(Copy-Item|xcopy|robocopy|Move-Item|\bcp\b|\bmv\b)') {
            Deny "Skyddad mapp ($dir) får aldrig kopieras eller flyttas in i projektrepot."
        }
        if ($cmdNorm -match '(?i)\bgit\b' -and $cmdNorm -match "(?i)$esc") {
            Deny "Skyddad mapp ($dir) får aldrig läggas i Git."
        }
    }

    # 2. Kontrollera varje kommandosegment för git add / git commit
    $forbiddenArgPattern = '(?i)(?:^|[\s"''\\/])(?:tests[\\/]+data[\\/]+lokal|secrets(?:[\\/\s"'']|$)|(?:id_rsa|id_ed25519|id_ecdsa|id_dsa|credentials\.json|secrets\.json|\.npmrc|\.pypirc)(?:$|[\s"'']))|\.(?:pem|key|p12|pfx|kdbx)(?:$|[\s"''])'
    $forbiddenEnvPattern = '(?i)(?:^|[\s"''\\/])\.env(?:$|[\s"'']|\.(?!(?:example|template|sample)(?:$|[\s"''])))'

    foreach ($seg in $segments) {
        $s = $seg.Trim()
        if ([string]::IsNullOrWhiteSpace($s)) { continue }

        if ($s -match "$gitPrefix\s+add\b") {
            $hasGitAddInCmd = $true
        }

        if ($s -match "$gitPrefix\s+(add|commit)\b") {
            $checkArgs = if ($s -match "$gitPrefix\s+commit\b") { Strip-GitCommitMessages $s } else { $s }
            $checkArgsSlash = $checkArgs.Replace('\', '/')
            if ($checkArgs -match $forbiddenArgPattern -or $checkArgs -match $forbiddenEnvPattern) {
                Deny "Hemligheter (.env/.pem/.key/nyckelfiler/secrets) och lokala kunddata (tests/data/lokal/) får aldrig läggas i Git."
            }
            if (-not [string]::IsNullOrWhiteSpace($extraForbiddenGitPattern) -and ($checkArgsSlash -match '(?i)(?:^|[\s"''/])\.nordarch(?:$|[\s"''/])' -or $checkArgsSlash -match $extraForbiddenGitPattern)) {
                Deny "Kommandot pekar på en fil/mapp (.nordarch) som är spärrad från Git."
            }
        }

        # 3. Vid git commit: kontrollera stageade filer + tillagt innehåll (samt arbetskopia vid -a / föregående git add)
        if ($s -match "$gitPrefix\s+commit\b" -and (Get-Command git -ErrorAction SilentlyContinue)) {
            $targetRepo = Get-GitTargetRepo $s $repoRoot
            $staged = & git -C $targetRepo -c core.quotepath=false diff --cached --name-only --diff-filter=ACMR 2>$null
            foreach ($f in $staged) {
                if (Test-ForbiddenStagedPath $f) {
                    Deny "Stagead fil '$f' är förbjuden i Git (hemlighet, nyckel, lokal kunddata eller .nordarch)."
                }
            }
            $diffLines = & git -C $targetRepo -c core.quotepath=false diff --cached --no-color --diff-filter=ACMR -U0 2>$null
            $addedText = (($diffLines | Where-Object { $_ -like '+*' -and $_ -notlike '+++*' }) -join "`n")
            $secretHit = Find-SecretContentHit $addedText
            if ($secretHit) {
                Deny "Stagead ändring ser ut att innehålla en inbäddad hemlighet ($secretHit) och får inte committas."
            }

            $argsOnly = Strip-GitCommitMessages $s
            $autoStagesTracked = ($argsOnly -match '(?i)\s--all\b|\s-[a-z]*a[a-z]*\b')
            $hasPathArgs = ($argsOnly -match '(?i)\bcommit\b.*(?:\s--\s+\S+|\s+[^\s-]\S*\.[A-Za-z0-9]+)')
            if ($hasGitAddInCmd -or $autoStagesTracked -or $hasPathArgs) {
                Test-WorkingTreeCandidates $targetRepo $hasGitAddInCmd
            }
        }
    }
} catch {
    Deny "Säkerhetskontrollen misslyckades att tolka kommandot."
}

Write-Output '{"decision":"allow"}'
