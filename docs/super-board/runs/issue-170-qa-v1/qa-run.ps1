param([string]$Theme, [string]$Wt, [string]$Out, [int]$Width = 1000, [int]$Height = 640)
# Opens one workflow with a block of every group in an isolated profile at 1000 x 640 and screenshots it.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, int d, IntPtr e);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(2,0,0,0,IntPtr.Zero); mouse_event(4,0,0,0,IntPtr.Zero); }
}
"@
function Log($m) { $m | Tee-Object -FilePath "$Out\app-run-$Theme.log" -Append | Out-Host }

$prof = Join-Path $env:TEMP "ahw-qa170-$Theme"
if (Test-Path $prof) { Remove-Item -Recurse -Force $prof }
$wf = "$prof\AHWorkflow\workflows\mau"
New-Item -ItemType Directory -Force $wf | Out-Null
Copy-Item "$Out\workflow.json" "$wf\workflow.json"
@{ theme = $Theme; window = @{ x = 40; y = 40; width = $Width; height = $Height }; open_tabs = @('mau') } |
  ConvertTo-Json | Set-Content -Encoding utf8NoBOM "$prof\AHWorkflow\settings.json"

$psi = New-Object System.Diagnostics.ProcessStartInfo "$Wt\target\debug\ahw-app.exe"
$psi.EnvironmentVariables['USERPROFILE'] = $prof
$psi.UseShellExecute = $false
$p = [System.Diagnostics.Process]::Start($psi)
$h = [IntPtr]::Zero
$pc = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)
for ($i = 0; $i -lt 90 -and $h -eq [IntPtr]::Zero; $i++) {
  Start-Sleep -Milliseconds 500
  $win = [System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $pc) |
    Where-Object { $_.Current.BoundingRectangle.Width -gt 200 } | Select-Object -First 1
  if ($win) { $h = [IntPtr]$win.Current.NativeWindowHandle }
}
if ($h -eq [IntPtr]::Zero) { throw "app window not found" }
Start-Sleep -Seconds 8
[W]::SetForegroundWindow($h) | Out-Null
Start-Sleep -Milliseconds 500
$c = New-Object W+RECT; [W]::GetClientRect($h, [ref]$c) | Out-Null
$o = New-Object W+POINT; [W]::ClientToScreen($h, [ref]$o) | Out-Null
Log "theme=$Theme client=$($c.R)x$($c.B) at $($o.X),$($o.Y)"
function Shot($name) {
  $bmp = New-Object System.Drawing.Bitmap $c.R, $c.B
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($o.X, $o.Y, 0, 0, $bmp.Size)
  $bmp.Save("$Out\$name.png"); $g.Dispose(); $bmp.Dispose()
  Log "shot $name.png"
}
Shot "$Theme-${Width}x$Height"
# "Căn vừa khung" (fit) button, then the whole workflow is in view.
if ($Width -eq 1000) {
  [W]::Click($o.X + 483, $o.Y + 569); Start-Sleep -Seconds 2
  Shot "$Theme-${Width}x$Height-fit"
}
$p.Kill(); $p.WaitForExit()
