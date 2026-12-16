# Install Herb's Remixer for all users on Windows 10 or 11 x64.
# Close Remixer, then open PowerShell as administrator.
# From an extracted release, run this in the folder beside the installer:
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\install-windows.ps1
# To download the latest version:
#   irm https://github.com/dunkelherzmann/remixer/releases/latest/download/install-windows.ps1 | iex
#
# The installer is unsigned. After checking its SHA-256 against GitHub, this
# script removes the download mark that triggers SmartScreen for this file.
# No system security settings change. Smart App Control can block unsigned apps.

function Install-HerbsRemixer {
    param([string]$Folder)
    $ErrorActionPreference = 'Stop'
    $admin = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if (!$admin.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        throw 'Open PowerShell as administrator to install for all users.'
    }
    $policy = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -ErrorAction SilentlyContinue
    if ($policy.VerifiedAndReputablePolicyState -eq 1) {
        throw 'Smart App Control is on. Windows may block this unsigned app. Installation stopped.'
    }
    if (Get-Process herbs-remixer -ErrorAction SilentlyContinue) {
        throw 'Close Remixer before installing the update.'
    }

    $base = 'https://github.com/dunkelherzmann/remixer/releases'
    $url = "$base/latest/download"
    $pattern = '^Herbs-Remixer-(\d+\.\d+\.\d+)-Windows-x64\.exe$'
    if ($Folder) {
        $local = @(Get-ChildItem -LiteralPath $Folder -File | Where-Object { $_.Name -match $pattern })
        if ($local.Count -ne 1 -or $local[0].Name -notmatch $pattern) {
            throw 'Extract the ZIP and keep the installer beside this script.'
        }
        $url = "$base/download/v$($Matches[1])"
    }
    $manifest = Invoke-RestMethod "$url/SHA256SUMS.txt" -UseBasicParsing
    $sums = @{}
    foreach ($line in ($manifest -split '\r?\n')) {
        if ($line -match '^([0-9a-f]{64})\s+\*?(Herbs-Remixer-\d+\.\d+\.\d+-Windows-x64\.(exe|zip))$') {
            $sums[$Matches[2]] = $Matches[1]
        }
    }
    $names = @($sums.Keys | Where-Object { $_ -match $pattern })
    if ($names.Count -ne 1) { throw 'Expected one Windows installer in SHA256SUMS.txt.' }
    $name = $names[0]
    $zip = [IO.Path]::ChangeExtension($name, 'zip')
    # Stage and verify the actual executable in a protected directory.
    $root = [Environment]::GetFolderPath('ProgramFiles')
    $stage = New-Item -ItemType Directory -Path (Join-Path $root ("Remixer-" + [guid]::NewGuid()))
    try {
        $setup = Join-Path $stage.FullName $name
        if ($Folder) {
            Copy-Item -LiteralPath $local[0].FullName -Destination $setup
        } else {
            $archive = Join-Path $stage.FullName $zip
            Invoke-WebRequest "$url/$zip" -UseBasicParsing -OutFile $archive
            if ((Get-FileHash -LiteralPath $archive).Hash -ne $sums[$zip]) { throw 'ZIP checksum mismatch.' }
            Expand-Archive -LiteralPath $archive -DestinationPath $stage.FullName
        }
        if ((Get-FileHash -LiteralPath $setup).Hash -ne $sums[$name]) { throw 'Installer checksum mismatch.' }
        Unblock-File -LiteralPath $setup
        $result = Start-Process -FilePath $setup -WorkingDirectory $stage.FullName -Wait -PassThru -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
        if ($result.ExitCode -ne 0) { throw "Setup stopped with exit code $($result.ExitCode)." }
        Write-Host "Open Herb's Remixer from Start."
    } finally {
        Remove-Item -LiteralPath $stage.FullName -Recurse -Force
    }
}
Install-HerbsRemixer -Folder $PSScriptRoot
