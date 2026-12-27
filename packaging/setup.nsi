; The Windows setup: for this user only, without administrator rights. Built by packaging/windows.ps1.
Unicode true
!include MUI2.nsh
!include x64.nsh
!include WinVer.nsh
!include FileFunc.nsh
!include nsDialogs.nsh
!define CHIAVE "Software\Microsoft\Windows\CurrentVersion\Uninstall\PostaPC"
!define RUN "Software\Microsoft\Windows\CurrentVersion\Run"
Name "Posta PC"
OutFile "${USCITA}"
InstallDir "$LOCALAPPDATA\Programs\PostaPC"
RequestExecutionLevel user
SetCompressor /SOLID lzma
ManifestDPIAware true
BrandingText "Posta PC ${VERSIONE}"
VIProductVersion "${VERSIONE}.0"
Var VuoiIcona
Var VuoiAvvio
Var CasellaDesktop
Var CasellaAvvio

!define MUI_ICON "..\icons\icon.ico"
!define MUI_UNICON "..\icons\icon.ico"
!define MUI_WELCOMEFINISHPAGE_BITMAP "artwork\side.bmp"
!define MUI_WELCOMEFINISHPAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_UNWELCOMEFINISHPAGE_BITMAP "artwork\side.bmp"
!define MUI_HEADERIMAGE
!define MUI_HEADERIMAGE_RIGHT
!define MUI_HEADERIMAGE_BITMAP "artwork\header.bmp"
!define MUI_HEADERIMAGE_BITMAP_STRETCH AspectFitHeight
!define MUI_HEADERIMAGE_UNBITMAP "artwork\header.bmp"
!define MUI_HEADERIMAGE_UNBITMAP_STRETCH AspectFitHeight
!define MUI_INSTFILESPAGE_PROGRESSBAR smooth

; One page to choose, one that works, one to open Posta.
!define MUI_WELCOMEPAGE_TITLE "$(BENVENUTO)"
!define MUI_WELCOMEPAGE_TEXT "$(SPIEGA)"
!define MUI_PAGE_CUSTOMFUNCTION_SHOW Scelte
!define MUI_PAGE_CUSTOMFUNCTION_LEAVE Scelto
!insertmacro MUI_PAGE_WELCOME
!insertmacro MUI_PAGE_INSTFILES
!define MUI_FINISHPAGE_TITLE "$(FATTO)"
!define MUI_FINISHPAGE_TEXT "$(FATTO_SPIEGA)"
!define MUI_FINISHPAGE_RUN "$INSTDIR\PostaPC.exe"
!define MUI_FINISHPAGE_RUN_TEXT "$(APRI)"
!define MUI_FINISHPAGE_NOREBOOTSUPPORT
!insertmacro MUI_PAGE_FINISH
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

; Windows picks its own; for any other language the first one, English.
!macro Lingua NOME ID DESCRIZIONE
  !insertmacro MUI_LANGUAGE "${NOME}"
  VIAddVersionKey /LANG=${ID} ProductName "Posta PC"
  VIAddVersionKey /LANG=${ID} FileDescription "${DESCRIZIONE}"
  VIAddVersionKey /LANG=${ID} FileVersion "${VERSIONE}"
  VIAddVersionKey /LANG=${ID} ProductVersion "${VERSIONE}"
  VIAddVersionKey /LANG=${ID} LegalCopyright "AGPL-3.0"
!macroend
!insertmacro Lingua English 1033 "Posta setup"
!insertmacro Lingua Italian 1040 "Installazione di Posta"
!insertmacro Lingua German 1031 "Installation von Posta"
!macro Testo NOME EN IT DE
  LangString ${NOME} 1033 "${EN}"
  LangString ${NOME} 1040 "${IT}"
  LangString ${NOME} 1031 "${DE}"
