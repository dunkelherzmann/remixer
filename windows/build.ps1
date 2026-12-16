# Native MSVC build for local testing. The installer is a separate release step.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$previousPath = $env:Path
try {
    if (-not (Get-Command sh.exe -ErrorAction SilentlyContinue)) {
        $env:Path = "$env:ProgramFiles\Git\bin;$env:Path"
    }
    Get-Command sh.exe | Out-Null
    cargo build --locked --release -p herbs-remixer
    if ($LASTEXITCODE -ne 0) { throw 'Remixer build failed.' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    Get-Item (Join-Path $target 'release\herbs-remixer.exe')
} finally {
    $env:Path = $previousPath
    Pop-Location
}
