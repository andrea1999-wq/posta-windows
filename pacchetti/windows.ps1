# From the program already built to the setup: uscita/PostaPC-…-installa.exe. Needs NSIS.
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$v = (Select-String -Path ../Cargo.toml -Pattern '^version = "(.+)"').Matches[0].Groups[1].Value
New-Item -ItemType Directory -Force ../uscita | Out-Null
$u = (Resolve-Path ../uscita).Path
$wv = "$u\webview2.exe"
# Microsoft's small installer: it downloads WebView2 only where it is missing.
Invoke-WebRequest 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $wv
$s = Get-AuthenticodeSignature $wv
if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw "WebView2: firma $($s.Status)" }
$n = 'C:\Program Files (x86)\NSIS\makensis.exe'
if (!(Test-Path $n)) { choco install nsis -y --no-progress | Out-Null }
& $n /V2 /WX "/DVERSIONE=$v" "/DUSCITA=$u\PostaPC-$v-installa.exe" "/DPROGRAMMA=$((Resolve-Path ../target/release/PostaPC.exe).Path)" "/DWEBVIEW=$wv" installer.nsi
if ($LASTEXITCODE) { throw 'makensis' }
Remove-Item $wv
Get-Item "$u\PostaPC-$v-installa.exe" | Select-Object Name, Length
