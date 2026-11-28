; Quack Installer – baut QuackSetup.exe
; Installiert ohne Admin-Rechte nach %LOCALAPPDATA%\Programs\Quack

Unicode true
!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"

!define APPNAME "Quack"
!define VERSION "1.0.0"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APPNAME}"
OutFile "QuackSetup.exe"
InstallDir "$LOCALAPPDATA\Programs\${APPNAME}"
InstallDirRegKey HKCU "Software\${APPNAME}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APPNAME}"
VIAddVersionKey "FileDescription" "Quack Installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "kein_internet"

Var TastenFeld
Var Tasten

!define MUI_ABORTWARNING
!define MUI_WELCOMEPAGE_TITLE "Quack installieren"
!define MUI_WELCOMEPAGE_TEXT "Quack lässt deinen PC quaken, wenn du bestimmte Tasten drückst.$\r$\n$\r$\nKlick auf Weiter, um loszulegen."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Quack jetzt starten"
!define MUI_FINISHPAGE_RUN_FUNCTION StarteQuack
!define MUI_FINISHPAGE_SHOWREADME "$INSTDIR\Anleitung.html"
!define MUI_FINISHPAGE_SHOWREADME_TEXT "Anleitung anzeigen"
!define MUI_FINISHPAGE_SHOWREADME_NOTCHECKED

!insertmacro MUI_PAGE_WELCOME
Page custom TastenSeite TastenSeiteFertig
!insertmacro MUI_PAGE_COMPONENTS
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_PAGE_FINISH

!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES

!insertmacro MUI_LANGUAGE "German"

; ---------- Seite: Welche Tasten? ----------
Function TastenSeite
  ; Bei einem Update gibt es schon Einstellungen -> Seite überspringen, nichts überschreiben
  SetShellVarContext current
  IfFileExists "$APPDATA\Quack\tasten.txt" 0 +2
    Abort
  !insertmacro MUI_HEADER_TEXT "Tasten auswählen" "Bei welchen Tasten soll dein PC quaken?"
  nsDialogs::Create 1018
  Pop $0
  ${NSD_CreateLabel} 0 0 100% 36u "Gib die Tasten mit Leerzeichen getrennt ein, z. B. $\"q space enter$\".$\r$\nSondertasten: space, enter, esc, tab, leftshift, leftctrl, up, down, left, right …$\r$\nMit $\"--all$\" quakt es bei jeder Taste. Später änderst du das (und die Tasten für Sound 2) unter Startmenü > Quack einstellen."
  Pop $0
  ${NSD_CreateText} 0 44u 100% 13u "$Tasten"
  Pop $TastenFeld
  nsDialogs::Show
FunctionEnd

Function TastenSeiteFertig
  ${NSD_GetText} $TastenFeld $Tasten
  ${If} $Tasten == ""
    StrCpy $Tasten "q space"
  ${EndIf}
FunctionEnd

Function .onInit
  ReadRegStr $Tasten HKCU "Software\${APPNAME}" "Tasten"
  ${If} $Tasten == ""
    StrCpy $Tasten "q space"
  ${EndIf}
FunctionEnd

Function StarteQuack
  SetOutPath "$INSTDIR"
  Exec '"$INSTDIR\quack.exe" --hintergrund'
FunctionEnd

; ---------- Komponenten ----------
Section "Quack (Programm + Entensound)" SecMain
  SectionIn RO
  ; laufendes Quack beenden, damit die Datei ersetzt werden kann
  nsExec::Exec 'taskkill /IM quack.exe /F'
  Pop $0
  Sleep 300

  SetOutPath "$INSTDIR"
  File "quack.exe"
  File "quack.wav"
  !if /FileExists "quack2.wav"
    File "quack2.wav"
  !endif
  File "LIESMICH.txt"
  File "Anleitung.html"
  File "Quack Einstellungen.exe"

  WriteRegStr HKCU "Software\${APPNAME}" "InstallDir" "$INSTDIR"
  WriteRegStr HKCU "Software\${APPNAME}" "Tasten" "$Tasten"

  ; Einstellungsdatei, die quack.exe liest (%APPDATA%\Quack\tasten.txt)
  SetShellVarContext current
  IfFileExists "$APPDATA\Quack\tasten.txt" schon_eingestellt
    CreateDirectory "$APPDATA\Quack"
    FileOpen $0 "$APPDATA\Quack\tasten.txt" w
    FileWrite $0 "$Tasten$\r$\n"
    FileClose $0
  schon_eingestellt:

  ; Reste der alten Version aufräumen
  Delete "$SMPROGRAMS\${APPNAME}\Quack.lnk"
  Delete "$DESKTOP\Quack.lnk"
  Delete "$SMSTARTUP\Quack.lnk"

  ; Startmenü
  CreateDirectory "$SMPROGRAMS\${APPNAME}"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack starten.lnk" "$INSTDIR\quack.exe" "--hintergrund" "$INSTDIR\quack.exe" 0
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack einstellen.lnk" "$INSTDIR\Quack Einstellungen.exe"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack beenden.lnk" "$SYSDIR\taskkill.exe" "/IM quack.exe /F" "$SYSDIR\shell32.dll" 27 SW_SHOWMINIMIZED
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack Anleitung.lnk" "$INSTDIR\Anleitung.html"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack deinstallieren.lnk" "$INSTDIR\Deinstallieren.exe"

  ; Deinstallation
  WriteUninstaller "$INSTDIR\Deinstallieren.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "kein_internet"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\quack.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\Deinstallieren.exe"'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
SectionEnd

Section "Verknüpfung auf dem Desktop" SecDesktop
  SetOutPath "$INSTDIR"
  CreateShortCut "$DESKTOP\Quack starten.lnk" "$INSTDIR\quack.exe" "--hintergrund" "$INSTDIR\quack.exe" 0
  CreateShortCut "$DESKTOP\Quack einstellen.lnk" "$INSTDIR\Quack Einstellungen.exe"
SectionEnd

Section "Mit Windows automatisch starten" SecAutostart
  ; gleicher Eintrag, den "Quack einstellen" an/aus schaltet
  WriteRegStr HKCU "${RUNKEY}" "Quack" '"$INSTDIR\quack.exe" --hintergrund'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "Das Quack-Programm und der Entensound."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Legt $\"Quack starten$\" und $\"Quack einstellen$\" auf den Desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAutostart} "Quack startet bei jeder Windows-Anmeldung unsichtbar im Hintergrund. Kannst du später in den Einstellungen ändern."
!insertmacro MUI_FUNCTION_DESCRIPTION_END

; ---------- Deinstallieren ----------
Section "Uninstall"
  nsExec::Exec 'taskkill /IM quack.exe /F'
  Pop $0
  Sleep 300
  Delete "$INSTDIR\quack.exe"
  Delete "$INSTDIR\quack.wav"
  Delete "$INSTDIR\quack2.wav"
  Delete "$INSTDIR\LIESMICH.txt"
  Delete "$INSTDIR\Anleitung.html"
  Delete "$INSTDIR\Quack Einstellungen.exe"
  Delete "$INSTDIR\Deinstallieren.exe"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\Quack starten.lnk"
  Delete "$DESKTOP\Quack einstellen.lnk"
  DeleteRegValue HKCU "${RUNKEY}" "Quack"
  SetShellVarContext current
  Delete "$APPDATA\Quack\tasten.txt"
  RMDir "$APPDATA\Quack"
  RMDir /r "$SMPROGRAMS\${APPNAME}"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "Software\${APPNAME}"
SectionEnd
