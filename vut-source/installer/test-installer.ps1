# Cài, nâng cấp khi Vụt đang chạy, rồi gỡ. Dùng trên máy build; sẽ ghi đè và gỡ bản Vụt đang cài.
param([Parameter(Mandatory)][string]$Setup, [Parameter(Mandatory)][string]$Version)
$ErrorActionPreference = 'Stop'
$dir = Join-Path $env:LOCALAPPDATA 'Programs\Vut'
$exe = Join-Path $dir 'vut.exe'
$lnk = Join-Path ([Environment]::GetFolderPath('Programs')) 'Vut.lnk'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$uninstall = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\{7ABA4E92-B9A2-441E-BACC-AB7148417F69}_is1'
$data = Join-Path $env:LOCALAPPDATA 'Vut'

function Check($name, $ok) { if (-not $ok) { throw "FAIL: $name" }; "ok    $name" }
function RunValue { (Get-ItemProperty $run -Name Vut -ErrorAction SilentlyContinue).Vut }
function Launch($path, $arguments) {
    $p = Start-Process $path $arguments -PassThru
    if (-not $p.WaitForExit(90000)) { throw "FAIL: timeout: $path" }
    if ($p.ExitCode -ne 0) { throw "FAIL: exit code $($p.ExitCode): $path" }
}
function StartVut {
    Start-Process $exe '--background'
    Start-Sleep -Seconds 4
    Check 'Vut is running' ([bool](Get-Process vut -ErrorAction SilentlyContinue))
}
$quiet = '/VERYSILENT /SUPPRESSMSGBOXES /NORESTART'

"--- install"
Launch $Setup "$quiet /TASKS=autostart"
Check 'exe installed' (Test-Path $exe)
Check 'exe version' ((Get-Item $exe).VersionInfo.ProductVersion -eq $Version)
Check 'Start Menu shortcut' (Test-Path $lnk)
$entry = Get-ItemProperty $uninstall
Check 'listed in Windows Settings' ($entry.DisplayName -eq "V$([char]0x1EE5)t" -and $entry.DisplayVersion -eq $Version)
Check 'autostart' ((RunValue) -eq "`"$exe`" --background")

"--- upgrade while running"
StartVut
Launch $Setup $quiet
Check 'Vut was closed' (-not (Get-Process vut -ErrorAction SilentlyContinue))
Check 'autostart kept' ((RunValue) -eq "`"$exe`" --background")

"--- uninstall while running"
StartVut
Launch (Join-Path $dir 'unins000.exe') $quiet
for ($i = 0; $i -lt 50 -and (Test-Path $dir); $i++) { Start-Sleep -Milliseconds 200 }
Check 'Vut was closed' (-not (Get-Process vut -ErrorAction SilentlyContinue))
Check 'program folder removed' (-not (Test-Path $dir))
Check 'shortcut removed' (-not (Test-Path $lnk))
Check 'removed from Windows Settings' (-not (Test-Path $uninstall))
Check 'autostart removed' ($null -eq (RunValue))
Check 'user data kept' (Test-Path (Join-Path $data 'config.ini'))
