#ifndef AppVersion
  #define AppVersion "0.3.0"
#endif
#define AppName "qView++"
#define AppExe "qview-plus-plus.exe"
#define RepoRoot "..\.."
#ifndef AppBinary
  #define AppBinary RepoRoot + "\rust\target\release\" + AppExe
#endif

[Setup]
AppId={{AE792EA7-F49C-4BA7-96A7-14AE9FC113EC}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher=Lil-Lock and qView contributors
AppPublisherURL=https://github.com/deLKM/qView-Plus-Plus
AppSupportURL=https://github.com/deLKM/qView-Plus-Plus/issues
DefaultDirName={localappdata}\Programs\qViewPlusPlus
DefaultGroupName={#AppName}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
DisableProgramGroupPage=yes
SetupIconFile={#RepoRoot}\assets\qview.ico
UninstallDisplayIcon={app}\{#AppExe}
LicenseFile={#RepoRoot}\LICENSE
OutputDir={#RepoRoot}\artifacts
OutputBaseFilename=qView-Plus-Plus-{#AppVersion}-windows-x64-setup
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ChangesAssociations=yes
CloseApplications=yes
RestartApplications=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#AppBinary}"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\assets\qview.ico"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\NOTICE"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\docs\WINDOWS_INSTALL.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#RepoRoot}\artifacts\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#AppName}"; Filename: "{app}\{#AppExe}"; AppUserModelID: "LilLock.qViewPlusPlus"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExe}"; Tasks: desktopicon; AppUserModelID: "LilLock.qViewPlusPlus"

[Registry]
Root: HKCU; Subkey: "Software\qViewPlusPlus"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\qViewPlusPlus\Capabilities"; ValueType: string; ValueName: "ApplicationName"; ValueData: "qView++"
Root: HKCU; Subkey: "Software\qViewPlusPlus\Capabilities"; ValueType: string; ValueName: "ApplicationDescription"; ValueData: "A fast, minimal image viewer for PNG, JPEG, BMP, TIFF, ICO, GIF and WebP."
Root: HKCU; Subkey: "Software\qViewPlusPlus\Capabilities"; ValueType: string; ValueName: "ApplicationIcon"; ValueData: "{app}\{#AppExe},0"
Root: HKCU; Subkey: "Software\RegisteredApplications"; ValueType: string; ValueName: "qViewPlusPlus"; ValueData: "Software\qViewPlusPlus\Capabilities"; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Classes\qViewPlusPlus.Image"; ValueType: string; ValueData: "qView++ image"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\qViewPlusPlus.Image\DefaultIcon"; ValueType: string; ValueData: "{app}\{#AppExe},0"
Root: HKCU; Subkey: "Software\Classes\qViewPlusPlus.Image\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExe}"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "qView++"; Flags: uninsdeletekey
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExe}\shell\open\command"; ValueType: string; ValueData: """{app}\{#AppExe}"" ""%1"""
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\App Paths\{#AppExe}"; ValueType: string; ValueData: "{app}\{#AppExe}"; Flags: uninsdeletekey

#sub RegisterExtension
Root: HKCU; Subkey: "Software\Classes\.{#Extension}\OpenWithProgids"; ValueType: string; ValueName: "qViewPlusPlus.Image"; ValueData: ""; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\qViewPlusPlus\Capabilities\FileAssociations"; ValueType: string; ValueName: ".{#Extension}"; ValueData: "qViewPlusPlus.Image"
Root: HKCU; Subkey: "Software\Classes\Applications\{#AppExe}\SupportedTypes"; ValueType: string; ValueName: ".{#Extension}"; ValueData: ""
#endsub
#define Extension "png"
#emit RegisterExtension
#define Extension "jpg"
#emit RegisterExtension
#define Extension "jpeg"
#emit RegisterExtension
#define Extension "jpe"
#emit RegisterExtension
#define Extension "jfif"
#emit RegisterExtension
#define Extension "bmp"
#emit RegisterExtension
#define Extension "gif"
#emit RegisterExtension
#define Extension "webp"
#emit RegisterExtension
#define Extension "tif"
#emit RegisterExtension
#define Extension "tiff"
#emit RegisterExtension
#define Extension "ico"
#emit RegisterExtension

[Run]
Filename: "{app}\{#AppExe}"; Description: "Launch qView++"; Flags: nowait postinstall skipifsilent
Filename: "ms-settings:defaultapps?registeredAppUser=qViewPlusPlus"; Description: "Choose qView++ as the default image viewer"; Flags: shellexec postinstall skipifsilent unchecked
