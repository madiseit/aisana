# T45.2: the owner's own voice. Shows a phrase, records 3 s from the default microphone of this PC into
# .tmp\t45\live (16 kHz mono WAV, not in git). One part is 12 phrases, under a minute; there are 3 parts.
#   powershell -ExecutionPolicy Bypass -File tools\wake-words\record.ps1 -Part 1
# Nothing leaves the PC; `measure.py live` reads the files, and they are deleted after the measurement.
param(
  [Parameter(Mandatory = $true)][ValidateRange(1, 3)][int]$Part
)
$ErrorActionPreference = 'Stop'
$out = Join-Path (Split-Path (Split-Path $PSScriptRoot -Parent) -Parent) '.tmp\t45\live'
New-Item -ItemType Directory -Force $out | Out-Null

Add-Type -Namespace Aisana -Name Mci -MemberDefinition @'
[DllImport("winmm.dll", CharSet = CharSet.Unicode)]
public static extern int mciSendString(string command, System.Text.StringBuilder answer, int length, System.IntPtr window);
'@
function Send-Mci([string]$Command) {
  $code = [Aisana.Mci]::mciSendString($Command, $null, 0, [IntPtr]::Zero)
  if ($code -ne 0) { throw "microphone: MCI error $code ($Command)" }
}

# id, as it is said in the phrase
$words = @(
  @('aisana', 'Айсана'), @('karixa', 'Карикса'), @('nixi', 'Никси'), @('heynixi', 'Хей Никси'),
  @('palira', 'Палира'), @('salira', 'Салира'), @('zelira', 'Зелира'), @('kelira', 'Келира'),
  @('tidoka', 'Тидока'), @('zarteka', 'Зартека'), @('kesdora', 'Кесдора'), @('resvika', 'Ресвика')
)
$ways = @('обычно', 'тихо', 'быстро и небрежно')
$mine = $words[(($Part - 1) * 4)..(($Part - 1) * 4 + 3)]

Write-Host "Часть $Part из 3: 12 фраз по 3 секунды. Говорите, когда появится «ГОВОРИТЕ»."
Start-Sleep -Seconds 2
foreach ($word in $mine) {
  for ($n = 0; $n -lt 3; $n++) {
    $file = Join-Path $out ('{0}-{1}.wav' -f $word[0], $n)
    Write-Host ''
    Write-Host ("«{0}, включи музыку» — {1}" -f $word[1], $ways[$n]) -ForegroundColor Cyan
    Start-Sleep -Milliseconds 900
    Send-Mci 'open new type waveaudio alias aisanarec'
    try {
      Send-Mci 'set aisanarec bitspersample 16 samplespersec 16000 channels 1 bytespersec 32000 alignment 2'
      Write-Host 'ГОВОРИТЕ' -ForegroundColor Green
      Send-Mci 'record aisanarec'
      Start-Sleep -Seconds 3
      Send-Mci 'stop aisanarec'
      Send-Mci ('save aisanarec "{0}"' -f $file)
    } finally {
      [void][Aisana.Mci]::mciSendString('close aisanarec', $null, 0, [IntPtr]::Zero)
    }
  }
}
Write-Host ''
Write-Host "Готово: часть $Part записана в $out"
