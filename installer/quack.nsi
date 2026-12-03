; Quack Installer – baut QuackSetup.exe
; Installiert ohne Admin-Rechte nach %LOCALAPPDATA%\Programs\Quack

Unicode true
!include "MUI2.nsh"
!include "nsDialogs.nsh"
!include "LogicLib.nsh"

!define APPNAME "Quack"
!define VERSION "2.4.0"
!define UNINSTKEY "Software\Microsoft\Windows\CurrentVersion\Uninstall\${APPNAME}"
!define RUNKEY "Software\Microsoft\Windows\CurrentVersion\Run"

Name "${APPNAME}"
OutFile "QuackSetup.exe"
InstallDir "$LOCALAPPDATA\Programs\${APPNAME}"
InstallDirRegKey HKCU "Software\${APPNAME}" "InstallDir"
RequestExecutionLevel user
SetCompressor /SOLID lzma
Icon "quack.ico"
UninstallIcon "quack.ico"

VIProductVersion "${VERSION}.0"
VIAddVersionKey "ProductName" "${APPNAME}"
VIAddVersionKey "FileDescription" "Quack Installer"
VIAddVersionKey "FileVersion" "${VERSION}"
VIAddVersionKey "LegalCopyright" "kein_internet"

Var TastenFeld
Var Tasten

!define MUI_ABORTWARNING
!define MUI_ICON "quack.ico"
!define MUI_UNICON "quack.ico"
!define MUI_WELCOMEPAGE_TITLE "Quack installieren"
!define MUI_WELCOMEPAGE_TEXT "Quack lässt deinen PC quaken, wenn du bestimmte Tasten drückst.$\r$\n$\r$\nKlick auf Weiter, um loszulegen."
!define MUI_FINISHPAGE_RUN
!define MUI_FINISHPAGE_RUN_TEXT "Quack jetzt starten und öffnen"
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
  ${NSD_CreateLabel} 0 0 100% 36u "Bei welchen Tasten soll die Ente quaken? Mit Leerzeichen getrennt, z. B. $\"q space$\".$\r$\nSondertasten: space, enter, esc, tab, leftshift, leftctrl, up, down, left, right …$\r$\nMit $\"--all$\" quakt es bei jeder Taste. Später änderst du alles bequem im Quack-Fenster."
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
  Sleep 400
  Exec '"$INSTDIR\quack.exe"'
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
  File "LIESMICH.txt"
  File "Anleitung.html"
  File "Quack Einstellungen.exe"
  File "quack.ico"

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

  ; Reste älterer Versionen aufräumen
  Delete "$SMPROGRAMS\${APPNAME}\Quack starten.lnk"
  Delete "$SMPROGRAMS\${APPNAME}\Quack einstellen.lnk"
  Delete "$DESKTOP\Quack starten.lnk"
  Delete "$DESKTOP\Quack einstellen.lnk"
  Delete "$SMSTARTUP\Quack.lnk"

  ; Startmenü
  CreateDirectory "$SMPROGRAMS\${APPNAME}"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack.lnk" "$INSTDIR\quack.exe" "" "$INSTDIR\quack.ico" 0
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack beenden.lnk" "$INSTDIR\quack.exe" "--stoppen" "$SYSDIR\shell32.dll" 27
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack Anleitung.lnk" "$INSTDIR\Anleitung.html"
  CreateShortCut "$SMPROGRAMS\${APPNAME}\Quack deinstallieren.lnk" "$INSTDIR\Deinstallieren.exe"

  ; Deinstallation
  WriteUninstaller "$INSTDIR\Deinstallieren.exe"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayName" "${APPNAME}"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayVersion" "${VERSION}"
  WriteRegStr HKCU "${UNINSTKEY}" "Publisher" "kein_internet"
  WriteRegStr HKCU "${UNINSTKEY}" "DisplayIcon" "$INSTDIR\quack.ico"
  WriteRegStr HKCU "${UNINSTKEY}" "InstallLocation" "$INSTDIR"
  WriteRegStr HKCU "${UNINSTKEY}" "UninstallString" '"$INSTDIR\Deinstallieren.exe"'
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoModify" 1
  WriteRegDWORD HKCU "${UNINSTKEY}" "NoRepair" 1
SectionEnd

Section "Verknüpfung auf dem Desktop" SecDesktop
  SetOutPath "$INSTDIR"
  CreateShortCut "$DESKTOP\Quack.lnk" "$INSTDIR\quack.exe" "" "$INSTDIR\quack.ico" 0
SectionEnd

Section "Mit Windows automatisch starten" SecAutostart
  ; gleicher Eintrag, den "Quack einstellen" an/aus schaltet
  WriteRegStr HKCU "${RUNKEY}" "Quack" '"$INSTDIR\quack.exe" --hintergrund'
SectionEnd

!insertmacro MUI_FUNCTION_DESCRIPTION_BEGIN
  !insertmacro MUI_DESCRIPTION_TEXT ${SecMain} "Das Quack-Programm und der Entensound."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecDesktop} "Legt eine Quack-Verknüpfung mit Enten-Icon auf den Desktop."
  !insertmacro MUI_DESCRIPTION_TEXT ${SecAutostart} "Quack startet bei jeder Windows-Anmeldung unsichtbar im Hintergrund. Kannst du später im Quack-Fenster ändern."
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
  Delete "$INSTDIR\quack.ico"
  Delete "$INSTDIR\Deinstallieren.exe"
  RMDir "$INSTDIR"
  Delete "$DESKTOP\Quack.lnk"
  Delete "$DESKTOP\Quack starten.lnk"
  Delete "$DESKTOP\Quack einstellen.lnk"
  DeleteRegValue HKCU "${RUNKEY}" "Quack"
  SetShellVarContext current
  Delete "$APPDATA\Quack\tasten.txt"
  Delete "$APPDATA\Quack\sound1.wav"
  Delete "$APPDATA\Quack\sound1.mp3"
  Delete "$APPDATA\Quack\sound2.wav"
  Delete "$APPDATA\Quack\sound2.mp3"
  RMDir /r "$APPDATA\Quack\sounds"
  Delete "$APPDATA\Quack\statistik.txt"
  RMDir "$APPDATA\Quack"
  RMDir /r "$SMPROGRAMS\${APPNAME}"
  DeleteRegKey HKCU "${UNINSTKEY}"
  DeleteRegKey HKCU "Software\${APPNAME}"
SectionEnd
