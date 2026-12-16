# Build on Windows x64 with Visual Studio 2022 Build Tools and Inno Setup 6.
[CmdletBinding()]
param()
$ErrorActionPreference = 'Stop'
Push-Location (Join-Path $PSScriptRoot '..')
$oldKey = $env:ACOUSTID_CLIENT_KEY
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $env:ACOUSTID_CLIENT_KEY = $null
    $env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$env:USERPROFILE=C:\builder"
    $inno = @("$env:LOCALAPPDATA\Programs", "${env:ProgramFiles(x86)}") |
        ForEach-Object { Join-Path $_ 'Inno Setup 6\ISCC.exe' } |
        Where-Object { Test-Path -LiteralPath $_ } | Select-Object -First 1
    if (!$inno) { throw 'Install Inno Setup 6 to package Remixer.' }
    $runtime = Get-Item "${env:ProgramFiles(x86)}\Microsoft Visual Studio\2022\*\VC\Redist\MSVC\*\x64\Microsoft.VC143.CRT\vcruntime140.dll" |
        Sort-Object FullName -Descending | Select-Object -First 1
    if (!$runtime) { throw 'Missing Visual C++ x64 redistributable.' }
    $exe = & "$PSScriptRoot\build.ps1"
    $dir = $exe.DirectoryName
    $version = & "$env:ProgramFiles\Git\bin\sh.exe" scripts/version.sh
    if ($LASTEXITCODE -ne 0 -or $version -notmatch '^\d+\.\d+\.\d+$') { throw 'Invalid version.' }
    $stem = Join-Path $dir "Herbs-Remixer-$version-Windows-x64"

    # ICO permits PNG entries. Use the same pixel art as the window.
    $png = [IO.File]::ReadAllBytes((Resolve-Path 'icon\preview\icon-192.png').Path)
    $header = [byte[]](0,0,1,0,1,0,192,192,0,0,1,0,32,0)
    $icon = $header + [BitConverter]::GetBytes([int]$png.Length) + [byte[]](22,0,0,0) + $png
    [IO.File]::WriteAllBytes((Join-Path $dir 'Remixer.ico'), $icon)
    & $inno /Qp "/DAppVersion=$version" "/DBuildDir=$dir" "/DRuntime=$($runtime.FullName)" "$PSScriptRoot\Remixer.iss"
    if ($LASTEXITCODE -ne 0) { throw 'Inno Setup failed.' }
    Compress-Archive -LiteralPath "$stem.exe", "$PSScriptRoot\install-windows.ps1" -DestinationPath "$stem.zip" -Force
    Get-FileHash -LiteralPath "$stem.exe", "$stem.zip", "$PSScriptRoot\install-windows.ps1" | Format-List
} finally {
    $env:ACOUSTID_CLIENT_KEY = $oldKey
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}
