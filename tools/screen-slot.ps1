# Gives an agent the owner's screen for a live check without asking in the chat.
#   powershell -ExecutionPolicy Bypass -File tools\screen-slot.ps1 -Minutes 5 -What "..."   waits for a free screen, warns, exit 0 = begin
#   ... -IdleMinutes 0   the owner has just said "the screen is free": only the countdown is left
#   ... -Status   before every check: exit 0 = go on, 5 = the owner pressed Stop or the time is over
#   ... -Done     at the end: the screen is free again
# It closes nothing of the owner's: what stands in the way is named in the notice, and the countdown waits for it.
param(
  [int]$Minutes = 5,
  [string]$What = "живая проверка Aisana",
  [string]$Who = "Sonnet",
  [int]$IdleMinutes = 5,
  [int]$Countdown = 60,
  [int]$WaitMinutes = 480,
  [switch]$Status,
  [switch]$Done,
  [switch]$Banner,
  [string]$Preview
)
$ErrorActionPreference = "Stop"
$dir = Join-Path ([Environment]::GetFolderPath("LocalApplicationData")) "AisanaScreenSlot"
$slot = Join-Path $dir "slot.txt"
$stop = Join-Path $dir "stop.txt"
if (-not (Test-Path $dir)) { New-Item -ItemType Directory $dir | Out-Null }

function Get-SlotEnd {
  try { [datetime]::Parse((Get-Content $slot -TotalCount 1 -ErrorAction Stop), [cultureinfo]::InvariantCulture) } catch { $null }
}

if ($Status) {
  $end = Get-SlotEnd
  if (Test-Path $stop) { "STOP: the owner took the screen back"; exit 5 }
  if (-not $end -or (Get-Date) -gt $end) { "STOP: the time is over, ask for a new slot"; exit 5 }
  "GO: {0:n0} s left" -f ($end - (Get-Date)).TotalSeconds
  exit 0
}
if ($Done) {
  if (Test-Path $slot) { Remove-Item $slot }
  "The screen is free"
  exit 0
}

Add-Type -ReferencedAssemblies System.Windows.Forms, System.Drawing -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
using System.Windows.Forms;
public static class SlotWin {
  [StructLayout(LayoutKind.Sequential)] struct LII { public uint size; public uint time; }
  [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LII i);
  [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
  [DllImport("user32.dll")] public static extern bool SetWindowDisplayAffinity(IntPtr w, uint how);
  [DllImport("shell32.dll")] static extern int SHQueryUserNotificationState(out int s);
  public static double Idle() {
    LII i = new LII(); i.size = (uint)Marshal.SizeOf(i); GetLastInputInfo(ref i);
    return unchecked((uint)Environment.TickCount - i.time) / 1000.0;
  }
  // 5 and 6: a usual desktop. Others: locked, a full screen program, a game, a presentation.
  public static bool Desktop() { int s; return SHQueryUserNotificationState(out s) == 0 && (s == 5 || s == 6); }
}
// A window that never takes the focus.
public class SlotForm : Form {
  protected override bool ShowWithoutActivation { get { return true; } }
  protected override CreateParams CreateParams { get { CreateParams p = base.CreateParams; p.ExStyle |= 0x08000088; return p; } }
}
'@
[void][SlotWin]::SetProcessDPIAware()
Add-Type -AssemblyName System.Windows.Forms, System.Drawing

# What would spoil a check: another Aisana answers too, RivaTuner draws over the windows.
function Get-Blockers {
  $names = @()
  $mine = [Environment]::GetFolderPath("LocalApplicationData") + "\Aisana\"
  foreach ($p in Get-Process aisana-agent -ErrorAction SilentlyContinue) {
    if (-not $p.Path -or $p.Path.StartsWith($mine, "OrdinalIgnoreCase") -or $p.Path -like "*\aisana-smart-2\*") { $names += "Aisana" }
  }
  if (Get-Process RTSS -ErrorAction SilentlyContinue) { $names += "RivaTuner" }
  @($names | Select-Object -Unique)
}

function New-Notice([int]$w, [int]$h, [string]$place) {
  $g = [Drawing.Graphics]::FromHwnd([IntPtr]::Zero); $k = $g.DpiX / 96; $g.Dispose()
  $f = New-Object SlotForm
  $f.FormBorderStyle = "None"; $f.StartPosition = "Manual"; $f.ShowInTaskbar = $false; $f.AutoScaleMode = "None"
  $f.BackColor = [Drawing.Color]::FromArgb(24, 25, 28); $f.ForeColor = [Drawing.Color]::FromArgb(236, 237, 240)
  $f.Size = New-Object Drawing.Size ([int]($w * $k)), ([int]($h * $k))
  $a = [Windows.Forms.Screen]::PrimaryScreen.WorkingArea; $m = [int](16 * $k)
  $x = if ($place -eq "left") { $a.Left + $m } else { $a.Right - $f.Width - $m }
  $f.Location = New-Object Drawing.Point $x, ($a.Bottom - $f.Height - $m)
  $f.Tag = $k
  $f
}
function Add-Text($f, [int]$x, [int]$y, [int]$w, [int]$h, [int]$px, [bool]$strong) {
  $k = $f.Tag; $l = New-Object Windows.Forms.Label
  $l.SetBounds([int]($x * $k), [int]($y * $k), [int]($w * $k), [int]($h * $k)); $l.AutoEllipsis = $true
  $face = if ($strong) { "Segoe UI Semibold" } else { "Segoe UI" }
  $l.Font = New-Object Drawing.Font $face, ($px * $k), ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)
  if (-not $strong) { $l.ForeColor = [Drawing.Color]::FromArgb(170, 173, 180) }
  $f.Controls.Add($l); $l
}
function Add-Button($f, [string]$text, [int]$x, [int]$y, [int]$w) {
  $k = $f.Tag; $b = New-Object Windows.Forms.Button
  $b.Text = $text; $b.SetBounds([int]($x * $k), [int]($y * $k), [int]($w * $k), [int](32 * $k))
  $b.FlatStyle = "Flat"; $b.FlatAppearance.BorderSize = 0; $b.BackColor = [Drawing.Color]::FromArgb(46, 48, 54)
  $b.Font = New-Object Drawing.Font "Segoe UI", (13 * $k), ([Drawing.FontStyle]::Regular), ([Drawing.GraphicsUnit]::Pixel)
  $f.Controls.Add($b); $b
}
function Save-Notice($f) {
  $f.Show(); [Windows.Forms.Application]::DoEvents()
  $b = New-Object Drawing.Bitmap $f.Width, $f.Height
  $f.DrawToBitmap($b, (New-Object Drawing.Rectangle 0, 0, $f.Width, $f.Height)); $b.Save($Preview); $b.Dispose(); $f.Close()
}