!macroend
!insertmacro Testo BENVENUTO "Your mail, on your computer" "La tua posta, sul computer" "Deine E-Mails, auf deinem Computer"
!insertmacro Testo SPIEGA "Posta ${VERSIONE} is installed for you only, without administrator rights. It takes a few seconds.$\r$\n$\r$\nAt the first start it asks for the address of your Posta server." "Posta ${VERSIONE} si installa solo per te, senza permessi da amministratore. Bastano pochi secondi.$\r$\n$\r$\nAl primo avvio ti chiede l'indirizzo del tuo server di Posta." "Posta ${VERSIONE} wird nur für dich installiert, ohne Administratorrechte. Das dauert ein paar Sekunden.$\r$\n$\r$\nBeim ersten Start fragt es nach der Adresse deines Posta-Servers."
!insertmacro Testo ICONA "Icon on the desktop" "Icona sul desktop" "Symbol auf dem Desktop"
!insertmacro Testo COLPC "Start with the computer, to be told about new mail" "Avvia insieme al PC, per gli avvisi di posta nuova" "Mit dem Computer starten, um neue E-Mails zu melden"
!insertmacro Testo FATTO "Posta is ready" "Posta è pronta" "Posta ist bereit"
!insertmacro Testo FATTO_SPIEGA "When you close the window, Posta stays next to the clock and tells you about new mail. To quit, use the menu of that icon." "Quando chiudi la finestra, Posta resta accanto all'orologio e ti avvisa della posta nuova. Per chiuderla del tutto usa il menu di quell'icona." "Wenn du das Fenster schließt, bleibt Posta neben der Uhr und meldet neue E-Mails. Zum Beenden nutze das Menü dieses Symbols."
!insertmacro Testo APRI "Open Posta" "Apri Posta" "Posta öffnen"
!insertmacro Testo SISTEMA "Posta needs 64-bit Windows 10 or 11." "Posta richiede Windows 10 o 11 a 64 bit." "Posta benötigt Windows 10 oder 11 mit 64 Bit."
!insertmacro Testo PAGINE "Adding WebView2, the Microsoft component that displays pages…" "Aggiungo WebView2, il componente di Microsoft che mostra le pagine…" "WebView2 wird hinzugefügt, die Microsoft-Komponente zum Anzeigen von Seiten…"
!insertmacro Testo MANCA "WebView2 could not be installed: check the Internet connection and run this setup again. Without it Posta does not show the text of messages." "Non sono riuscito a installare WebView2: controlla il collegamento a Internet e riapri questa installazione. Senza, Posta non mostra il testo delle mail." "WebView2 konnte nicht installiert werden: Prüfe die Internetverbindung und starte diese Installation erneut. Ohne sie zeigt Posta den Text der E-Mails nicht an."
!insertmacro Testo APERTA "Posta is still open: close it and try again." "Posta è ancora aperta: chiudila e riprova." "Posta ist noch geöffnet: Schließ es und versuch es noch einmal."
!insertmacro Testo ACCESSO "Also delete the sign-in and the copies saved on this computer? Your mail stays on your server." "Cancello anche l'accesso e le copie salvate su questo computer? La posta resta sul tuo server." "Auch die Anmeldung und die Kopien auf diesem Computer löschen? Deine E-Mails bleiben auf deinem Server."

Function .onInit
  ${IfNot} ${RunningX64}
  ${OrIfNot} ${AtLeastWin10}
    MessageBox MB_ICONSTOP "$(SISTEMA)" /SD IDOK
    Abort
  ${EndIf}
  ; The first time both are proposed; afterwards things stay as they are.
  StrCpy $VuoiIcona 1
  StrCpy $VuoiAvvio 1
  ${If} ${FileExists} "$INSTDIR\PostaPC.exe"
    ${IfNot} ${FileExists} "$DESKTOP\Posta PC.lnk"
      StrCpy $VuoiIcona 0
    ${EndIf}
    ReadRegStr $0 HKCU "${RUN}" "PostaPC"
    ${If} $0 == ""
      StrCpy $VuoiAvvio 0
    ${EndIf}
  ${ElseIf} ${Silent}
    StrCpy $VuoiIcona 0
    StrCpy $VuoiAvvio 0
  ${EndIf}
FunctionEnd

Function Scelte
  ${NSD_CreateCheckbox} 120u 128u 195u 12u "$(ICONA)"
  Pop $CasellaDesktop
  SetCtlColors $CasellaDesktop "" "${MUI_BGCOLOR}"
  ${NSD_SetState} $CasellaDesktop $VuoiIcona
  ${NSD_CreateCheckbox} 120u 145u 195u 20u "$(COLPC)"
  Pop $CasellaAvvio
  ${NSD_AddStyle} $CasellaAvvio ${BS_MULTILINE}|${BS_TOP}
  SetCtlColors $CasellaAvvio "" "${MUI_BGCOLOR}"
  ${NSD_SetState} $CasellaAvvio $VuoiAvvio
  ; The page's own text goes down to the bottom and would hide them: they go in front (no move, no resize).
  System::Call 'user32::SetWindowPos(p $CasellaDesktop, p 0, i 0, i 0, i 0, i 0, i 0x13)'
  System::Call 'user32::SetWindowPos(p $CasellaAvvio, p 0, i 0, i 0, i 0, i 0, i 0x13)'
FunctionEnd
Function Scelto
  ${NSD_GetState} $CasellaDesktop $VuoiIcona
  ${NSD_GetState} $CasellaAvvio $VuoiAvvio
FunctionEnd

; Posta stays on next to the clock: to replace it, it has to be closed.
!macro Chiudi
  ReadEnvStr $1 USERNAME
  nsExec::Exec '"$SYSDIR\taskkill.exe" /F /IM PostaPC.exe /FI "USERNAME eq $1"'
  Pop $0
  Sleep 800
!macroend
!macro CercaWebView
  ReadRegStr $0 HKLM "SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
  ReadRegStr $1 HKCU "Software\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}" "pv"
!macroend

