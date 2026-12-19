#ifndef AppVersion
  #error AppVersion is required
#endif
[Setup]
AppId=AudioBridge.Tort1k558
AppName=AudioBridge
AppVersion={#AppVersion}
AppPublisher=Tort1k558
AppPublisherURL=https://github.com/Tort1k558/AudioBridge
AppSupportURL=https://github.com/Tort1k558/AudioBridge/issues
AppUpdatesURL=https://github.com/Tort1k558/AudioBridge/releases
DefaultDirName={localappdata}\Programs\AudioBridge
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
MinVersion=10.0.22000
DisableProgramGroupPage=yes
DisableWelcomePage=no
SetupIconFile={#AppIcon}
UninstallDisplayIcon={app}\AudioBridge.exe
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
AppMutex=Local\AudioBridge.Mixer.2
CloseApplications=no
OutputDir=..\dist\release

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "ru"; MessagesFile: "compiler:Languages\Russian.isl"

[Files]
Source: "..\target\release\audiobridge.exe"; DestDir: "{app}"; DestName: "AudioBridge.exe"; Flags: ignoreversion
Source: "..\docs\START.txt"; DestDir: "{app}"; Flags: ignoreversion isreadme

[Icons]
Name: "{autoprograms}\AudioBridge"; Filename: "{app}\AudioBridge.exe"

[Run]
Filename: "{app}\AudioBridge.exe"; Description: "{cm:LaunchProgram,AudioBridge}"; Flags: nowait postinstall skipifsilent
