param([int]$Seconds=300)
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$profileDir=Join-Path $root "target\idle-$PID"
$fixture=Join-Path $profileDir 'Projects'
[void][IO.Directory]::CreateDirectory($fixture)
foreach($i in 1..1000){[IO.File]::WriteAllText((Join-Path $fixture "$i.md"),"test")}
$env:BULL_TEST_PROFILE=$profileDir
$exe=Join-Path $profileDir 'BULL.exe'
Copy-Item -LiteralPath (Join-Path $root 'target\release\bull-native.exe') -Destination $exe
[IO.File]::WriteAllText((Join-Path $profileDir 'config.toml'),"launch_at_startup=false`n[sources.files]`nroots=['$fixture']")
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class IdleProbe{
[DllImport("user32.dll", CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string cls,string text);
[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr w,uint msg,IntPtr a,IntPtr b);
[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr w);
}
'@
$p=Start-Process -FilePath $exe -ArgumentList '--hidden' -WindowStyle Hidden -PassThru
$w=[IntPtr]::Zero
try {
 Start-Sleep -Seconds 6
 $w=[IdleProbe]::FindWindow("BULL.Test.$profileDir","BULL")
 if($w -eq 0 -or [IdleProbe]::IsWindowVisible($w)){throw "Hidden launch failed, window $w, process exited $($p.HasExited), code $($p.ExitCode)"}
 $p.Refresh()
 $cpu=$p.TotalProcessorTime.TotalMilliseconds
 $time=[Diagnostics.Stopwatch]::StartNew()
 "Hidden baseline PID $($p.Id) · working set $($p.WorkingSet64) bytes"
 $samples=@()
 while ($time.Elapsed.TotalSeconds -lt $Seconds){
  Start-Sleep -Seconds 5
  if($p.HasExited){throw "Exited during idle test"}
  $p.Refresh()
  $samples+=$p.WorkingSet64
 }
 $usage=100*($p.TotalProcessorTime.TotalMilliseconds-$cpu)/$time.Elapsed.TotalMilliseconds/[Environment]::ProcessorCount
 $mem=Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)"|Select-Object -ExpandProperty WorkingSetPrivate
 [pscustomobject]@{Seconds=$time.Elapsed.TotalSeconds;CpuPercent=$usage;PrivateWorkingSet=$mem;PeakWorkingSet=($samples|Measure-Object -Maximum).Maximum;SHA256=(Get-FileHash -LiteralPath $exe).Hash}|ConvertTo-Json
} finally {
 if($w -ne 0){[void][IdleProbe]::PostMessage($w,18,0,0)}
 if(-not $p.WaitForExit(5000)){$p.Kill()}
}
