#define AppVersion "1.1.0"
#define RepoURL "https://github.com/eren-agalar/youtube-desktop-rust"

[Setup]
AppId={{D01ED78B-57F7-4431-A8C1-FAA42CB6B6F9}
AppName=YouTube Desktop (Unofficial)
AppVersion={#AppVersion}
AppPublisher=eren-agalar
AppPublisherURL={#RepoURL}
AppSupportURL={#RepoURL}/issues
AppUpdatesURL={#RepoURL}/releases
VersionInfoVersion={#AppVersion}.0
VersionInfoDescription=YouTube Desktop Setup (Unofficial)
DefaultDirName={localappdata}\Programs\YouTube Desktop
DefaultGroupName=YouTube Desktop
DisableProgramGroupPage=yes
AllowNoIcons=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern
DisableWelcomePage=no
DisableDirPage=no
UninstallDisplayIcon={app}\YouTube.exe
SetupIconFile=..\assets\YouTube.ico
OutputDir=..\dist
OutputBaseFilename=YouTube-Setup-{#AppVersion}-x64
Compression=lzma2
SolidCompression=yes
CloseApplications=yes
RestartApplications=no
ShowLanguageDialog=no

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Messages]
WelcomeLabel2=This wizard installs an independent YouTube desktop client for Windows. It is not affiliated with Google or YouTube.%n%nSetup checks for Microsoft Edge WebView2 and installs it from Microsoft if needed. An internet connection is required for playback.

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked

[Files]
Source: "..\target\MicrosoftEdgeWebview2Setup.exe"; Flags: dontcopy
Source: "..\target\release\youtube.exe"; DestDir: "{app}"; DestName: "YouTube.exe"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\YouTube"; Filename: "{app}\YouTube.exe"; WorkingDir: "{app}"; Comment: "YouTube Desktop (Unofficial)"
Name: "{userdesktop}\YouTube Desktop"; Filename: "{app}\YouTube.exe"; WorkingDir: "{app}"; Tasks: desktopicon

[Run]
Filename: "{app}\YouTube.exe"; Description: "Launch YouTube"; Flags: nowait postinstall skipifsilent

[Code]
const
  RuntimeKey = 'Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';

function HasRuntimeAt(RootKey: Integer): Boolean;
var
  Version: String;
begin
  Result := RegQueryStringValue(RootKey, RuntimeKey, 'pv', Version) and
    (Version <> '') and (Version <> '0.0.0.0');
end;

function HasRuntime: Boolean;
begin
  Result := HasRuntimeAt(HKLM32) or HasRuntimeAt(HKCU);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  if HasRuntime then
  begin
    Log('Microsoft Edge WebView2 is already installed.');
    Exit;
  end;
  ExtractTemporaryFile('MicrosoftEdgeWebview2Setup.exe');
  if not Exec(ExpandConstant('{tmp}\MicrosoftEdgeWebview2Setup.exe'),
      '/silent /install', '', SW_HIDE, ewWaitUntilTerminated, Code) or not HasRuntime then
    Result := 'Microsoft Edge WebView2 could not be installed. Check your internet connection or install the Evergreen Runtime from Microsoft, then try again. Code ' + IntToStr(Code);
end;
