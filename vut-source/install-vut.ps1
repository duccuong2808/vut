# Bản build cạnh mã nguồn (cargo build --release trong thư mục vut); nếu chưa có thì -Exe chỉ đường khác
param([string]$Exe = (Join-Path $PSScriptRoot 'vut\target\release\vut.exe'))
$ErrorActionPreference = 'Stop'
$src = $Exe
if (-not (Test-Path $src)) { throw "Khong thay file build: $src  (chay 'cargo build --release' trong thu muc vut truoc)" }

$dir = Join-Path $env:LOCALAPPDATA 'Programs\Vut'
New-Item -ItemType Directory -Force $dir | Out-Null
# Bảo Vụt tự thoát (WM_CLOSE) để nó kịp lưu ghi chú đang gõ; không ép dừng
$old = @(Get-Process vut -ErrorAction SilentlyContinue)
if ($old) {
    Add-Type -Namespace Vut -Name Win -MemberDefinition @'
[DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr FindWindowW(string c, string t);
[DllImport("user32.dll")] public static extern bool PostMessageW(IntPtr h, uint m, IntPtr w, IntPtr l);
'@
    $h = [Vut.Win]::FindWindowW('VutLauncher', [NullString]::Value)
    if ($h -ne [IntPtr]::Zero) { [void][Vut.Win]::PostMessageW($h, 0x0010, [IntPtr]::Zero, [IntPtr]::Zero) }
    $old | Wait-Process -Timeout 10 -ErrorAction SilentlyContinue
    if (Get-Process -Id $old.Id -ErrorAction SilentlyContinue) { throw 'Vut chua thoat, chua thay file nao. Hay thoat Vut (go "quit" trong Vut) roi chay lai.' }
}
for ($i = 0; $i -lt 20; $i++) {
    try { Copy-Item $src (Join-Path $dir 'vut.exe') -Force -ErrorAction Stop; break }
    catch { Start-Sleep -Milliseconds 300 }
}

$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Vut.lnk'
$sh = New-Object -ComObject WScript.Shell
$s = $sh.CreateShortcut($lnk)
$s.TargetPath = Join-Path $dir 'vut.exe'
$s.WorkingDirectory = $dir
$s.Description = 'Vut - launcher'
$s.Save()

Start-Process (Join-Path $dir 'vut.exe')
Start-Sleep 2
$p = Get-Process vut -ErrorAction SilentlyContinue
"Installed: $(Join-Path $dir 'vut.exe')"
"Shortcut:  $lnk"
"Running:   $([bool]$p)"
