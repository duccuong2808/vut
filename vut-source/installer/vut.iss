; Bộ cài Vụt (Inno Setup 6.7 trở lên). Cài cho tài khoản đang dùng, không cần quyền quản trị.
; Build tay: ISCC.exe /DAppVersion=0.1.1 vut.iss   (sau khi chạy cargo build --release)

#ifndef AppVersion
  #error Thieu /DAppVersion=x.y.z
#endif
#ifndef SourceExe
  #define SourceExe "..\vut\target\release\vut.exe"
#endif
#ifndef OutputName
  #define OutputName "vut-" + AppVersion + "-windows-x64-setup"
#endif

[Setup]
; Không đổi AppId: Windows dựa vào nó để biết đây là bản nâng cấp
AppId={{7ABA4E92-B9A2-441E-BACC-AB7148417F69}
AppName=Vụt
AppVersion={#AppVersion}
AppVerName=Vụt {#AppVersion}
AppPublisher=CuongND
AppPublisherURL=https://github.com/duccuong2808/vut
AppSupportURL=https://github.com/duccuong2808/vut/issues
AppUpdatesURL=https://github.com/duccuong2808/vut/releases
VersionInfoVersion={#AppVersion}
MinVersion=10.0
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
PrivilegesRequired=lowest
; Cùng chỗ với install-vut.ps1: %LOCALAPPDATA%\Programs\Vut
DefaultDirName={autopf}\Vut
DisableProgramGroupPage=yes
UsePreviousTasks=no
; Tự đóng Vụt trong [Code] để nó kịp lưu ghi chú đang gõ
CloseApplications=no
SetupIconFile=..\vut\res\vut.ico
UninstallDisplayIcon={app}\vut.exe
UninstallDisplayName=Vụt
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
OutputDir=output
OutputBaseFilename={#OutputName}

[Languages]
Name: "vi"; MessagesFile: "Vietnamese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
vi.Autostart=Chạy cùng Windows
en.Autostart=Start with Windows
vi.StillRunning=Vụt đang chạy và chưa đóng được. Hãy thoát Vụt (chuột phải biểu tượng ở khay hệ thống, chọn Thoát) rồi thử lại.
en.StillRunning=Vụt is still running and could not be closed. Quit it from its tray icon, then try again.

[Tasks]
; Đã bật sẵn từ trước thì giữ nguyên, không hỏi lại
Name: "autostart"; Description: "{cm:Autostart}"; Flags: unchecked; Check: not AutostartOn

[Files]
Source: "{#SourceExe}"; DestDir: "{app}"; DestName: "vut.exe"; Flags: ignoreversion

[Icons]
; Tên không dấu để gõ "vut" trong Start là thấy
Name: "{autoprograms}\Vut"; Filename: "{app}\vut.exe"; WorkingDir: "{app}"

[Run]
Filename: "{app}\vut.exe"; Description: "{cm:LaunchProgram,Vụt}"; Flags: nowait postinstall skipifsilent

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  WM_CLOSE = $0010;

function AutostartOn: Boolean;
begin
  Result := RegValueExists(HKCU, RunKey, 'Vut');
end;

{ Bảo Vụt tự thoát rồi chờ tối đa 10 giây; mutex mất nghĩa là tiến trình đã kết thúc }
function StopVut: Boolean;
var
  H: HWND;
  I: Integer;
begin
  H := FindWindowByClassName('VutLauncher');
  if H <> 0 then
    PostMessage(H, WM_CLOSE, 0, 0);
  for I := 1 to 50 do begin
    if not CheckForMutexes('Local\Vut.SingleInstance') then
      break;
    Sleep(200);
  end;
  Result := not CheckForMutexes('Local\Vut.SingleInstance');
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  Result := '';
  if not StopVut then
    Result := CustomMessage('StillRunning');
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  { Ghi lại cả khi đã bật từ trước, vì có thể nó đang trỏ tới bản portable ở chỗ khác }
  if (CurStep = ssPostInstall) and (AutostartOn or WizardIsTaskSelected('autostart')) then
    RegWriteStringValue(HKCU, RunKey, 'Vut', '"' + ExpandConstant('{app}\vut.exe') + '" --background');
end;

{ Lịch sử clipboard, cài đặt và ghi chú được giữ lại khi gỡ }
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
var
  Command: String;
begin
  if CurUninstallStep = usAppMutexCheck then begin
    while not StopVut do
      if SuppressibleMsgBox(CustomMessage('StillRunning'), mbError, MB_RETRYCANCEL, IDCANCEL) <> IDRETRY then
        Abort;
  end;
  if CurUninstallStep = usPostUninstall then
    if RegQueryStringValue(HKCU, RunKey, 'Vut', Command) and
       (Pos(Lowercase(ExpandConstant('{app}\vut.exe')), Lowercase(Command)) > 0) then
      RegDeleteValue(HKCU, RunKey, 'Vut');
end;
