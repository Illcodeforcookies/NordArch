[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($raw)) {
    Write-Output '{"decision":"deny","reason":"Skrivkontrollen fick tom indata och stoppade ändringen."}'
    exit 0
}

# --- PROJEKTANPASSNING — NordArch ---
# Skrivskyddade mappar utanför projektet (NordCivil*, NorthImprove, NordPillar, mall & idéer)
$protectedDirs = @(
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
# Skydda C:\ från projektfiler när själva repot ligger på D:\
$forbidCDriveWhenRepoOnOtherDrive = $true
# Stoppa nya tomma/tysta catch-block i projektets källkods- och UI-mappar
$forbidEmptyCatchInSrc = $true
$srcSubdirs = @("src", "ui")
# -----------------------------------------------------------

function Deny($msg) {
    Write-Output (@{ decision = "deny"; reason = $msg } | ConvertTo-Json -Compress)
    exit 0
}

function Get-AddedMatchCount([string]$oldText, [string]$newText, [string]$pattern) {
    $newCount = [regex]::Matches($newText, $pattern).Count
    $oldCount = [regex]::Matches($oldText, $pattern).Count
    return ($newCount - $oldCount)
}

try {
    $repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
    $payload = $raw | ConvertFrom-Json
    $toolArgs = $payload.toolCall.args
    $path = [string]$toolArgs.Path
    if ([string]::IsNullOrWhiteSpace($path)) { Write-Output '{"decision":"allow"}'; exit 0 }

    $norm = $path.Replace("/", "\")
    if ([System.IO.Path]::IsPathRooted($norm)) {
        $norm = [System.IO.Path]::GetFullPath($norm)
    } else {
        $norm = [System.IO.Path]::GetFullPath((Join-Path $repoRoot $norm))
    }

    # 1. Skydda hela NordCivil*-familjen + konfigurerade referens- och syskonmappar
    if ($norm -match '^(?i)D:\\Projects\\NordCivil(?:-[^\\]*)?(\\|$)') {
        Deny "NordCivil-mappar är strikt skrivskyddade tills NordArch är färdigt."
    }
    foreach ($dir in $protectedDirs) {
        if ([string]::IsNullOrWhiteSpace($dir)) { continue }
        $esc = [regex]::Escape($dir.Replace("/", "\").TrimEnd("\"))
        if ($norm -match "^(?i)$esc(\\|$)") {
            Deny "Skyddad mapp ($dir) är skrivskyddad och får inte ändras av agenten."
        }
    }

    # 2. Skydda C:\-disken om repot ligger på en annan disk (tillåt .gemini\antigravity och Temp)
    if ($forbidCDriveWhenRepoOnOtherDrive -and -not $repoRoot.StartsWith("C:\", [StringComparison]::OrdinalIgnoreCase)) {
        if ($norm -match '^(?i)C:\\' -and $norm -notmatch '^(?i)C:\\Users\\[^\\]+\\.gemini\\antigravity(\\|$)' -and $norm -notmatch '^(?i)C:\\Users\\[^\\]+\\AppData\\Local\\Temp(\\|$)') {
            Deny "Projektfiler får inte skrivas till C:\. Skriv i projektmappen ($repoRoot)."
        }
    }

    # 3. Stoppa skrivning av nyckelfiler och inbäddade hemligheter i hela projektrepot
    $repoEsc = [regex]::Escape($repoRoot.TrimEnd("\"))
    $relInsideRepo = if ($norm -match "^(?i)$repoEsc\\(.*)$") { $Matches[1] } else { $null }
    $isInRepo = ($null -ne $relInsideRepo) -and ("\$relInsideRepo" -notmatch '(?i)\\(\.git|bin|obj|node_modules|dist|build|target|vendor|third_party|\.venv|venv)\\')
    if ($isInRepo) {
        $fileName = [System.IO.Path]::GetFileName($norm)
        $isSafeEnvExample = ($fileName -match '(?i)^\.env\.(example|template|sample)$')
        $isForbiddenFile = (-not $isSafeEnvExample) -and (
            $fileName -match '(?i)^\.env($|\.)' -or
            $fileName -match '(?i)\.(pem|key|p12|pfx|kdbx)$' -or
            $fileName -match '(?i)^(id_rsa|id_ed25519|id_ecdsa|id_dsa|credentials\.json|secrets\.json|\.npmrc|\.pypirc)$'
        )
        if ($isForbiddenFile) {
            Deny "Hemlighets- och nyckelfiler (.env/.pem/.key/.p12/.pfx/.kdbx/credentials.json m.fl.) får aldrig skrivas av agenten i repot."
        }

        $pairs = @()
        $isNewFile = -not (Test-Path -LiteralPath $norm)
        if ($null -ne $toolArgs.Content) {
            $existing = ""
            if (-not $isNewFile) {
                $existing = [System.IO.File]::ReadAllText($norm, [System.Text.Encoding]::UTF8)
            }
            $pairs += [PSCustomObject]@{ Old = $existing; New = [string]$toolArgs.Content }
        }
        if ($null -ne $toolArgs.Replacement) {
            $pairs += [PSCustomObject]@{ Old = [string]$toolArgs.Target; New = [string]$toolArgs.Replacement }
        }
        if ($null -ne $toolArgs.Edits) {
            foreach ($ed in $toolArgs.Edits) {
                if ($null -ne $ed -and $null -ne $ed.Replacement) {
                    $pairs += [PSCustomObject]@{ Old = [string]$ed.Target; New = [string]$ed.Replacement }
                }
            }
        }

        $secretPatterns = @(
            @{ Label = "privat nyckel"; Pattern = ('-----BEG' + 'IN (?:RSA |EC |DSA |OPENSSH |PGP )?PRIVATE KEY-----') },
            @{ Label = "GitHub-token"; Pattern = '\b(?:ghp_[A-Za-z0-9]{36}|github_pat_[A-Za-z0-9_]{20,})\b' },
            @{ Label = "AWS-nyckel"; Pattern = '\bAKIA[0-9A-Z]{16}\b' },
            @{ Label = "API-hemlighet"; Pattern = '\bsk-(?:proj-|live-|test-)?[A-Za-z0-9_-]{24,}\b' }
        )
        foreach ($p in $pairs) {
            foreach ($sp in $secretPatterns) {
                if ((Get-AddedMatchCount ([string]$p.Old) ([string]$p.New) $sp.Pattern) -gt 0) {
                    Deny "Texten ser ut att innehålla en inbäddad hemlighet ($($sp.Label)) och får inte skrivas in i repot."
                }
            }
        }

        # 4. Kodhygien i källkods- och UI-mappar: förbjud nya tomma/tysta catch-block
        $inSrcDir = $false
        foreach ($sd in $srcSubdirs) {
            if ([string]::IsNullOrWhiteSpace($sd)) { continue }
            $sdEsc = [regex]::Escape($sd.Replace("/", "\").Trim("\"))
            if ($norm -match "^(?i)$repoEsc\\$sdEsc\\") { $inSrcDir = $true; break }
        }
        if ($forbidEmptyCatchInSrc -and $inSrcDir) {
            $isCStyle = $norm -match '(?i)\.(cs|ts|tsx|js|mjs|jsx|java|kt)$'
            $isPy = $norm -match '(?i)\.py$'
            if ($isCStyle -or $isPy) {
                $cCatchRx = '\bcatch(?:\s*\([^)]*\))?(?:\s+when\s*\((?:[^()]|\([^)]*\))*\))?\s*\{\s*(?://[^\r\n]*\s*|/\*[\s\S]*?\*/\s*)*\}'
                $pyExceptRx = '(?m)^\s*except(?:\s+[^:\r\n]+)?\s*:(?:[ \t]*pass\b|(?:[ \t]*(?:#[^\r\n]*)?\r?\n)+\s*pass\b)'
                foreach ($p in $pairs) {
                    $oldText = [string]$p.Old
                    $newText = [string]$p.New
                    if ($isCStyle -and (Get-AddedMatchCount $oldText $newText $cCatchRx) -gt 0) {
                        Deny "Nya tomma eller tysta catch-block är förbjudna i källkod — logga felet eller låt det propagera."
                    }
                    if ($isPy -and (Get-AddedMatchCount $oldText $newText $pyExceptRx) -gt 0) {
                        Deny "Nya tysta 'except: pass'-block är förbjudna i källkod — logga felet eller låt det propagera."
                    }
                }
            }
        }
    }
} catch {
    Deny "Skrivkontrollen misslyckades att tolka indata eller sökväg och stoppade åtgärden."
}

Write-Output '{"decision":"allow"}'
