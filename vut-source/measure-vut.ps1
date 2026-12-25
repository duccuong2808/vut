param([int]$Seconds = 60)
# Đo Vụt khi để yên: bộ nhớ, số luồng, handle, và CPU tiêu thụ trong $Seconds giây.
$p = Get-Process vut -ErrorAction Stop | Select-Object -First 1
$cpu0 = $p.TotalProcessorTime
$t0 = Get-Date
Start-Sleep -Seconds $Seconds
$p.Refresh()
$used = ($p.TotalProcessorTime - $cpu0).TotalMilliseconds
$wall = ((Get-Date) - $t0).TotalMilliseconds
"Uptime:        {0:N0} s" -f ((Get-Date) - $p.StartTime).TotalSeconds
"Working set:   {0:N1} MB" -f ($p.WorkingSet64 / 1MB)
"Private bytes: {0:N1} MB" -f ($p.PrivateMemorySize64 / 1MB)
"Peak WS:       {0:N1} MB" -f ($p.PeakWorkingSet64 / 1MB)
"Threads:       {0}" -f $p.Threads.Count
"Handles:       {0}" -f $p.HandleCount
"GDI/USER:      {0} / {1}" -f (Add-Type -Name G -Namespace W -PassThru -MemberDefinition '[DllImport("user32.dll")] public static extern uint GetGuiResources(System.IntPtr h, uint f);')::GetGuiResources($p.Handle, 0), [W.G]::GetGuiResources($p.Handle, 1)
"Idle CPU:      {0:N0} ms in {1:N0} s  ({2:N3} %)" -f $used, ($wall / 1000), (100 * $used / $wall)
"Total CPU:     {0:N1} s since start" -f $p.TotalProcessorTime.TotalSeconds
$cfg = Join-Path $env:LOCALAPPDATA 'Vut\config.ini'
$clip = Join-Path $env:LOCALAPPDATA 'Vut\clipboard'
if (Test-Path $clip) { "Clipboard dir: {0:N1} MB, {1} files" -f ((Get-ChildItem $clip -Recurse -File | Measure-Object Length -Sum).Sum / 1MB), (Get-ChildItem $clip -Recurse -File).Count }
