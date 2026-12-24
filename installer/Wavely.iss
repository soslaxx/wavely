#ifndef Arch
  #define Arch "x64"
#endif
#if Arch == "arm64"
  #define AppFile "..\target\aarch64-pc-windows-msvc\release\wavely.exe"
  #define TargetArch "arm64"
#elif Arch == "x64"
  #define AppFile "..\target\release\wavely.exe"
  #define TargetArch "x64compatible"
#else
  #error Unsupported architecture
#endif

[Setup]
AppId=Wavely
AppName=Wavely
AppVersion=0.4.9
AppPublisher=soslaxx
AppPublisherURL=https://github.com/soslaxx/wavely
AppSupportURL=https://github.com/soslaxx/wavely/issues
AppUpdatesURL=https://github.com/soslaxx/wavely/releases
DefaultDirName={autopf}\Wavely
PrivilegesRequired=admin
ArchitecturesAllowed={#TargetArch}
ArchitecturesInstallIn64BitMode={#TargetArch}
MinVersion=10.0
DisableProgramGroupPage=yes
OutputDir=..\release
OutputBaseFilename=Wavely-Setup-{#Arch}
SetupIconFile=..\assets\logo.ico
UninstallDisplayIcon={app}\Wavely.exe
WizardStyle=modern
Compression=lzma2
SolidCompression=yes

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: unchecked

[Files]
Source: "{#AppFile}"; DestDir: "{app}"; DestName: "Wavely.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\assets\fonts\OFL.txt"; DestDir: "{app}\licenses"; DestName: "Onest.txt"; Flags: ignoreversion
Source: "..\assets\icons\LICENSE"; DestDir: "{app}\licenses"; DestName: "Lucide.txt"; Flags: ignoreversion
Source: "..\assets\icons\Feather.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Wavely"; Filename: "{app}\Wavely.exe"
Name: "{autodesktop}\Wavely"; Filename: "{app}\Wavely.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\Wavely.exe"; Description: "{cm:LaunchProgram,Wavely}"; Flags: nowait postinstall skipifsilent runasoriginaluser
Filename: "{app}\Wavely.exe"; Flags: nowait runasoriginaluser; Check: RestartAfterUpdate

[Code]
function RestartAfterUpdate: Boolean;
begin
  Result := WizardSilent and (ExpandConstant('{param:WAVELYUPDATE|0}') = '1');
end;
