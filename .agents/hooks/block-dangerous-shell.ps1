[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()
if ([string]::IsNullOrWhiteSpace($raw)) {
    Write-Output '{"decision":"deny","reason":"Kommandokontrollen fick tom indata och stoppade kommandot."}'
    exit 0
}

# --- PROJEKTANPASSNING — NordArch ---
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
$blockArchivePattern = ""
# ------------------------------------

function Deny($msg) {
    Write-Output (@{ decision = "deny"; reason = $msg } | ConvertTo-Json -Compress)
    exit 0
}

try {
    $payload = $raw | ConvertFrom-Json
    $cmd = [string]$payload.toolCall.args.CommandLine
    if ([string]::IsNullOrWhiteSpace($cmd)) { Write-Output '{"decision":"allow"}'; exit 0 }

    $gitPrefix = '(?i)\bgit(?:\s+(?:-C|-c)\s+(?:"[^"]+"|''[^'']+''|\S+))*'
    $segments = @($cmd -split '[;\r\n|&]+')

    foreach ($seg in $segments) {
        $s = $seg.Trim()
        if ([string]::IsNullOrWhiteSpace($s)) { continue }

        if ($s -match "$gitPrefix\s+push\b.*(--force|-f\b|--mirror|--all|--prune|--no-verify|\bmain\b|\bmaster\b)") {
            Deny "Force-push, --no-verify eller direkt push till main/master är stoppad."
        }

        if ($s -match '(?i)(Remove-Item|\brm\b|\bdel\b|\brd\b|\brmdir\b)') {
            if ($s -match '(?i)(?:^|[\s"''\\/])\.git(?:[\\/\s"''`]|$)') {
                Deny "Git-mappen (.git) får aldrig raderas via shell."
            }
            $sNorm = $s.Replace('/', '\')
            if ($sNorm -match '(?i)D:\\Projects\\NordCivil(?:-[^\\/\s"'']*)?') {
                Deny "NordCivil-mappar är strikt skrivskyddade och får inte raderas via shell."
            }
            foreach ($dir in $protectedDirs) {
                if ([string]::IsNullOrWhiteSpace($dir)) { continue }
                $esc = [regex]::Escape($dir.Replace('/', '\').TrimEnd('\'))
                if ($sNorm -match "(?i)$esc") {
                    Deny "Skyddad mapp ($dir) får inte raderas via shell."
                }
            }
        }

        if (-not [string]::IsNullOrWhiteSpace($blockArchivePattern) -and $s -match '(?i)\bCompress-Archive\b' -and $s -match $blockArchivePattern) {
            Deny "Release-zip får bara skapas efter uttryckligt godkännande från produktägaren."
        }
    }
} catch {
    Deny "Kommandokontrollen misslyckades att tolka kommandot."
}

Write-Output '{"decision":"allow"}'
