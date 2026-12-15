param([string]$Theme, [string]$Wt, [string]$Out, [int]$Count = 25)
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Drawing, System.Windows.Forms
Add-Type @"
using System; using System.Runtime.InteropServices;
public static class W {
  [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
  [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, int d, IntPtr e);
  [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
  [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
  [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
  [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L, T, R, B; }
  [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X, Y; }
  public static void Click(int x, int y) { SetCursorPos(x, y); mouse_event(2,0,0,0,IntPtr.Zero); mouse_event(4,0,0,0,IntPtr.Zero); }
  public static void Wheel(int x, int y, int d) { SetCursorPos(x, y); mouse_event(0x800,0,0,d,IntPtr.Zero); }
}
"@
function Find2($r, $re) {
  @($r.FindAll([System.Windows.Automation.TreeScope]::Descendants, [System.Windows.Automation.Condition]::TrueCondition) | Where-Object { $_.Current.Name -match $re })
}
function Log($m) { $m | Tee-Object -FilePath "$Out\app-run-$Theme.log" -Append | Out-Host }

# Isolated profile with $Count workflows
$prof = Join-Path $env:TEMP "ahw-qa164-$Theme"
if (Test-Path $prof) { Remove-Item -Recurse -Force $prof }
$wfroot = "$prof\AHWorkflow\workflows"
$src = Get-Content "$Wt\examples\1-chain\workflow.json" -Raw | ConvertFrom-Json
1..$Count | ForEach-Object {
  $n = 'wf{0:D2}' -f $_
  New-Item -ItemType Directory -Force "$wfroot\$n" | Out-Null
  $src | Add-Member -NotePropertyName name -NotePropertyValue $n -Force
  $src | ConvertTo-Json -Depth 30 | Set-Content -Encoding utf8NoBOM "$wfroot\$n\workflow.json"
}
@{ theme = $Theme; window = @{ x = 40; y = 40; width = 1000; height = 640 }; open_tabs = @('wf01') } |
  ConvertTo-Json | Set-Content -Encoding utf8NoBOM "$prof\AHWorkflow\settings.json"
$before = Get-Content "$prof\AHWorkflow\settings.json" -Raw

$psi = New-Object System.Diagnostics.ProcessStartInfo "$Wt\target\debug\ahw-app.exe"
$psi.EnvironmentVariables['USERPROFILE'] = $prof
$psi.UseShellExecute = $false
$p = [System.Diagnostics.Process]::Start($psi)
$h = [IntPtr]::Zero
$pc = New-Object System.Windows.Automation.PropertyCondition([System.Windows.Automation.AutomationElement]::ProcessIdProperty, $p.Id)
for ($i = 0; $i -lt 90; $i++) {
  Start-Sleep -Milliseconds 500
  $wins = [System.Windows.Automation.AutomationElement]::RootElement.FindAll([System.Windows.Automation.TreeScope]::Children, $pc)
  $win = $wins | Where-Object { $_.Current.BoundingRectangle.Width -gt 200 } | Select-Object -First 1
  if ($win -and (Find2 $win '^Thêm workflow$')) { $h = [IntPtr]$win.Current.NativeWindowHandle; break }
}
if ($h -eq [IntPtr]::Zero) { throw "app window not found" }
Start-Sleep -Seconds 5
[W]::SetForegroundWindow($h) | Out-Null
$c = New-Object W+RECT; [W]::GetClientRect($h, [ref]$c) | Out-Null
$o = New-Object W+POINT; [W]::ClientToScreen($h, [ref]$o) | Out-Null
Log "theme=$Theme client=$($c.R)x$($c.B) at $($o.X),$($o.Y) workflows=$Count"

$root = [System.Windows.Automation.AutomationElement]::FromHandle($h)
$TS = [System.Windows.Automation.TreeScope]::Descendants
function Find($re) {
  $all = $root.FindAll($TS, [System.Windows.Automation.Condition]::TrueCondition)
  @($all | Where-Object { $_.Current.Name -match $re })
}
function Shot($name) {
  $bmp = New-Object System.Drawing.Bitmap $c.R, $c.B
  $g = [System.Drawing.Graphics]::FromImage($bmp)
  $g.CopyFromScreen($o.X, $o.Y, 0, 0, $bmp.Size)
  $bmp.Save("$Out\$name.png"); $g.Dispose(); $bmp.Dispose()
  Log "shot $name.png"
}
function ClickEl($el) {
  $r = $el.Current.BoundingRectangle
  [W]::Click([int]($r.X + $r.Width / 2), [int]($r.Y + $r.Height / 2))
}

$plus = (Find '^Thêm workflow$')[0]
$plusTop = $plus.Current.BoundingRectangle.Y
Log "+ button y=$plusTop"
ClickEl $plus; Start-Sleep -Milliseconds 800
$items = Find '^wf\d\d$' | Where-Object { $_.Current.ControlType.ProgrammaticName -ne 'ControlType.TabItem' }
$plusAfter = (Find '^Thêm workflow$')[0].Current.BoundingRectangle.Y
Log "+ button y after open=$plusAfter (page did not shift: $($plusAfter -eq $plusTop))"
$bottom = $o.Y + $c.B
$menuItems = $items | ForEach-Object { $_.Current.BoundingRectangle }
$maxB = ($menuItems | Measure-Object -Property Bottom -Maximum).Maximum
Log "menu entries found=$($items.Count) lowest bottom=$maxB window bottom=$bottom"
Shot "$Theme-1000x640-add-menu-$Count-workflows"

# Scroll inside the menu with the real wheel, then click the last workflow
$first = (Find '^\+ Tạo workflow$')[0].Current.BoundingRectangle
1..30 | ForEach-Object { [W]::Wheel([int]($first.X + $first.Width / 2), [int]($first.Y + 120), -120); Start-Sleep -Milliseconds 80 }
Start-Sleep -Milliseconds 600
$plusScrolled = (Find '^Thêm workflow$')[0].Current.BoundingRectangle.Y
$last = (Find ('^wf{0:D2}$' -f $Count))
$lr = $last[-1].Current.BoundingRectangle
Log "after wheel: + button y=$plusScrolled; last entry y=$($lr.Y) bottom=$($lr.Bottom) (client y=$($lr.Y - $o.Y)) inside window=$($lr.Bottom -le $bottom -and $lr.Y -ge $o.Y)"
Shot "$Theme-1000x640-add-menu-$Count-workflows-scrolled"
ClickEl $last[-1]; Start-Sleep -Milliseconds 900
$tab = Find ('^Tùy chọn tab wf{0:D2}$' -f $Count)
Log "clicked last entry; tab opened: $($tab.Count -ge 1)"
Shot "$Theme-1000x640-last-workflow-opened"

$p.CloseMainWindow() | Out-Null; Start-Sleep -Seconds 2
if (!$p.HasExited) { $p.Kill() }
Log "done"
