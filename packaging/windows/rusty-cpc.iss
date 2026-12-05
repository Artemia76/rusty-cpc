; Programme d'installation Windows de Rusty CPC (CD-PKG-005), Inno Setup 6.
; ISCC /DAppVersion=0.1.0 /DBinDir=<dossier de rusty-cpc.exe> /DOutputDir=<sortie> packaging\windows\rusty-cpc.iss

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\x86_64-pc-windows-msvc\dist"
#endif
#ifndef OutputDir
  #define OutputDir "..\..\target\paquets"
#endif

[Setup]
AppId={{6DAFAE1F-E024-4F92-BE74-9E0C51EA27BC}
AppName=Rusty CPC
AppVersion={#AppVersion}
AppVerName=Rusty CPC {#AppVersion}
AppPublisher=Rusty CPC
AppPublisherURL=https://github.com/Artemia76/rusty-cpc
AppSupportURL=https://github.com/Artemia76/rusty-cpc/issues
DefaultDirName={autopf}\Rusty CPC
DefaultGroupName=Rusty CPC
DisableProgramGroupPage=yes
; installation pour l'utilisateur seul par défaut ; « pour tous » proposé
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
LicenseFile=..\..\LICENSE
OutputDir={#OutputDir}
OutputBaseFilename=Rusty-CPC-{#AppVersion}-setup
SetupIconFile=..\..\assets\icons\rusty-cpc.ico
UninstallDisplayIcon={app}\rusty-cpc.exe
UninstallDisplayName=Rusty CPC
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesAssociations=yes

[Languages]
Name: "french"; MessagesFile: "compiler:Languages\French.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
french.Assoc=Ouvrir les fichiers .dsk, .cdt, .tzx, .sna et .cpr avec Rusty CPC
english.Assoc=Open .dsk, .cdt, .tzx, .sna and .cpr files with Rusty CPC
french.AssocGroup=Types de fichiers :
english.AssocGroup=File types:
french.Disk=Disquette Amstrad CPC
english.Disk=Amstrad CPC disk image
french.Tape=Cassette Amstrad CPC
english.Tape=Amstrad CPC tape image
french.Snapshot=Snapshot Amstrad CPC
english.Snapshot=Amstrad CPC snapshot
french.Cartridge=Cartouche Amstrad Plus
english.Cartridge=Amstrad Plus cartridge

[Tasks]
Name: "assoc"; Description: "{cm:Assoc}"; GroupDescription: "{cm:AssocGroup}"
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#BinDir}\rusty-cpc.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"
Source: "..\THIRD-PARTY.md"; DestDir: "{app}"

[Icons]
Name: "{autoprograms}\Rusty CPC"; Filename: "{app}\rusty-cpc.exe"
Name: "{autodesktop}\Rusty CPC"; Filename: "{app}\rusty-cpc.exe"; Tasks: desktopicon

; CD-PKG-005 : associations (HKA : HKCU ou HKLM selon le mode d'installation)
[Registry]
Root: HKA; Subkey: "Software\Classes\RustyCPC.Disk"; ValueType: string; ValueData: "{cm:Disk}"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Disk\DefaultIcon"; ValueType: string; ValueData: "{app}\rusty-cpc.exe,0"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Disk\shell\open\command"; ValueType: string; ValueData: """{app}\rusty-cpc.exe"" ""%1"""; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.dsk\OpenWithProgids"; ValueType: string; ValueName: "RustyCPC.Disk"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc

Root: HKA; Subkey: "Software\Classes\RustyCPC.Tape"; ValueType: string; ValueData: "{cm:Tape}"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Tape\DefaultIcon"; ValueType: string; ValueData: "{app}\rusty-cpc.exe,0"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Tape\shell\open\command"; ValueType: string; ValueData: """{app}\rusty-cpc.exe"" ""%1"""; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.cdt\OpenWithProgids"; ValueType: string; ValueName: "RustyCPC.Tape"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.tzx\OpenWithProgids"; ValueType: string; ValueName: "RustyCPC.Tape"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc

Root: HKA; Subkey: "Software\Classes\RustyCPC.Snapshot"; ValueType: string; ValueData: "{cm:Snapshot}"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Snapshot\DefaultIcon"; ValueType: string; ValueData: "{app}\rusty-cpc.exe,0"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Snapshot\shell\open\command"; ValueType: string; ValueData: """{app}\rusty-cpc.exe"" ""%1"""; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.sna\OpenWithProgids"; ValueType: string; ValueName: "RustyCPC.Snapshot"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc

Root: HKA; Subkey: "Software\Classes\RustyCPC.Cartridge"; ValueType: string; ValueData: "{cm:Cartridge}"; Flags: uninsdeletekey; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Cartridge\DefaultIcon"; ValueType: string; ValueData: "{app}\rusty-cpc.exe,0"; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\RustyCPC.Cartridge\shell\open\command"; ValueType: string; ValueData: """{app}\rusty-cpc.exe"" ""%1"""; Tasks: assoc
Root: HKA; Subkey: "Software\Classes\.cpr\OpenWithProgids"; ValueType: string; ValueName: "RustyCPC.Cartridge"; ValueData: ""; Flags: uninsdeletevalue; Tasks: assoc

; « Ouvrir avec » : types acceptés, archives ZIP comprises
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe"; ValueType: string; ValueName: "FriendlyAppName"; ValueData: "Rusty CPC"; Flags: uninsdeletekey
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe\shell\open\command"; ValueType: string; ValueData: """{app}\rusty-cpc.exe"" ""%1"""
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe\SupportedTypes"; ValueType: string; ValueName: ".dsk"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe\SupportedTypes"; ValueType: string; ValueName: ".cdt"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe\SupportedTypes"; ValueType: string; ValueName: ".tzx"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe\SupportedTypes"; ValueType: string; ValueName: ".sna"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe\SupportedTypes"; ValueType: string; ValueName: ".cpr"; ValueData: ""
Root: HKA; Subkey: "Software\Classes\Applications\rusty-cpc.exe\SupportedTypes"; ValueType: string; ValueName: ".zip"; ValueData: ""

[Run]
Filename: "{app}\rusty-cpc.exe"; Description: "{cm:LaunchProgram,Rusty CPC}"; Flags: nowait postinstall skipifsilent
