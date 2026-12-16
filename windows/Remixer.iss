[Setup]
AppId={{6065E251-12EC-4A93-8710-08956C56A741}
AppName=Herb's Remixer
AppVersion={#AppVersion}
VersionInfoVersion={#AppVersion}
AppPublisher=dunkelherzmann
AppPublisherURL=https://github.com/dunkelherzmann/remixer
DefaultDirName={autopf}\Herbs Remixer
PrivilegesRequired=admin
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableProgramGroupPage=yes
UninstallDisplayIcon={app}\herbs-remixer.exe
SetupIconFile={#BuildDir}\Remixer.ico
OutputDir={#BuildDir}
OutputBaseFilename=Herbs-Remixer-{#AppVersion}-Windows-x64
Compression=lzma2
SolidCompression=yes
CloseApplications=no

[Files]
Source: "{#BuildDir}\herbs-remixer.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Runtime}"; DestDir: "{app}"
Source: "{#BuildDir}\Remixer.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion

[Icons]
Name: "{commonprograms}\Herb's Remixer"; Filename: "{app}\herbs-remixer.exe"; IconFilename: "{app}\Remixer.ico"
