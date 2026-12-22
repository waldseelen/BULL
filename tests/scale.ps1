param([int]$Files=200000,[int]$Toggles=200)
# Isolated-profile measurement: real indexed files -> memory, then hotkey receipt -> visible window latency.
$ErrorActionPreference='Stop'
$root=(Resolve-Path (Join-Path $PSScriptRoot '..')).Path
$fixture=Join-Path $root "target\scale-fixture-$Files"
if(-not (Test-Path (Join-Path $fixture 'done'))){
 $make=[Diagnostics.Stopwatch]::StartNew()
 for($d=0;$d -lt [Math]::Ceiling($Files/400);$d++){
  $dir=[IO.Directory]::CreateDirectory((Join-Path $fixture "folder$d")).FullName
  for($i=$d*400;$i -lt [Math]::Min($Files,($d+1)*400);$i++){[IO.File]::Create((Join-Path $dir "lecture-$i.md")).Dispose()}
 }
 [IO.File]::WriteAllText((Join-Path $fixture 'done'),'')
 "Fixture: $Files files in $([int]$make.Elapsed.TotalSeconds) s"
}
$profileDir=Join-Path $root "target\scale-$PID"
[void][IO.Directory]::CreateDirectory($profileDir)
$env:BULL_TEST_PROFILE=$profileDir
$exe=Join-Path $profileDir 'BULL.exe'
Copy-Item -LiteralPath (Join-Path $root 'dist\BULL.exe') -Destination $exe
[IO.File]::WriteAllText((Join-Path $profileDir 'config.toml'),"launch_at_startup=false`nhide_on_blur=false`n[sources.files]`nmax_entries=$($Files+10000)`nroots=['$fixture']")
Add-Type -TypeDefinition @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class ScaleProbe{
[DllImport("user32.dll", CharSet=CharSet.Unicode)]public static extern IntPtr FindWindow(string cls,string text);
[DllImport("user32.dll")]public static extern bool PostMessage(IntPtr w,uint msg,IntPtr a,IntPtr b);
[DllImport("user32.dll")]public static extern bool IsWindowVisible(IntPtr w);
[DllImport("user32.dll")]public static extern IntPtr GetDlgItem(IntPtr w,int id);
[DllImport("user32.dll", CharSet=CharSet.Unicode)]public static extern IntPtr SendMessage(IntPtr w,uint msg,IntPtr a,string b);
[DllImport("user32.dll", CharSet=CharSet.Unicode)]public static extern IntPtr SendMessage(IntPtr w,uint msg,IntPtr a,StringBuilder b);
public static double Toggle(IntPtr w,bool want){
 var t=System.Diagnostics.Stopwatch.StartNew();
 PostMessage(w,0x0312,new IntPtr(1),IntPtr.Zero);
 while(IsWindowVisible(w)!=want){ if(t.ElapsedMilliseconds>3000) return -1; }
 return t.Elapsed.TotalMilliseconds;
}
public static bool Hide(IntPtr w,IntPtr edit){
 for(int i=0;i<3;i++){
  PostMessage(edit,0x0100,new IntPtr(27),IntPtr.Zero);
  var t=System.Diagnostics.Stopwatch.StartNew();
  while(t.ElapsedMilliseconds<500){ if(!IsWindowVisible(w)) return true; }
 }
 return false;
}
}
'@
function Stats($v){$s=$v|Sort-Object;[pscustomobject]@{Median=[Math]::Round($s[[int]($s.Count/2)],2);P95=[Math]::Round($s[[int]($s.Count*0.95)],2);Worst=[Math]::Round($s[-1],2)}}
$p=Start-Process -FilePath $exe -ArgumentList '--hidden' -PassThru
$w=[IntPtr]::Zero
try {
 $clock=[Diagnostics.Stopwatch]::StartNew()
 do { Start-Sleep -Milliseconds 100; $w=[ScaleProbe]::FindWindow("BULL.Test.$profileDir","BULL") } while($w -eq 0 -and $clock.Elapsed.TotalSeconds -lt 10)
 if($w -eq 0){throw "Window not found, exited $($p.HasExited)"}
 # Indexing is done when process CPU time stays flat for 3 s.
 $last=-1;$flat=0
 while($flat -lt 3){Start-Sleep 1;$p.Refresh();$cpu=$p.TotalProcessorTime.TotalMilliseconds;if($cpu-$last -lt 20){$flat++}else{$flat=0};$last=$cpu;if($clock.Elapsed.TotalSeconds -gt 300){throw 'Indexing did not settle'}}
 $indexed=$clock.Elapsed.TotalSeconds-3
 Start-Sleep 5; $p.Refresh()
 $private=(Get-CimInstance Win32_PerfFormattedData_PerfProc_Process -Filter "IDProcess=$($p.Id)").WorkingSetPrivate
 $mem=[pscustomobject]@{IndexSeconds=[Math]::Round($indexed,1);PrivateWorkingSetMB=[Math]::Round($private/1e6,1);CommitMB=[Math]::Round($p.PrivateMemorySize64/1e6,1);PeakWorkingSetMB=[Math]::Round($p.PeakWorkingSet64/1e6,1)}
 # Prove the last file is searchable through the accessible result list.
 $show=@()
 if([ScaleProbe]::Toggle($w,$true) -lt 0){throw 'Show failed'}
 $edit=[ScaleProbe]::GetDlgItem($w,101);$list=[ScaleProbe]::GetDlgItem($w,102)
 $needle="lecture-$($Files-1)"
 [void][ScaleProbe]::SendMessage($edit,0x000C,[IntPtr]::Zero,$needle)
 $sb=New-Object Text.StringBuilder 1024;$found=$false;$clock.Restart()
 while(-not $found -and $clock.ElapsedMilliseconds -lt 3000){Start-Sleep -Milliseconds 20;if([int][ScaleProbe]::SendMessage($list,0x018B,[IntPtr]::Zero,[Text.StringBuilder]$null) -gt 0){[void][ScaleProbe]::SendMessage($list,0x0189,[IntPtr]::Zero,$sb);$found=$sb.ToString() -like "*$needle*"}}
 if(-not $found){throw "Last file $needle not found in results ('$sb')"}
 [void][ScaleProbe]::SendMessage($edit,0x000C,[IntPtr]::Zero,"")
 if(-not [ScaleProbe]::Hide($w,$edit)){throw "Hide failed"}
 for($i=0;$i -lt $Toggles;$i++){
  Start-Sleep -Milliseconds 30
  $s=[ScaleProbe]::Toggle($w,$true); if($s -lt 0){throw "Show $i timed out"}; $show+=$s
  Start-Sleep -Milliseconds 30
  if(-not [ScaleProbe]::Hide($w,$edit)){throw "Hide $i timed out"}
 }
 [pscustomobject]@{Files=$Files;LastFileFound=$sb.ToString();Memory=$mem;HotkeyToVisibleMs=(Stats $show)}|ConvertTo-Json -Depth 3
} finally {
 if($w -ne 0){[void][ScaleProbe]::PostMessage($w,0x0012,0,0)}
 if(-not $p.WaitForExit(5000)){$p.Kill()}
}
