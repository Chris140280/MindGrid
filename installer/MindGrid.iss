; MindGrid – Inno Setup Skript (Windows 11 x64, Per-User-Installation)
;
; Build (CI): ISCC.exe "/DMyAppVersion=<version>" installer\MindGrid.iss
; Das Setup landet in ..\dist\mindgrid-setup.exe.
;
; Silent Upgrade (aus der App gestartet):
;   mindgrid-setup.exe /VERYSILENT /NORESTART /CLOSEAPPLICATIONS /SUPPRESSMSGBOXES

#define MyAppName "MindGrid"
#define MyAppPublisher "CHFDev (Christian Franke)"
#define MyAppURL "https://github.com/Chris140280/MindGrid"
#ifndef MyAppVersion
  #define MyAppVersion "1.2.3"
#endif

[Setup]
AppId={{7A9E2C41-3F2B-4E5A-9C1D-2B8F0A6E5D11}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
AppVerName={#MyAppName} {#MyAppVersion}
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}
AppUpdatesURL={#MyAppURL}/releases
; Per-User-Installation: Notizen/Datenbank liegen im Benutzerprofil (AppData),
; daher ist keine Admin-Rechte nötig und Updates laufen ohne Elevation.
DefaultDirName={localappdata}\Programs\{#MyAppName}
DefaultGroupName={#MyAppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\dist
OutputBaseFilename=mindgrid-setup
SetupIconFile=..\assets\icon.ico
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
; Laufende App vor dem Ersetzen der EXE schließen (beim Silent Upgrade aktiv).
CloseApplications=yes
RestartApplications=no
UninstallDisplayIcon={app}\mindgrid.exe
VersionInfoVersion={#MyAppVersion}
VersionInfoDescription={#MyAppName} Setup

[Languages]
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "..\target\release\mindgrid.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD_PARTY_LICENSES.md"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\mindgrid.exe"; WorkingDir: "{app}"
Name: "{group}\{cm:UninstallProgram,{#MyAppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\mindgrid.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Description: "{cm:LaunchProgram,{#MyAppName}}"; Filename: "{app}\mindgrid.exe"; WorkingDir: "{app}"; Flags: nowait postinstall skipifsilent
