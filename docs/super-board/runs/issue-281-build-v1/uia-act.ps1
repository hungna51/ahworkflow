param([string]$Do, [string]$Pat = "", [string]$Out = "")
$S = "C:\Users\oftby\AppData\Local\Temp\claude\s\819198264777\scratchpad"
. "D:\dev\ahworkflow\.claude\worktrees\issue-281-build\docs\super-board\runs\issue-279-qa-v1\uia-driver.ps1"
$pid0 = [int](Get-Content "$S\pid.txt")
$w = Get-Win $pid0
[W]::SetForegroundWindow([IntPtr]$w.Current.NativeWindowHandle) | Out-Null
switch ($Do) {
 "list" { Get-All $w | % { "$($_.T) | $($_.N) | off=$($_.Off) | $([int]$_.R.X),$([int]$_.R.Y),$([int]$_.R.Width)x$([int]$_.R.Height)" } }
 "click" { $e = Get-All $w | ? { $_.N -match $Pat -and -not $_.Off -and $_.T -match 'Button|ListItem|Hyperlink|CheckBox' } | Select -First 1; if ($e) { Click-El $e; "clicked: $($e.N)" } else { "NOT FOUND $Pat" } }
 "shot" { Shot $pid0 "$S\$Out.png" }
 "size" { $a = $Pat -split 'x'; [W]::MoveWindow([IntPtr]$w.Current.NativeWindowHandle, 20, 20, [int]$a[0], [int]$a[1], $true) | Out-Null; "ok" }
 "kill" { Stop-Process -Id $pid0 -Force; "killed" }
}
switch ($Do) {
 "xy" { $a = $Pat -split ','; [W]::SetCursorPos([int]$a[0],[int]$a[1]) | Out-Null; Start-Sleep -Milliseconds 80; [W]::mouse_event(2,0,0,0,0); [W]::mouse_event(4,0,0,0,0); "clicked $Pat" }
 "keys" { [System.Windows.Forms.SendKeys]::SendWait($Pat); "sent" }
}
