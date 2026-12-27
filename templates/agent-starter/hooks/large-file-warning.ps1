# Portable PostToolUse hook: soft warning at 600 lines, hard limit at 800 lines.
[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()

$softLimit = 600
$hardLimit = 800
$sourceExtPattern = '(?i)\.(rs|ts|tsx|js|mjs|jsx|py|cs|axaml|go|java|kt)$'
$excludeDirPattern = '(?i)\\(bin|obj|target|dist|build|node_modules|vendor|third_party|tests|\.venv|venv|\.git)\\'

try {
    if (-not [string]::IsNullOrWhiteSpace($raw)) {
        $repoRoot = [System.IO.Path]::GetFullPath((Split-Path -Parent (Split-Path -Parent $PSScriptRoot)))
        $payload = $raw | ConvertFrom-Json
        $path = [string]$payload.toolCall.args.Path
        if (-not [string]::IsNullOrWhiteSpace($path)) {
            $rawNorm = $path.Replace("/", "\")
            $candidate = if ([System.IO.Path]::IsPathRooted($rawNorm)) { $rawNorm } else { Join-Path $repoRoot $rawNorm }
            $norm = [System.IO.Path]::GetFullPath($candidate).Replace("/", "\")
            if (Test-Path -LiteralPath $norm -PathType Leaf) {
                if ($norm -match $sourceExtPattern -and $norm -notmatch $excludeDirPattern) {
                    $lines = [System.IO.File]::ReadAllLines($norm, [System.Text.Encoding]::UTF8).Count
                    if ($lines -gt $hardLimit) {
                        [Console]::Error.WriteLine("HARD LIMIT: $norm has $lines lines (limit $hardLimit). Extract a cohesive standalone service before committing.")
                    } elseif ($lines -gt $softLimit) {
                        [Console]::Error.WriteLine("Soft warning: $norm has $lines lines (target $softLimit, hard limit $hardLimit). Avoid artificial ping-pong *Ops splits; consider a standalone service.")
                    }
                }
            }
        }
    }
} catch {
    [Console]::Error.WriteLine("large-file-warning: skipped due to unreadable hook payload.")
}

Write-Output '{}'
