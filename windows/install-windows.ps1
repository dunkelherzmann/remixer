# Install Herb's Remixer for all users on Windows 10 or 11 x64.
# Windows asks for administrator rights to install in Program Files.
# From an extracted release, run this in the folder beside the installer:
#   powershell -NoProfile -ExecutionPolicy Bypass -File .\install-windows.ps1
# To download the latest version:
#   irm https://github.com/dunkelherzmann/remixer/releases/latest/download/install-windows.ps1 | iex
#
# The installer is unsigned. After checking its SHA-256 against GitHub, this
# script removes the download mark that triggers SmartScreen for this file.
# No system security settings change. Smart App Control can block unsigned apps.

function Install-HerbsRemixer {
    param([string]$Version = '', [string]$Folder = '')
    if ($Version -and $Version -cnotmatch '^v?[0-9]+\.[0-9]+\.[0-9]+\z') { throw 'Expected -Version X.Y.Z' }
    $Version = $Version.TrimStart('v')
    $ErrorActionPreference = 'Stop'
    $admin = [Security.Principal.WindowsPrincipal][Security.Principal.WindowsIdentity]::GetCurrent()
    if (!$admin.IsInRole([Security.Principal.WindowsBuiltInRole]::Administrator)) {
        Write-Host 'Windows will ask for administrator rights.'
        $source = $MyInvocation.MyCommand.Definition
        $safeFolder = $Folder.Replace("'", "''")
        $command = "& { $source } -Version '$Version' -Folder '$safeFolder'"
        $encoded = [Convert]::ToBase64String([Text.Encoding]::Unicode.GetBytes($command))
        $child = Start-Process powershell.exe -Verb RunAs -Wait -PassThru -ArgumentList "-NoProfile -EncodedCommand $encoded"
        if ($child.ExitCode) { throw 'The elevated installation failed.' }
        Write-Host "Installed Herb's Remixer for all users."
        return
    }
    $policy = Get-ItemProperty 'HKLM:\SYSTEM\CurrentControlSet\Control\CI\Policy' -ErrorAction SilentlyContinue
    if ($policy.VerifiedAndReputablePolicyState -eq 1) {
        throw 'Smart App Control is on. Windows may block this unsigned app. Installation stopped.'
    }
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
    $base = 'https://github.com/dunkelherzmann/remixer/releases'
    $url = "$base/latest/download"
    $pattern = '^Herbs-Remixer-(\d+\.\d+\.\d+)-Windows-x64\.exe$'
    if ($Version) {
        $url = "$base/download/v$Version"
        $Folder = ''
    } elseif ($Folder) {
        $local = @(Get-ChildItem -LiteralPath $Folder -File | Where-Object { $_.Name -match $pattern })
        if (!$local.Count) { $Folder = '' }
        elseif ($local.Count -ne 1 -or $local[0].Name -notmatch $pattern) {
            throw 'Extract the ZIP and keep the installer beside this script.'
        }
        else { $Version = $Matches[1]; $url = "$base/download/v$Version" }
    }
    $manifest = Invoke-RestMethod "$url/SHA256SUMS.txt" -UseBasicParsing
    $sums = @{}
    foreach ($line in ($manifest -split '\r?\n')) {
        if ($line -match '^([0-9a-f]{64})\s+\*?(Herbs-Remixer-\d+\.\d+\.\d+-Windows-x64\.(exe|zip))$') {
            if ($sums.ContainsKey($Matches[2])) { throw 'Duplicate release checksum.' }
            $sums[$Matches[2]] = $Matches[1]
        }
    }
    $names = @($sums.Keys | Where-Object { $_ -match $pattern })
    if ($names.Count -ne 1) { throw 'Expected one Windows installer in SHA256SUMS.txt.' }
    $name = $names[0]
    if ($Version -and $name -ne "Herbs-Remixer-$Version-Windows-x64.exe") { throw 'Wrong installer version.' }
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
        Write-Host "Verified $name"
        $key = 'HKLM:\SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall\{6065E251-12EC-4A93-8710-08956C56A741}_is1'
        $dir = (Get-ItemProperty $key -ErrorAction SilentlyContinue).InstallLocation
        if (!$dir) { $dir = Join-Path $root 'Herbs Remixer' }
        $exe = Join-Path $dir 'herbs-remixer.exe'
        $running = @(Get-Process herbs-remixer -ErrorAction SilentlyContinue | Where-Object { $_.Path -eq $exe })
        $session = [Diagnostics.Process]::GetCurrentProcess().SessionId
        if ($running | Where-Object { $_.SessionId -ne $session }) {
            throw 'Remixer is open in another session. Ask that user to close it and retry.'
        }
        foreach ($app in $running) {
            Write-Host 'Asking Remixer to close.'
            if (!$app.CloseMainWindow() -or !$app.WaitForExit(30000)) { throw 'Close Remixer and retry.' }
        }
        $result = Start-Process -FilePath $setup -WorkingDirectory $stage.FullName -Wait -PassThru -ArgumentList '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'
        if ($result.ExitCode -ne 0) { throw "Setup stopped with exit code $($result.ExitCode)." }
        if (!(Test-Path -LiteralPath $exe -PathType Leaf)) { throw "Setup did not install $exe." }
        Unblock-File -LiteralPath $exe
        Write-Host "Installed $exe for all users."
        if ($running.Count) {
            Write-Host 'Reopening Remixer.'
            Start-Process explorer.exe -ArgumentList ('"' + $exe + '"')
        }
    } finally {
        Remove-Item -LiteralPath $stage.FullName -Recurse -Force
    }
}
Install-HerbsRemixer -Folder $PSScriptRoot @args
