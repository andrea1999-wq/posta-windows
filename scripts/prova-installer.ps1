# Installa in silenzio, controlla che Posta sia firmata e resti accesa, poi disinstalla. Uso: prova-installer.ps1 FILE.exe VERSIONE
param([string]$File, [string]$Versione)
$ErrorActionPreference = 'Stop'
$d = "$env:LOCALAPPDATA\Programs\Posta"; $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Posta'
foreach ($f in @($File)) { $s = Get-AuthenticodeSignature $f; if ($s.SignerCertificate.Subject -ne 'CN=Posta') { throw "firma: $($s.Status) $($s.SignerCertificate.Subject)" } }
$p = Start-Process $File '/S' -PassThru -Wait; if ($p.ExitCode) { throw "installazione: codice $($p.ExitCode)" }
if ((Get-ItemProperty $k).DisplayVersion -ne $Versione) { throw 'versione registrata sbagliata' }
if ((Get-AuthenticodeSignature "$d\Posta.exe").SignerCertificate.Subject -ne 'CN=Posta') { throw 'Posta.exe non è firmata' }
Start-Sleep 15
$q = Get-Process Posta -ErrorAction SilentlyContinue; if (!$q) { throw 'Posta non è rimasta accesa' }
"accesa, $([int](($q | Measure-Object WorkingSet64 -Sum).Sum / 1MB)) MB"
# Sopra una copia accesa, come fa l'aggiornamento.
$p = Start-Process $File '/S' -PassThru -Wait; if ($p.ExitCode) { throw "reinstallazione: codice $($p.ExitCode)" }
Start-Sleep 5; if (!(Get-Process Posta -ErrorAction SilentlyContinue)) { throw 'Posta non si è riaperta' }
Start-Process "$d\Disinstalla.exe" '/S' -Wait; for ($i = 0; $i -lt 30 -and (Test-Path "$d\Posta.exe"); $i++) { Start-Sleep 1 }
if ((Test-Path "$d\Posta.exe") -or (Test-Path $k)) { throw 'disinstallazione incompleta' }
'installata, aggiornata e disinstallata'
