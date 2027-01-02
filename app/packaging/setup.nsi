; The Windows setup: for this user only, without administrator rights. Built on Linux by scripts/windows.mjs.
Unicode true
!include MUI2.nsh
!include x64.nsh
!include WinVer.nsh
!include FileFunc.nsh
!include nsDialogs.nsh
!define KEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\Posta"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
; The addresses touched in other programs ("mailto:"): src/window/mail_links.rs looks for this same name.
!define LINKS "Software\Classes\Posta.mailto"
; The .ics files, in the same way.
!define FILES "Software\Classes\Posta.ics"
!define ICS "Software\Classes\.ics\OpenWithProgids"
!define ABILITIES "Software\Posta\Capabilities"
Name "Posta"
OutFile "${OUTPUT}"
InstallDir "$LOCALAPPDATA\Programs\Posta"
RequestExecutionLevel user
SetCompressor /SOLID lzma
!ifdef SIGN
  !uninstfinalize '${SIGN} "%1"' = 0
!endif
ManifestDPIAware true
BrandingText "Posta ${VERSION}"
VIProductVersion "${VERSION}.0"
Var WantIcon
Var WantStartup
Var StartupHow
Var DesktopBox
Var StartupBox

!define MUI_ICON "../icons/icon.ico"
!define MUI_UNICON "../icons/icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "artwork/side.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "artwork/side.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "artwork/header.bmp"
!define MUI_HEADERIMAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_HEADERIMAGE_UNBITMAP "artwork/header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP_STRETCH AspectFitHeight
!define MUI_INSTFILESPAGE_PROGRESSBAR smooth

; One page to choose, one that works, one to open Posta.
!define MUI_WELCOMEPAGE_TITLE "$(WELCOME)"
!define MUI_WELCOMEPAGE_TEXT "$(EXPLAIN)"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW ShowChoices
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE KeepChoices
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(DONE)"
!define MUI_FINISHPAGE_TEXT "$(DONE_EXPLAIN)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\Posta.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(OPEN)"
!define MUI_FINISHPAGE_NOREBOOTSUPPORT
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; Windows picks its own; for any other language the first one, English.
!macro Language NAME ID DESCRIPTION
  !insertmacro MUI_LANGUAGE "${NAME}"
  VIAddVersionKey /LANG=${ID} ProductName "Posta"
  VIAddVersionKey /LANG=${ID} FileDescription "${DESCRIPTION}"
  VIAddVersionKey /LANG=${ID} FileVersion "${VERSION}"
  VIAddVersionKey /LANG=${ID} ProductVersion "${VERSION}"
  VIAddVersionKey /LANG=${ID} LegalCopyright "AGPL-3.0"
!macroend
!insertmacro Language English 1033 "Posta setup"
!insertmacro Language Italian 1040 "Setup di Posta"
!insertmacro Language German 1031 "Setup von Posta"
!macro Words NAME EN IT DE
  LangString ${NAME} 1033 "${EN}"
  LangString ${NAME} 1040 "${IT}"
  LangString ${NAME} 1031 "${DE}"
