#ifndef AppExe
  #error Pass /DAppExe with the path to the release Orbit.exe
#endif
#ifndef AppVersion
  #define AppVersion "0.27.0"
#endif
#ifdef OrbitTestBuild
  #ifndef OrbitTestId
    #error QA builds require a unique OrbitTestId
  #endif
  #define AppId "OrbitBrowser.InstallerQA." + OrbitTestId
  #define AppName "Orbit Browser QA " + OrbitTestId
  #define OutputName "Orbit-Browser-QA-Setup"
  #define AppModelId "Orbit.Browser.QA"
#else
  #define AppId "OrbitBrowser.Windows"
  #define AppName "Orbit Browser"
  #define OutputName "Orbit-Browser-" + AppVersion + "-Setup"
  #define AppModelId "Orbit.Browser"
#endif

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Orbit Browser
AppPublisherURL=https://github.com/tofikdeveloper/OrbitBrowser
AppSupportURL=https://github.com/tofikdeveloper/OrbitBrowser/issues
AppUpdatesURL=https://github.com/tofikdeveloper/OrbitBrowser/releases
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupArchitecture=x64
MinVersion=10.0.17763
DisableDirPage=no
DisableWelcomePage=no
DisableProgramGroupPage=yes
DisableReadyPage=yes
UsePreviousAppDir=yes
UsePreviousTasks=yes
AllowNoIcons=no
DirExistsWarning=auto
AppendDefaultDirName=no
WizardStyle=modern dark windows11 includetitlebar
WizardBackColor=#191c24
WizardResizable=no
WizardSizePercent=130,130
SetupIconFile=..\ui\icon.ico
UninstallDisplayName={#AppName}
UninstallDisplayIcon={app}\Orbit.exe
OutputBaseFilename={#OutputName}
Compression=lzma2/max
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
RestartIfNeededByRun=no
SetupLogging=yes
ShowLanguageDialog=yes
LanguageDetectionMethod=none
VersionInfoProductName={#AppName}
VersionInfoDescription={#AppName} Setup
VersionInfoProductVersion={#AppVersion}
VersionInfoVersion={#AppVersion}

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"
Name: "polish"; MessagesFile: "compiler:Languages\Polish.isl"
Name: "german"; MessagesFile: "compiler:Languages\German.isl"
Name: "spanish"; MessagesFile: "compiler:Languages\Spanish.isl"
Name: "russian"; MessagesFile: "compiler:Languages\Russian.isl"

[Tasks]
Name: "desktopicon"; Description: "{cm:DesktopIcon}"; Flags: unchecked

[Files]
Source: "{#AppExe}"; DestDir: "{app}"; DestName: "Orbit.exe"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE-Inno.txt"; DestDir: "{app}\licenses"; Flags: ignoreversion
Source: "vendor\crt\vcruntime140.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "vendor\crt\vcruntime140_1.dll"; DestDir: "{app}"; Flags: ignoreversion
Source: "assets\sidebar.png"; Flags: dontcopy
Source: "vendor\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy

[Icons]
Name: "{userprograms}\{#AppName}"; Filename: "{app}\Orbit.exe"; WorkingDir: "{app}"; AppUserModelID: "{#AppModelId}"
Name: "{userdesktop}\{#AppName}"; Filename: "{app}\Orbit.exe"; WorkingDir: "{app}"; AppUserModelID: "{#AppModelId}"; Tasks: desktopicon

[Run]
Filename: "{app}\Orbit.exe"; Description: "{cm:LaunchOrbit}"; Flags: nowait postinstall skipifsilent unchecked
; an update started from Orbit itself opens the new version when it is done
Filename: "{app}\Orbit.exe"; WorkingDir: "{app}"; Flags: nowait; Check: ShouldRelaunch

#include "messages.iss"
#include "design.iss"
#include "requirements.iss"

[Code]
function ShouldRelaunch: Boolean;
begin
  Result := Pos('/ORBITRELAUNCH', UpperCase(GetCmdTail)) > 0;
end;
