# As foto.sh, on Windows.
Set-Location "$PSScriptRoot/.."
try { Set-DisplayResolution -Width 1600 -Height 1000 -Force } catch { "schermo com'è: $_" }
Remove-Item foto -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force foto/segni | Out-Null
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
Add-Type 'using System.Runtime.InteropServices; public class Mouse { [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y); [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint x, uint y, int d, System.IntPtr e); [DllImport("user32.dll")] public static extern void keybd_event(byte k, byte s, uint f, System.IntPtr e); }'
$s = Start-Process python -ArgumentList 'tests/fake_server.py','8099' -PassThru -WindowStyle Hidden
Start-Sleep 2
$env:POSTA_APP_DATI = "$pwd/foto/dati"; $env:POSTA_APP_SEGNI = "$pwd/foto/segni"; $env:POSTA_APP_PASSI = (Get-Content tests/steps.txt -Raw).Trim()
$p = Start-Process target/debug/Posta.exe -PassThru -RedirectStandardOutput foto/detto.txt -RedirectStandardError foto/errori.txt
$fine = (Get-Date).AddSeconds(900)
while (-not $p.HasExited -and (Get-Date) -lt $fine) {
  if (Test-Path foto/segni/mouse) {
    # Still being written: at the next turn.
    $m = "$(Get-Content foto/segni/mouse -Raw -ErrorAction SilentlyContinue)".Trim() -split ' '
    if ($m.Count -ge 2) { [void][Mouse]::SetCursorPos($m[0], $m[1]); Start-Sleep -Milliseconds 50; if ($m[2] -eq 'rotella') { [Mouse]::keybd_event(17, 0, 0, 0); 1..2 | ForEach-Object { [Mouse]::mouse_event(2048, 0, 0, 120, 0); Start-Sleep -Milliseconds 60 }; [Mouse]::keybd_event(17, 0, 2, 0) } elseif ($m.Count -eq 3) { [Mouse]::mouse_event(8, 0, 0, 0, 0); [Mouse]::mouse_event(16, 0, 0, 0, 0) } else { [Mouse]::mouse_event(2, 0, 0, 0, 0); [Mouse]::mouse_event(4, 0, 0, 0, 0) }; Remove-Item foto/segni/mouse }
  }
  foreach ($f in Get-ChildItem foto/segni/*.vai) {
    $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height
    [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$pwd/foto/$($f.BaseName).png")
    $p.Refresh(); "$($f.BaseName) $([int]($p.WorkingSet64/1MB)) MB" | Add-Content foto/memoria.txt
    Remove-Item $f
  }
  Start-Sleep -Milliseconds 200
}
if (-not $p.HasExited) { Stop-Process $p }
try { Invoke-WebRequest http://localhost:8099/chieste -OutFile foto/chieste.json } catch { "$_" }
Stop-Process $s
Get-Content foto/detto.txt, foto/errori.txt, foto/memoria.txt -ErrorAction SilentlyContinue
$ok = Test-Path foto/segni/finito
Remove-Item foto/dati, foto/segni -Recurse -Force -ErrorAction SilentlyContinue
if (-not $ok) { throw 'finita prima del tempo' }
