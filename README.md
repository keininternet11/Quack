<p align="center"><img src="installer/quack.png" width="128" alt="Quack-Icon"></p>

# 🦆 Quack

**Dein PC quakt, wenn du bestimmte Tasten drückst.**

Quack läuft unsichtbar im Hintergrund und funktioniert in jedem Programm: im Browser, in Discord oder im Spiel.
Du kannst **beliebig viele Sounds** haben, jeder mit eigenen Tasten. Am Anfang gibt es eine Ente (Q und Leertaste) und „Kann es sein …“ (Rücktaste ⌫).
Alles stellst du bequem im **Quack-Fenster** ein, ganz ohne Konsole.

## ⬇️ Download

**[QuackSetup.exe herunterladen](https://github.com/keininternet11/Quack/releases/latest/download/QuackSetup.exe)** (Windows 10/11)

Oder unter **[Releases](https://github.com/keininternet11/Quack/releases/latest)**, dort liegt auch die Anleitung als HTML-Datei.

> **Windows-Warnung?** Quack ist nicht offiziell signiert. Bei „Der Computer wurde durch Windows geschützt“ klickst du auf **Weitere Informationen → Trotzdem ausführen**.
> Wird das Setup komplett blockiert, ist die *Intelligente App-Steuerung* an:
> Windows-Sicherheit → App- & Browsersteuerung → Intelligente App-Steuerung → Aus.

## ✨ Was Quack kann

- **Quack-Fenster:** Starten und Stoppen, Tasten verwalten, Sounds und Lautstärke, alles mit Knöpfen
- **Tasten aufnehmen:** Klick auf „+ Tasten aufnehmen“ und drück die Tasten, fertig
- **Beliebig viele Sounds:** hinzufügen, umbenennen, löschen, jeder mit eigenen Tasten und eigener Farbe
- **Eigene Sounds:** WAV oder MP3 vom PC, dazu eingebaut: Ente, „Kann es sein …“, Synth-Quak
- Ein Sound kann auch bei **allen anderen Tasten** kommen
- **Speichern-Knopf:** Änderungen gelten sofort, ohne Neustart
- **Pausieren per Tastenkombi** (Standard Strg + Alt + Q, änderbar) – mit kurzem Hinweiston
- **Ente in der Taskleiste:** Rechtsklick zum Öffnen, Pausieren oder Beenden; grau = pausiert
- **Lautstärke und Wartezeit pro Sound:** lange Clips überlagern sich nicht mehr
- **Tastenkombis als Auslöser:** z. B. Strg + Z spielt einen eigenen Sound
- **Varianten:** mehrere Dateien pro Sound – zufällig, der Reihe nach oder gemischt (jede einmal)
- **🎲 Zufalls-Sound:** spielt bei seiner Taste einen deiner anderen Sounds – du wählst, welche mitmachen
- **Update-Hinweis:** das Fenster sagt Bescheid, wenn es eine neue Version gibt
- **Lautstärkeregler** und **Autostart** mit Windows (unsichtbar im Hintergrund)
- Änderungen gelten sofort, ohne Neustart
- Installation ohne Admin-Rechte, Deinstallation über die Windows-Einstellungen

## 🎮 Benutzen

Nach der Installation findest du im Startmenü unter **Quack**:

| Eintrag | Was passiert |
|---|---|
| Quack | öffnet das Quack-Fenster |
| Quack beenden | stoppt Quack |
| Quack Anleitung | die ausführliche Anleitung |
| Quack deinstallieren | entfernt Quack wieder |

Das Fenster kannst du schließen. Quack läuft im Hintergrund weiter, bis du auf „Stoppen“ klickst.
Die komplette Anleitung steht in [`installer/LIESMICH.txt`](installer/LIESMICH.txt).

## ⌨️ Kommandozeile

```
quack.exe                     öffnet das Quack-Fenster
quack.exe --hintergrund       startet Quack unsichtbar (für Autostart)
quack.exe --stoppen           beendet ein laufendes Quack
quack.exe q space             quakt bei Q und Leertaste (ignoriert Einstellungen)
quack.exe --all               quakt bei jeder Taste
quack.exe --learn             zeigt die Namen gedrückter Tasten
quack.exe --sound datei.mp3   ersetzt die Datei des 1. Sounds
quack.exe --sound2 datei.mp3  ersetzt die Datei des 2. Sounds
```

## 🛠️ Selbst bauen

Du brauchst [Rust](https://rustup.rs) (unter Windows mit den Visual Studio C++ Build Tools).

```powershell
cargo build --release
```

Das Fenster ist mit [egui](https://github.com/emilk/egui) gebaut. Die eingebauten Sounds (`quack.wav`, `quack2.wav`) werden beim Bauen direkt in die exe gepackt. Durch `.cargo/config.toml` braucht die exe keine zusätzlichen Microsoft-Bibliotheken.

**Setup bauen** (mit [NSIS](https://nsis.sourceforge.io)):

1. `target/release/quack.exe` in den Ordner `installer/` kopieren
2. Im Ordner `installer/`: `makensis -INPUTCHARSET UTF8 einstellungen.nsi`
3. Danach: `makensis -INPUTCHARSET UTF8 quack.nsi` erzeugt `QuackSetup.exe`

Unter Linux läuft Quack auch. Dein Benutzer muss dafür in der Gruppe `input` sein: `sudo usermod -aG input $USER`.

## 🔊 Sounds

- Ente: freesound_community (Pixabay)
- „Kann es sein, dass du dumm bist oder so xD“

---

Gemacht von **kein_internet** 🦆
