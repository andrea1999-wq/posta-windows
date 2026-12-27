# As foto.sh, on Windows.
Set-Location "$PSScriptRoot/.."
try { Set-DisplayResolution -Width 1600 -Height 1000 -Force } catch { "schermo com'è: $_" }
Remove-Item foto -Recurse -Force -ErrorAction SilentlyContinue; New-Item -ItemType Directory -Force foto/segni | Out-Null
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
$s = Start-Process python -ArgumentList 'tests/fake_server.py','8099' -PassThru -WindowStyle Hidden
Start-Sleep 2
$env:POSTA_PC_DATI = "$pwd/foto/dati"; $env:POSTA_PC_SEGNI = "$pwd/foto/segni"; $env:POSTA_PC_PASSI = (Get-Content tests/steps.txt -Raw).Trim()
$p = Start-Process target/debug/PostaPC.exe -PassThru -RedirectStandardOutput foto/detto.txt -RedirectStandardError foto/errori.txt
$fine = (Get-Date).AddSeconds(300)
while (-not $p.HasExited -and (Get-Date) -lt $fine) {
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
