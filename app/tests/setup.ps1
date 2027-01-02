# Installs without questions, checks that Posta stays on, updates over a running copy, uninstalls; then photographs the setup's pages.
$ErrorActionPreference = 'Stop'
Set-Location "$PSScriptRoot/.."
$File = (Get-Item ../uscita/Posta-*-setup.exe).FullName; $Version = [regex]::Match($File, 'Posta-(.+)-setup').Groups[1].Value
function Assert-Signed($f) { $s = Get-AuthenticodeSignature $f; if ($s.SignerCertificate.Subject -ne 'CN=Posta') { throw "firma di ${f}: $($s.Status) $($s.SignerCertificate.Subject)" } }
Assert-Signed $File
$d = "$env:LOCALAPPDATA\Programs\Posta"; $k = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\Posta'; $run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$desktop = "$([Environment]::GetFolderPath('Desktop'))\Posta.lnk"
# A new Windows doesn't have the key yet.
function Startup { if (Test-Path $run) { (Get-ItemProperty $run).Posta } }
# Not -Wait: it would wait for Posta too, which the setup opens.
function Install($step) { $p = Start-Process $File '/S' -PassThru; $null = $p.Handle; if (!$p.WaitForExit(180000)) { throw "${step}: non finisce" }; if ($p.ExitCode) { throw "${step}: codice $($p.ExitCode)" } }
Install 'installazione'
if ((Get-ItemProperty $k).DisplayVersion -ne $Version) { throw 'versione registrata sbagliata' }
Assert-Signed "$d\Posta.exe"; Assert-Signed "$d\Uninstall.exe"; Assert-Signed "$d\posta-tunnel.exe"
# The private networks start here too: with a wrong file the engine says so, and ends with 1, which isn't this script's.
$said = '{"kind":"openvpn","config":"no"}' | & "$d\posta-tunnel.exe" | Out-String
if ($said -notmatch '"why":"config"') { throw "posta-tunnel non parla: $said" }
$global:LASTEXITCODE = 0
# Among the programs Windows proposes for the addresses touched elsewhere ("mailto:").
$links = 'HKCU:\Software\Classes\Posta.mailto'; $apps = 'HKCU:\Software\RegisteredApplications'
function Proposal { if (Test-Path $apps) { (Get-ItemProperty $apps).Posta } }
if ((Get-ItemProperty "$links\shell\open\command").'(default)' -ne "`"$d\Posta.exe`" `"%1`"") { throw 'comando dei collegamenti sbagliato' }
$files = 'HKCU:\Software\Classes\Posta.ics'; $ics = 'HKCU:\Software\Classes\.ics\OpenWithProgids'
function Offered { (Test-Path $ics) -and ((Get-Item $ics).Property -contains 'Posta.ics') }
if ((Get-ItemProperty "$files\shell\open\command").'(default)' -ne "`"$d\Posta.exe`" `"%1`"") { throw 'comando dei file .ics sbagliato' }
if (!(Offered) -or (Get-ItemProperty "HKCU:\$(Proposal)\FileAssociations").'.ics' -ne 'Posta.ics') { throw 'Posta non è fra i programmi per i file .ics' }
if (!(Proposal) -or (Get-ItemProperty "HKCU:\$(Proposal)\UrlAssociations").mailto -ne 'Posta.mailto') { throw 'Posta non è fra i programmi per i collegamenti' }
Start-Sleep 12
$q = Get-Process Posta -ErrorAction SilentlyContinue; if (!$q) { throw 'Posta non è rimasta accesa' }
"accesa, $([int](($q | Measure-Object WorkingSet64 -Sum).Sum / 1MB)) MB"
if ((Test-Path $desktop) -or (Startup)) { throw 'senza domande non deve scegliere da sé icona e avvio' }
# The choice made in the settings has to survive an update.
if (!(Test-Path $run)) { $null = New-Item $run }
Set-ItemProperty $run Posta "`"$d\Posta.exe`" --maximized"
Install 'reinstallazione'
if ((Startup) -notmatch '--maximized$') { throw "avvio col PC cambiato dall'aggiornamento: $((Startup))" }
Start-Sleep 5; if (!(Get-Process Posta -ErrorAction SilentlyContinue)) { throw 'Posta non si è riaperta' }
function Remove-Posta { Start-Process "$d\Uninstall.exe" '/S' -Wait; for ($i = 0; $i -lt 30 -and (Test-Path "$d\Posta.exe"); $i++) { Start-Sleep 1 }; if ((Test-Path "$d\Posta.exe") -or (Test-Path "$d\posta-tunnel.exe") -or (Test-Path $k) -or (Test-Path $desktop) -or (Startup) -or (Proposal) -or (Test-Path $links) -or (Test-Path $files) -or (Offered) -or (Test-Path 'HKCU:\Software\Posta')) { throw 'disinstallazione incompleta' } }
Remove-Posta
# As a person would: "Install", "Fine".
New-Item -ItemType Directory -Force ../uscita/foto | Out-Null
Add-Type -AssemblyName System.Windows.Forms,System.Drawing
function Photo($n) { $b = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds; $i = New-Object System.Drawing.Bitmap $b.Width, $b.Height; [System.Drawing.Graphics]::FromImage($i).CopyFromScreen(0, 0, 0, 0, $i.Size); $i.Save("$pwd/../uscita/foto/$n.png") }
$p = Start-Process $File -PassThru; $w = New-Object -ComObject WScript.Shell
Start-Sleep 4; $null = $w.AppActivate($p.Id); Start-Sleep 1; Photo '1-benvenuto'
# Really visible: the point in the middle of each box belongs to the box, not to the text of the page.
Add-Type @'
using System; using System.Text; using System.Runtime.InteropServices; using System.Collections.Generic;
public static class Boxes {
  [StructLayout(LayoutKind.Sequential)] public struct R { public int l, t, r, b; } [StructLayout(LayoutKind.Sequential)] public struct P { public int x, y; }
  delegate bool F(IntPtr h, IntPtr x);
  [DllImport("user32.dll")] static extern bool EnumChildWindows(IntPtr h, F f, IntPtr x); [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int GetClassName(IntPtr h, StringBuilder b, int n);
  [DllImport("user32.dll")] static extern int GetWindowLong(IntPtr h, int n); [DllImport("user32.dll")] static extern bool IsWindowVisible(IntPtr h); [DllImport("user32.dll")] static extern bool GetWindowRect(IntPtr h, out R r); [DllImport("user32.dll")] static extern IntPtr WindowFromPoint(P p);
  public static int Visible(IntPtr w) { int n = 0; EnumChildWindows(w, (h, x) => { var b = new StringBuilder(64); GetClassName(h, b, 64); int s = GetWindowLong(h, -16) & 15; if (b.ToString() == "Button" && (s == 2 || s == 3) && IsWindowVisible(h)) { R r; GetWindowRect(h, out r); P p; p.x = r.l + 8; p.y = r.t + 8; if (WindowFromPoint(p) == h) n++; } return true; }, IntPtr.Zero); return n; }
}
'@
$p.Refresh(); $n = [Boxes]::Visible($p.MainWindowHandle); if ($n -ne 2) { throw "caselle visibili: $n invece di 2" }
$w.SendKeys('{ENTER}'); Start-Sleep 1; Photo '2-install'
for ($i = 0; $i -lt 60 -and !(Test-Path $k); $i++) { Start-Sleep 1 }; Start-Sleep 3; Photo '3-pronta'
if (!(Test-Path $desktop) -or (Startup) -notmatch '--hidden') { throw 'icona o avvio col PC mancanti' }
$null = $w.AppActivate($p.Id); $w.SendKeys('{ENTER}'); Start-Sleep 6; Photo '4-aperta'
Remove-Posta
'installata, aggiornata e disinstallata'
