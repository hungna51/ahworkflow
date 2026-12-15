Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public class W {
 [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
 [DllImport("user32.dll")] public static extern bool MoveWindow(IntPtr h,int x,int y,int w,int ht,bool r);
 [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
 [DllImport("user32.dll")] public static extern bool PrintWindow(IntPtr h, IntPtr hdc, uint f);
 [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
 [DllImport("user32.dll")] public static extern void mouse_event(uint f,int x,int y,uint d,int e);
 [DllImport("user32.dll")] public static extern bool SetCursorPos(int x,int y);
 [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L,T,R,B; }
}
"@
[W]::SetProcessDPIAware() | Out-Null
$script:AC = [System.Windows.Automation.AutomationElement]
function Get-Win($procId) {
  $cond = New-Object System.Windows.Automation.PropertyCondition($AC::ProcessIdProperty, $procId)
  $AC::RootElement.FindFirst('Children', $cond)
}
function Get-All($win) {
  $all = $win.FindAll('Descendants', [System.Windows.Automation.Condition]::TrueCondition)
  foreach ($e in $all) {
    $c = $e.Current
    if ($c.ControlType.ProgrammaticName -match 'Button|Edit|Text|CheckBox|Hyperlink|ListItem|TabItem|Document') {
      if ($c.Name -or $c.AutomationId) { [pscustomobject]@{T=$c.ControlType.ProgrammaticName.Replace('ControlType.',''); N=$c.Name; Id=$c.AutomationId; Off=$c.IsOffscreen; R=$c.BoundingRectangle; E=$e} }
    }
  }
}
function Find-El($win,$name,$type) {
  Get-All $win | ? { $_.N -eq $name -and (-not $type -or $_.T -eq $type) -and -not $_.Off } | Select -First 1
}
function Click-El($el) {
  $r = $el.R; $x=[int]($r.X + $r.Width/2); $y=[int]($r.Y + $r.Height/2)
  [W]::SetCursorPos($x,$y) | Out-Null; Start-Sleep -Milliseconds 80
  [W]::mouse_event(2,0,0,0,0); [W]::mouse_event(4,0,0,0,0)
}
function Shot($procId,$path) {
  $w = Get-Win $procId; $h = [IntPtr]$w.Current.NativeWindowHandle
  $r = New-Object W+RECT; [W]::GetWindowRect($h,[ref]$r) | Out-Null
  $bmp = New-Object System.Drawing.Bitmap ($r.R-$r.L),($r.B-$r.T)
  $g = [System.Drawing.Graphics]::FromImage($bmp); $hdc=$g.GetHdc(); [W]::PrintWindow($h,$hdc,2) | Out-Null; $g.ReleaseHdc($hdc)
  $bmp.Save($path); $g.Dispose(); $bmp.Dispose(); "$($r.R-$r.L)x$($r.B-$r.T)"
}
