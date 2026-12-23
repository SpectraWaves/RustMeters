; Minimeters Craft -- Inno Setup installer script (Windows x64)
;
; Build the Windows binary first, then compile this script:
;
;   powershell -ExecutionPolicy Bypass -File scripts\build.ps1
;   "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" packaging\windows\minimeters-craft.iss
;
; or in one go (locates ISCC.exe automatically):
;
;   powershell -ExecutionPolicy Bypass -File scripts\build.ps1 -Installer
;
; Output: dist\MiniMetersCraft-0.1.0-setup.exe
;
; Why a hand-written Inno script kept failing before this file existed:
; the repository had NO .iss script at all (the pre-existing Windows
; packaging, packaging\windows\package.ps1, only produces a .zip), so a
; script created from scratch / by the Inno wizard pointed at files that
; do not exist in this repo:
;   * no .ico file existed for SetupIconFile,
;   * Source paths in [Files] are resolved relative to the .iss file's
;     folder (packaging\windows\), not the repo root, so a bare
;     "target\release\desktop.exe" is not found from here,
;   * target\release\desktop.exe must be built on Windows first
;     (scripts\build.ps1 uses the MSVC target); a Linux build produces
;     "desktop" without .exe and cannot be packaged by Inno.
; All paths below are therefore relative to this script's folder.

#define MyAppName "Minimeters Craft"
#define MyAppVersion "0.1.0"
#define MyAppPublisher "SpectraWaves"
#define MyAppURL "https://github.com/SpectraWaves/minimeters-craft"

[Setup]
; Keep this AppId stable forever -- it identifies the app for upgrades
; and uninstall, changing it breaks both.
AppId={{8015CAE1-D691-4CF8-81A1-3C47307A2F14}
AppName={#MyAppName}
AppVersion={#MyAppVersion}
VersionInfoVersion=0.1.0.0
AppPublisher={#MyAppPublisher}
AppPublisherURL={#MyAppURL}
AppSupportURL={#MyAppURL}/issues
AppUpdatesURL={#MyAppURL}/releases
DefaultDirName={autopf}\MinimetersCraft
DisableProgramGroupPage=no
LicenseFile=..\..\LICENSE
SetupIconFile=icons\minimeters-craft.ico
UninstallDisplayIcon={app}\MiniMetersCraft.exe
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=admin
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
OutputDir=..\..\dist
OutputBaseFilename=MiniMetersCraft-{#MyAppVersion}-setup

[Languages]
; compiler:Default.isl ships with Inno Setup itself, so this entry can
; never fail with a missing messages file.
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a &desktop icon"; GroupDescription: "Additional icons:"; Flags: unchecked

[Files]
; Built by scripts\build.ps1 (cargo build --release -p desktop).
; Renamed on install: the crate/binary is called "desktop", the
; installed application is "MiniMetersCraft.exe".
Source: "..\..\target\release\desktop.exe"; DestDir: "{app}"; DestName: "MiniMetersCraft.exe"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
; Example configuration, mirroring the .zip layout from package.ps1.
; The application embeds the defaults and keeps user settings in
; %APPDATA%\RustAudioMeter, so these are reference copies only.
Source: "..\..\config\default.toml"; DestDir: "{app}\config"; Flags: ignoreversion
Source: "..\..\config\presets\default.toml"; DestDir: "{app}\config\presets"; Flags: ignoreversion
Source: "..\..\config\presets\analysis.toml"; DestDir: "{app}\config\presets"; Flags: ignoreversion

[Icons]
Name: "{group}\{#MyAppName}"; Filename: "{app}\MiniMetersCraft.exe"
Name: "{autodesktop}\{#MyAppName}"; Filename: "{app}\MiniMetersCraft.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\MiniMetersCraft.exe"; Description: "Launch {#MyAppName}"; Flags: nowait postinstall skipifsilent
