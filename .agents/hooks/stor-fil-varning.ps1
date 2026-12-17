[Console]::OutputEncoding = [System.Text.Encoding]::UTF8
$raw = [Console]::In.ReadToEnd()

$maxLines = 600
$codeExtensions = @(
    ".rs", ".html", ".css", ".js", ".mjs",
    ".cs", ".axaml", ".xaml",
    ".ts", ".tsx", ".jsx", ".vue", ".svelte",
    ".py", ".go", ".java", ".kt", ".swift",
    ".cpp", ".c", ".h", ".hpp",
    ".ps1", ".sh"
)

try {
    if (-not [string]::IsNullOrWhiteSpace($raw)) {
        $repoRoot = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
        $payload = $raw | ConvertFrom-Json
        $path = [string]$payload.toolCall.args.Path
        if ($path) {
            $resolved = $path.Replace("/", "\")
            if (-not [System.IO.Path]::IsPathRooted($resolved)) {
                $resolved = [System.IO.Path]::GetFullPath((Join-Path $repoRoot $resolved))
            }
            if (Test-Path -LiteralPath $resolved -PathType Leaf) {
                $repoEsc = [regex]::Escape($repoRoot.TrimEnd("\"))
                $relPath = if ($resolved -match "^(?i)$repoEsc\\(.*)$") { "\$($Matches[1])" } else { $resolved }
                $isIgnored = $relPath -match '(?i)\\(bin|obj|node_modules|dist|build|target|vendor|third_party|\.venv|venv|__pycache__|\.nordarch)\\'
                $ext = [System.IO.Path]::GetExtension($resolved).ToLowerInvariant()
                if (-not $isIgnored -and ($codeExtensions -contains $ext)) {
                    $lines = @([System.IO.File]::ReadAllLines($resolved, [System.Text.Encoding]::UTF8)).Count
                    if ($lines -gt $maxLines) {
                        [Console]::Error.WriteLine("Varning: $resolved har $lines rader (gräns $maxLines). Bryt ut ny logik i en egen fil.")
                    }
                }
            }
        }
    }
} catch {}

Write-Output '{}'
