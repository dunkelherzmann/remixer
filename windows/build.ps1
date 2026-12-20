# Native MSVC build for local testing. The installer is a separate release step.
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$previousPath = $env:Path
$previousKey = $env:ACOUSTID_CLIENT_KEY
$previousCFlags = $env:CFLAGS
$previousCxxFlags = $env:CXXFLAGS
try {
    # The app's AcoustID application key goes into every build, releases too (AcoustID app keys ship inside apps).
    # A key already in the environment wins (a CI secret); otherwise it comes from the key file outside the repo:
    # HRX_ACOUSTID_ENV or %APPDATA%\herbs-remixer\acoustid.env, holding ACOUSTID_CLIENT_KEY=...
    # Without a key the build stops, unless HRX_KEYLESS=1 asks for one with lookups off. Never prints the key.
    if ($env:HRX_KEYLESS -eq '1') {
        $env:ACOUSTID_CLIENT_KEY = $null
        Write-Host 'AcoustID application key: left out (HRX_KEYLESS=1)'
    } else {
        if (-not $env:ACOUSTID_CLIENT_KEY) {
            $file = if ($env:HRX_ACOUSTID_ENV) { $env:HRX_ACOUSTID_ENV } else { Join-Path $env:APPDATA 'herbs-remixer\acoustid.env' }
            if (Test-Path -LiteralPath $file -PathType Leaf) {
                $line = Get-Content -LiteralPath $file | Where-Object { $_ -like 'ACOUSTID_CLIENT_KEY=*' } | Select-Object -First 1
                if ($line) { $env:ACOUSTID_CLIENT_KEY = $line.Substring(20).Trim().Trim('"').Trim("'") }
            }
            if (-not $env:ACOUSTID_CLIENT_KEY) {
                throw "No AcoustID application key in $file. Add ACOUSTID_CLIENT_KEY=... there, or set HRX_KEYLESS=1 for a build with lookups off."
            }
        }
        Write-Host 'AcoustID application key: built in'
    }
    if (-not (Get-Command sh.exe -ErrorAction SilentlyContinue)) {
        $env:Path = "$env:ProgramFiles\Git\bin;$env:Path"
    }
    Get-Command sh.exe | Out-Null
    # C and C++ that crates compile (aws-lc, ring) keep __FILE__ paths under the cargo registry in the exe, which
    # --remap-path-prefix doesn't reach. MSVC's /d1trimfile cuts the profile folder off them, in its long and 8.3 forms.
    $trim = @($env:USERPROFILE, (New-Object -ComObject Scripting.FileSystemObject).GetFolder($env:USERPROFILE).ShortPath) |
        Sort-Object -Unique | ForEach-Object { "/d1trimfile:$($_.TrimEnd('\'))\" }
    $env:CFLAGS = (@($previousCFlags) + $trim | Where-Object { $_ }) -join ' '
    $env:CXXFLAGS = (@($previousCxxFlags) + $trim | Where-Object { $_ }) -join ' '
    cargo build --locked --release -p herbs-remixer
    if ($LASTEXITCODE -ne 0) { throw 'Remixer build failed.' }
    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { 'target' }
    Get-Item (Join-Path $target 'release\herbs-remixer.exe')
} finally {
    $env:Path = $previousPath
    $env:ACOUSTID_CLIENT_KEY = $previousKey
    $env:CFLAGS = $previousCFlags
    $env:CXXFLAGS = $previousCxxFlags
    Pop-Location
}