!macroend
!insertmacro Words WELCOME "Your mail, on your computer" "La tua posta, sul computer" "Deine E-Mails, auf deinem Computer"
!insertmacro Words EXPLAIN "Posta ${VERSION} is installed for you only, without administrator rights. It takes a few seconds.$\r$\n$\r$\nAt the first start it asks for the address of your Posta server." "Posta ${VERSION} si installa solo per te, senza permessi da amministratore. Bastano pochi secondi.$\r$\n$\r$\nAl primo avvio ti chiede l'indirizzo del tuo server di Posta." "Posta ${VERSION} wird nur für dich installiert, ohne Administratorrechte. Das dauert ein paar Sekunden.$\r$\n$\r$\nBeim ersten Start fragt es nach der Adresse deines Posta-Servers."
!insertmacro Words ICON "Icon on the desktop" "Icona sul desktop" "Symbol auf dem Desktop"
!insertmacro Words WITHPC "Start with the computer, to be told about new mail" "Avvia insieme al PC, per gli avvisi di posta nuova" "Mit dem Computer starten, um neue E-Mails zu melden"
!insertmacro Words DONE "Posta is ready" "Posta è pronta" "Posta ist bereit"
!insertmacro Words DONE_EXPLAIN "When you close the window, Posta stays next to the clock and tells you about new mail. To quit, use the menu of that icon." "Quando chiudi la finestra, Posta resta accanto all'orologio e ti avvisa della posta nuova. Per chiuderla del tutto usa il menu di quell'icona." "Wenn du das Fenster schließt, bleibt Posta neben der Uhr und meldet neue E-Mails. Zum Beenden nutze das Menü dieses Symbols."
!insertmacro Words WHATITIS "The mail of your Posta server" "La posta del tuo server Posta" "Die E-Mails deines Posta-Servers"
!insertmacro Words EVENTFILE "Calendar event" "Evento di calendario" "Kalendertermin"
!insertmacro Words OPEN "Open Posta" "Apri Posta" "Posta öffnen"
!insertmacro Words SYSTEM "Posta needs 64-bit Windows 10 or 11." "Posta richiede Windows 10 o 11 a 64 bit." "Posta benötigt Windows 10 oder 11 mit 64 Bit."
!insertmacro Words PAGES "Adding WebView2, the Microsoft component that displays pages…" "Aggiungo WebView2, il componente di Microsoft che mostra le pagine…" "WebView2 wird hinzugefügt, die Microsoft-Komponente zum Anzeigen von Seiten…"
!insertmacro Words MISSING "WebView2 could not be installed: check the Internet connection and run this setup again. Without it Posta does not show the text of messages." "Non sono riuscito a installare WebView2: controlla il collegamento a Internet e riapri questa installazione. Senza, Posta non mostra il testo delle mail." "WebView2 konnte nicht installiert werden: Prüfe die Internetverbindung und starte diese Installation erneut. Ohne sie zeigt Posta den Text der E-Mails nicht an."
!insertmacro Words STILLOPEN "Posta is still open: close it and try again." "Posta è ancora aperta: chiudila e riprova." "Posta ist noch geöffnet: Schließ es und versuch es noch einmal."
!insertmacro Words SIGNIN "Also delete the sign-in and the copies saved on this computer? Your mail stays on your server." "Cancello anche l'accesso e le copie salvate su questo computer? La posta resta sul tuo server." "Auch die Anmeldung und die Kopien auf diesem Computer löschen? Deine E-Mails bleiben auf deinem Server."

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(SYSTEM)" /SD IDOK
    Abort
  ${EndIf}
  ; The first time both are proposed; afterwards things stay as they are.
  StrCpy $WantIcon 1
  StrCpy $WantStartup 1
  StrCpy $StartupHow "--hidden"
  ${If} ${FileExists} "$INSTDIR\Posta.exe"
    ${IfNot} ${FileExists} "$DESKTOP\Posta.lnk"
      StrCpy $WantIcon 0
    ${EndIf}
    ReadRegStr $0 HKCU "${RUN}" "Posta"
    ${If} $0 == ""
      StrCpy $WantStartup 0
    ${ElseIf} $0 == '"$INSTDIR\Posta.exe" --maximized'
      ; Chosen in the settings: an update must not undo it.
      StrCpy $StartupHow "--maximized"
    ${EndIf}
  ${ElseIf} ${Silent}
    StrCpy $WantIcon 0
    StrCpy $WantStartup 0
  ${EndIf}
FunctionEnd

Function ShowChoices
  ${NSD_CreateCheckbox} 120u 128u 195u 12u "$(ICON)"
  Pop $DesktopBox
  SetCtlColors $DesktopBox "" "${MUI_BGCOLOR}"
  ${NSD_SetState} $DesktopBox $WantIcon
  ${NSD_CreateCheckbox} 120u 145u 195u 20u "$(WITHPC)"
  Pop $StartupBox
  ${NSD_AddStyle} $StartupBox ${BS_MULTILINE}|${BS_TOP}
  SetCtlColors $StartupBox "" "${MUI_BGCOLOR}"
  ${NSD_SetState} $StartupBox $WantStartup
  ; The page's own text goes down to the bottom and would hide them: they go in front (no move, no resize).
  System::Call 'user32::SetWindowPos(p $DesktopBox, p 0, i 0, i 0, i 0, i 0, i 0x13)'
  System::Call 'user32::SetWindowPos(p $StartupBox, p 0, i 0, i 0, i 0, i 0, i 0x13)'
