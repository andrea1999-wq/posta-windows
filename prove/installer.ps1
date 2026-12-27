# Installs without questions, checks that Posta stays on, updates over a running copy, uninstalls; then photographs the setup's pages.
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
$File = (Get-Item uscita/PostaPC-*-installa.exe).FullName; $Versione = [regex]::Match($File, 'PostaPC-(.+)-installa').Groups[1].Value
$d = "$env:LOCALAPPDATA\Programs\PostaPC"; $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\PostaPC'; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$desktop = "$([Environment]::GetFolderPath('Desktop'))\Posta PC.lnk"
# Not -Wait: it would wait for Posta too, which the setup opens.
function Installa($cosa) { $p = Start-Process $File '/S' -PassThru; $null = $p.Handle; if (!$p.WaitForExit(180000)) { throw "${cosa}: non finisce" }; if ($p.ExitCode) { throw "${cosa}: codice $($p.ExitCode)" } }
Installa 'installazione'
if ((Get-ItemProperty $k).DisplayVersion -ne $Versione) { throw 'versione registrata sbagliata' }
Start-Sleep 12
$q = Get-Process PostaPC -ErrorAction SilentlyContinue; if (!$q) { throw 'Posta non è rimasta accesa' }
"accesa, $([int](($q | Measure-Object WorkingSet64 -Sum).Sum / 1MB)) MB"
if ((Test-Path $desktop) -or (Get-ItemProperty $run).PostaPC) { throw 'senza domande non deve scegliere da sé icona e avvio' }
Installa 'reinstallazione'
Start-Sleep 5; if (!(Get-Process PostaPC -ErrorAction SilentlyContinue)) { throw 'Posta non si è riaperta' }
function Via { Start-Process "$d\Disinstalla.exe" '/S' -Wait; for ($i = 0; $i -lt 30 -and (Test-Path "$d\PostaPC.exe"); $i++) { Start-Sleep 1 }; if ((Test-Path "$d\PostaPC.exe") -or (Test-Path $k) -or (Test-Path $desktop) -or (Get-ItemProperty $run).PostaPC) { throw 'disinstallazione incompleta' } }
Via
# As a person would: "Installa", "Fine".
New-Item -ItemType Directory -Force foto-installer | Out-Null
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
function Foto($n) { $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$pwd/foto-installer/$n.png") }
$p = Start-Process $File -PassThru; $w = New-Object -ComObject WScript.Shell
Start-Sleep 4; $null = $w.AppActivate($p.Id); Foto '1-benvenuto'
$w.SendKeys('{ENTER}'); Start-Sleep 1; Foto '2-installa'
for ($i = 0; $i -lt 60 -and !(Test-Path $k); $i++) { Start-Sleep 1 }; Start-Sleep 3; Foto '3-pronta'
if (!(Test-Path $desktop) -or (Get-ItemProperty $run).PostaPC -notmatch '--nascosta') { throw 'icona o avvio col PC mancanti' }
$null = $w.AppActivate($p.Id); $w.SendKeys('{ENTER}'); Start-Sleep 6; Foto '4-aperta'
Via
'installata, aggiornata e disinstallata'