# The small window during the check, in a process of its own; it is not in pictures of the screen.
if ($Banner) {
  $f = New-Notice 300 84 "left"
  $head = Add-Text $f 16 14 180 20 13 $true
  $line = Add-Text $f 16 36 180 34 12 $false
  $button = Add-Button $f "Стоп" 204 26 80
  $head.Text = "$Who проверяет Aisana"; $line.Text = "Осталось $Minutes мин"
  if ($Preview) { Save-Notice $f; exit 0 }
  $script:freeAt = $null
  $button.Add_Click({ Set-Content $stop "stop"; $head.Text = "Останавливаю"; $button.Enabled = $false })
  $f.Add_Shown({ [void][SlotWin]::SetWindowDisplayAffinity($f.Handle, 0x11) })
  $t = New-Object Windows.Forms.Timer; $t.Interval = 500
  $t.Add_Tick({
    $end = Get-SlotEnd
    if ($end -and (Get-Date) -lt $end) {
      $line.Text = "Осталось {0} мин" -f [Math]::Ceiling(($end - (Get-Date)).TotalMinutes)
    } elseif (-not $script:freeAt) {
      $script:freeAt = Get-Date; $head.Text = "Экран свободен"; $line.Text = "Проверка закончена"; $button.Visible = $false
    } elseif (((Get-Date) - $script:freeAt).TotalSeconds -gt 15) { $f.Close() }
  })
  $t.Start(); [void]$f.ShowDialog(); exit 0
}

# Returns "go" or "later".
function Show-Warning {
  $f = New-Notice 380 148 "right"
  $head = Add-Text $f 20 16 340 22 15 $true
  $line = Add-Text $f 20 42 340 20 13 $false
  $when = Add-Text $f 20 62 340 20 13 $false
  $now = Add-Button $f "Начать сейчас" 20 100 130
  $later = Add-Button $f "Через полчаса" 160 100 130
  $head.Text = "$Who займёт экран на $Minutes мин"; $line.Text = $What
  $when.Text = "Начнёт через $Countdown с, если не трогать мышь"
  if ($Preview) { Save-Notice $f; return "later" }
  $script:answer = "later"; $shown = Get-Date
  $now.Add_Click({ if (-not @(Get-Blockers).Count) { $script:answer = "go"; $f.Close() } })
  $later.Add_Click({ $f.Close() })
  $t = New-Object Windows.Forms.Timer; $t.Interval = 500
  $t.Add_Tick({
    $blockers = @(Get-Blockers)
    $now.Enabled = -not $blockers.Count
    if ($blockers.Count) { $when.Text = "Сначала закрой: " + ($blockers -join ", "); $script:clear = Get-Date; return }
    # The countdown begins anew with every touch of the mouse or the keyboard.
    $quiet = [Math]::Min([SlotWin]::Idle(), ((Get-Date) - $script:clear).TotalSeconds)
    if ($quiet -ge $Countdown -and [SlotWin]::Desktop()) { $script:answer = "go"; $f.Close(); return }
    $when.Text = "Начнёт через {0} с, если не трогать мышь" -f [Math]::Max(0, [Math]::Ceiling($Countdown - $quiet))
  })
  $script:clear = $shown
  [Media.SystemSounds]::Asterisk.Play()
  $t.Start(); [void]$f.ShowDialog(); $t.Stop(); $f.Dispose()
  $script:answer
}

if ($Preview) { [void](Show-Warning); exit 0 }

$until = (Get-Date).AddMinutes($WaitMinutes)
$told = $false
while ((Get-Date) -lt $until) {
  $end = Get-SlotEnd
  $taken = $end -and (Get-Date) -lt $end
  # What stands in the way is said at once, while the owner is still here to close it.
  $early = -not $told -and @(Get-Blockers).Count
  if (-not $taken -and [SlotWin]::Desktop() -and ($early -or [SlotWin]::Idle() -ge $IdleMinutes * 60)) {
    $told = $true
    if ((Show-Warning) -eq "go") {
      if (Test-Path $stop) { Remove-Item $stop }
      Set-Content $slot (Get-Date).AddMinutes($Minutes).ToString("s", [cultureinfo]::InvariantCulture)
      Start-Process powershell -WindowStyle Hidden -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Banner -Minutes $Minutes -Who `"$Who`""
      "BEGIN: the screen is yours for $Minutes min; call -Status before every check and -Done at the end"
      exit 0
    }
    Start-Sleep -Seconds 1800
  }
  Start-Sleep -Seconds 5
}
"NO SLOT: the screen was not free for $WaitMinutes min"
exit 2