FunctionEnd
Function KeepChoices
  ${NSD_GetState} $DesktopBox $WantIcon
  ${NSD_GetState} $StartupBox $WantStartup
FunctionEnd

; Posta stays on next to the clock: to replace it, it has to be closed.
!macro CloseRunning
  ReadEnvStr $1 USERNAME
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM Posta.exe /FI "USERNAME eq $1"'
  Pop $0
  Sleep 800
!macroend
; Windows reads again which programs open what (SHCNE_ASSOCCHANGED).
!macro LinksChanged
  System::Call 'shell32::SHChangeNotify(i 0x08000000, i 0, p 0, p 0)'
!macroend
!macro FindWebView
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ReadRegStr $1 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
!macroend

Section
  ; Windows 11 and almost every Windows 10 already have it.
  !insertmacro FindWebView
  ${If} "$0$1" == ""
  ${OrIf} "$0$1" == "0.0.0.0"
    DetailPrint "$(PAGES)"
    InitPluginsDir
    ; Taken from Microsoft only when it is missing, and run only if Microsoft signed it.
    nsExec::Exec `"$SYSDIR\WindowsPowerShell\v1.0\powershell.exe" -NoProfile -NonInteractive -ExecutionPolicy Bypass -Command "$$ErrorActionPreference='Stop'; $$ProgressPreference='SilentlyContinue'; [Net.ServicePointManager]::SecurityProtocol='Tls12'; $$f='$PLUGINSDIR\webview2.exe'; Invoke-WebRequest -UseBasicParsing 'https://go.microsoft.com/fwlink/p/?LinkId=2124703' -OutFile $$f; $$s=Get-AuthenticodeSignature $$f; if ($$s.Status -ne 'Valid' -or $$s.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { exit 1 }"`
    Pop $2
    ${If} $2 == 0
      ExecWait '"$PLUGINSDIR\webview2.exe" /silent /install'
    ${EndIf}
    !insertmacro FindWebView
    ${If} "$0$1" == ""
      MessageBox MB_ICONEXCLAMATION "$(MISSING)" /SD IDOK
    ${EndIf}
  ${EndIf}
  !insertmacro CloseRunning
  ; Windows can keep the program busy a moment longer: it waits until it can be removed.
  StrCpy $2 0
  ${While} ${FileExists} "$INSTDIR\Posta.exe"
    Delete "$INSTDIR\Posta.exe"
    ${IfNot} ${FileExists} "$INSTDIR\Posta.exe"
      ${ExitWhile}
    ${EndIf}
    IntOp $2 $2 + 1
    ${If} $2 > 40
      SetErrorLevel 3
      ${If} ${Silent}
        Exec '"$INSTDIR\Posta.exe" --hidden'
      ${EndIf}
      Abort "$(STILLOPEN)"
    ${EndIf}
    Sleep 500
  ${EndWhile}
  SetOutPath "$INSTDIR"
  File "/oname=Posta.exe" "${PROGRAM}"
  File "/oname=WebView2Loader.dll" "${LOADER}"
  File "/oname=posta-tunnel.exe" "${TUNNEL}"
  File "/oname=LICENSE.txt" "../../LICENSE"
  ; The names of versions up to 0.37.
  Delete "$INSTDIR\Disinstalla.exe"
  Delete "$INSTDIR\LICENZA.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Posta.lnk" "$INSTDIR\Posta.exe"
  ${If} $WantIcon == 1
    CreateShortcut "$DESKTOP\Posta.lnk" "$INSTDIR\Posta.exe"
  ${Else}
    Delete "$DESKTOP\Posta.lnk"
  ${EndIf}
  ${If} $WantStartup == 1
    WriteRegStr HKCU "${RUN}" "Posta" '"$INSTDIR\Posta.exe" $StartupHow'
  ${Else}
    DeleteRegValue HKCU "${RUN}" "Posta"
  ${EndIf}
  ; Only a proposal: which program opens the addresses is chosen by the person, in the settings of Windows.
  WriteRegStr HKCU "${LINKS}" "" "URL:Posta"
  WriteRegStr HKCU "${LINKS}" "URL Protocol" ""
  WriteRegStr HKCU "${LINKS}\DefaultIcon" "" '"$INSTDIR\Posta.exe",0'
  WriteRegStr HKCU "${LINKS}\shell\open\command" "" '"$INSTDIR\Posta.exe" "%1"'
  WriteRegStr HKCU "${FILES}" "" "$(EVENTFILE)"
  WriteRegStr HKCU "${FILES}\DefaultIcon" "" '"$INSTDIR\Posta.exe",0'
  WriteRegStr HKCU "${FILES}\shell\open\command" "" '"$INSTDIR\Posta.exe" "%1"'
  WriteRegStr HKCU "${ICS}" "Posta.ics" ""
  WriteRegStr HKCU "${ABILITIES}" "ApplicationName" "Posta"
  WriteRegStr HKCU "${ABILITIES}" "ApplicationDescription" "$(WHATITIS)"
  WriteRegStr HKCU "${ABILITIES}" "ApplicationIcon" '"$INSTDIR\Posta.exe",0'
  WriteRegStr HKCU "${ABILITIES}\UrlAssociations" "mailto" "Posta.mailto"
  WriteRegStr HKCU "${ABILITIES}\FileAssociations" ".ics" "Posta.ics"
  WriteRegStr HKCU "Software\RegisteredApplications" "Posta" "${ABILITIES}"
  !insertmacro LinksChanged
  WriteRegStr HKCU "${KEY}" "DisplayName" "Posta"
  WriteRegStr HKCU "${KEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${KEY}" "Publisher" "Posta"
  WriteRegStr HKCU "${KEY}" "DisplayIcon" "$INSTDIR\Posta.exe"
  WriteRegStr HKCU "${KEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${KEY}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${KEY}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${KEY}" "EstimatedSize" "$0"
  WriteRegDWORD HKCU "${KEY}" "NoModify" 1
  WriteRegDWORD HKCU "${KEY}" "NoRepair" 1
  ; An update started by Posta: it opens again as it was.
  ${If} ${Silent}
    ${GetParameters} $3
    ClearErrors
    ${GetOptions} $3 "/SHOW" $4
    ; What versions up to 0.37 say.
    ${If} ${Errors}
      ClearErrors
      ${GetOptions} $3 "/MOSTRA" $4
    ${EndIf}
    ${If} ${Errors}
      Exec '"$INSTDIR\Posta.exe" --hidden'
    ${Else}
      Exec '"$INSTDIR\Posta.exe"'
    ${EndIf}
  ${EndIf}
