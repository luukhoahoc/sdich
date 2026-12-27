; The installer for Windows, built by package.sh in this folder. It needs no administrator.

[Setup]
; Windows finds an earlier version by this name. Never change it.
AppId=io.github.luukhoahoc.sdich
AppName=sdich
AppVersion={#Version}
AppVerName=sdich {#Version}
AppPublisher=Lưu Khoa Học
AppPublisherURL=https://github.com/luukhoahoc/sdich
AppSupportURL=https://github.com/luukhoahoc/sdich/issues
PrivilegesRequired=lowest
DefaultDirName={autopf}\sdich
DisableProgramGroupPage=yes
DisableWelcomePage=no
DisableReadyPage=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
SetupIconFile=..\..\crates\app\windows\sdich.ico
UninstallDisplayIcon={app}\sdich-daemon.exe
UninstallDisplayName=sdich
WizardStyle=modern dynamic
Compression=lzma2/max
SolidCompression=yes
; sdich is asked to quit below. Windows would ask the user to close it.
CloseApplications=no
SourceDir={#Files}
OutputDir=..
OutputBaseFilename=sdich-windows-x86_64-setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "vi"; MessagesFile: "{#Vietnamese}"

[Messages]
en.WelcomeLabel2=This installs [name/ver] for you, without administrator rights.%n%nsdich sends the text you translate to the service you choose. The default is Google Translate, which needs no key. You can change it later in the settings of sdich.
vi.WelcomeLabel2=Bộ cài này cài [name/ver] cho riêng bạn, không cần quyền quản trị.%n%nsdich gửi đoạn chữ bạn dịch tới dịch vụ bạn chọn. Mặc định là Google Dịch, không cần API key. Bạn có thể đổi trong Cài đặt của sdich sau khi cài xong.

[Files]
; First, so asking a running sdich to quit does not unpack everything.
Source: "sdich.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "sdich-daemon.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion
Source: "THIRD-PARTY.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\sdich"; Filename: "{app}\sdich-daemon.exe"; AppUserModelID: "io.github.luukhoahoc.sdich"

[Registry]
; sdich writes these itself. The uninstaller removes them.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueName: "sdich"; ValueType: none; Flags: uninsdeletevalue dontcreatekey
Root: HKCU; Subkey: "Software\Classes\AppUserModelId\io.github.luukhoahoc.sdich"; Flags: uninsdeletekey dontcreatekey

[Run]
Filename: "{app}\sdich-daemon.exe"; Description: "{cm:LaunchProgram,sdich}"; Flags: nowait postinstall skipifsilent

[UninstallRun]
Filename: "{app}\sdich.exe"; Parameters: "quit"; Flags: runhidden; RunOnceId: "quit"

[Code]
{ A running program cannot be replaced. This also ends one that was started from another folder. }
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  ExtractTemporaryFile('sdich.exe');
  Exec(ExpandConstant('{tmp}\sdich.exe'), 'quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;
