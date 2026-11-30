; Kleiner Starter: öffnet das Quack-Einstellungsmenü (quack.exe --einstellen)
Unicode true
Name "Quack Einstellungen"
OutFile "Quack Einstellungen.exe"
RequestExecutionLevel user
SilentInstall silent
SetCompressor /SOLID lzma
Icon "quack.ico"

VIProductVersion "2.0.0.0"
VIAddVersionKey "ProductName" "Quack Einstellungen"
VIAddVersionKey "FileDescription" "Quack Einstellungen"
VIAddVersionKey "FileVersion" "2.0.0"
VIAddVersionKey "LegalCopyright" "kein_internet"

Section
  IfFileExists "$EXEDIR\quack.exe" +3
    MessageBox MB_ICONEXCLAMATION "quack.exe wurde nicht gefunden.$\r$\nDiese Datei muss im selben Ordner wie quack.exe liegen."
    Quit
  SetOutPath "$EXEDIR"
  Exec '"$EXEDIR\quack.exe"'
SectionEnd