SectionEnd

Section Uninstall
  !insertmacro CloseRunning
  Delete "$INSTDIR\Posta.exe"
  Delete "$INSTDIR\WebView2Loader.dll"
  Delete "$INSTDIR\posta-tunnel.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Posta.lnk"
  Delete "$DESKTOP\Posta.lnk"
  DeleteRegValue HKCU "${RUN}" "Posta"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\it.posta.app"
  DeleteRegValue HKCU "Software\RegisteredApplications" "Posta"
  DeleteRegKey HKCU "${ABILITIES}"
  DeleteRegKey /ifempty HKCU "Software\Posta"
  DeleteRegKey HKCU "${FILES}"
  ; Of the extension only our name: the others belong to other programs.
  DeleteRegValue HKCU "${ICS}" "Posta.ics"
  DeleteRegKey HKCU "${LINKS}"
  !insertmacro LinksChanged
  DeleteRegKey HKCU "${KEY}"
  ; The sign-in stays on the computer only if one wants it to; the mail is on the server anyway.
  MessageBox MB_ICONQUESTION|MB_YESNO "$(SIGNIN)" /SD IDNO IDNO finished
    RMDir /r "$LOCALAPPDATA\it.posta.app"
    ; Where versions up to 0.37 kept the settings.
    RMDir /r "$APPDATA\it.posta.app"
  finished:
SectionEnd