Section
  ; Windows 11 and almost every Windows 10 already have it.
  !insertmacro CercaWebView
  ${If} "$0$1" == ""
  ${OrIf} "$0$1" == "0.0.0.0"
    DetailPrint "$(PAGINE)"
    InitPluginsDir
    File "/oname=$PLUGINSDIR\webview2.exe" "${WEBVIEW}"
    ExecWait '"$PLUGINSDIR\webview2.exe" /silent /install'
    !insertmacro CercaWebView
    ${If} "$0$1" == ""
      MessageBox MB_ICONEXCLAMATION "$(MANCA)" /SD IDOK
    ${EndIf}
  ${EndIf}
  !insertmacro Chiudi
  ; Windows can keep the program busy a moment longer: it waits until it can be removed.
  StrCpy $2 0
  ${While} ${FileExists} "$INSTDIR\PostaPC.exe"
    Delete "$INSTDIR\PostaPC.exe"
    ${IfNot} ${FileExists} "$INSTDIR\PostaPC.exe"
      ${ExitWhile}
    ${EndIf}
    IntOp $2 $2 + 1
    ${If} $2 > 40
      SetErrorLevel 3
      ${If} ${Silent}
        Exec '"$INSTDIR\PostaPC.exe" --hidden'
      ${EndIf}
      Abort "$(APERTA)"
    ${EndIf}
    Sleep 500
  ${EndWhile}
  SetOutPath "$INSTDIR"
  File "/oname=PostaPC.exe" "${PROGRAMMA}"
  File "/oname=LICENSE.txt" "..\LICENSE"
  ; The names of versions up to 1.13.
  Delete "$INSTDIR\Disinstalla.exe"
  Delete "$INSTDIR\LICENZA.txt"
  WriteUninstaller "$INSTDIR\Uninstall.exe"
  CreateShortcut "$SMPROGRAMS\Posta PC.lnk" "$INSTDIR\PostaPC.exe"
  ${If} $VuoiIcona == 1
    CreateShortcut "$DESKTOP\Posta PC.lnk" "$INSTDIR\PostaPC.exe"
  ${Else}
    Delete "$DESKTOP\Posta PC.lnk"
  ${EndIf}
  ${If} $VuoiAvvio == 1
    WriteRegStr HKCU "${RUN}" "PostaPC" '"$INSTDIR\PostaPC.exe" --hidden'
  ${Else}
    DeleteRegValue HKCU "${RUN}" "PostaPC"
  ${EndIf}
  WriteRegStr HKCU "${CHIAVE}" "DisplayName" "Posta PC"
  WriteRegStr HKCU "${CHIAVE}" "DisplayVersion" "${VERSIONE}"
  WriteRegStr HKCU "${CHIAVE}" "Publisher" "Posta"
  WriteRegStr HKCU "${CHIAVE}" "DisplayIcon" "$INSTDIR\PostaPC.exe"
  WriteRegStr HKCU "${CHIAVE}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${CHIAVE}" "UninstallString" '"$INSTDIR\Uninstall.exe"'
  WriteRegStr HKCU "${CHIAVE}" "QuietUninstallString" '"$INSTDIR\Uninstall.exe" /S'
  ${GetSize} "$INSTDIR" "/S=0K" $0 $1 $2
  WriteRegDWORD HKCU "${CHIAVE}" "EstimatedSize" "$0"
  WriteRegDWORD HKCU "${CHIAVE}" "NoModify" 1
  WriteRegDWORD HKCU "${CHIAVE}" "NoRepair" 1
  ; An update started by Posta: it opens again as it was.
  ${If} ${Silent}
    ${GetParameters} $3
    ClearErrors
    ${GetOptions} $3 "/SHOW" $4
    ; What versions up to 1.13 say.
    ${If} ${Errors}
      ClearErrors
      ${GetOptions} $3 "/MOSTRA" $4
    ${EndIf}
    ${If} ${Errors}
      Exec '"$INSTDIR\PostaPC.exe" --hidden'
    ${Else}
      Exec '"$INSTDIR\PostaPC.exe"'
    ${EndIf}
  ${EndIf}
SectionEnd

Section Uninstall
  !insertmacro Chiudi
  Delete "$INSTDIR\PostaPC.exe"
  Delete "$INSTDIR\LICENSE.txt"
  Delete "$INSTDIR\Uninstall.exe"
  RMDir "$INSTDIR"
  Delete "$SMPROGRAMS\Posta PC.lnk"
  Delete "$DESKTOP\Posta PC.lnk"
  DeleteRegValue HKCU "${RUN}" "PostaPC"
  DeleteRegKey HKCU "Software\Classes\AppUserModelId\it.posta.pc"
  DeleteRegKey HKCU "${CHIAVE}"
  ; The sign-in stays on the computer only if one wants it to; the mail is on the server anyway.
  MessageBox MB_ICONQUESTION|MB_YESNO "$(ACCESSO)" /SD IDNO IDNO fine
    RMDir /r "$LOCALAPPDATA\it.posta.pc"
  fine:
SectionEnd
