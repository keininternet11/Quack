<p align="center"><img src="installer/quack.png" width="128" alt="Quack-Icon"></p>

# 🦆 Quack

**Dein PC quakt, wenn du bestimmte Tasten drückst.**

Quack läuft unsichtbar im Hintergrund und funktioniert in jedem Programm: im Browser, in Discord oder im Spiel.
Es gibt zwei Sounds. **Sound 1** ist eine Ente, **Sound 2** kommt standardmäßig bei der Rücktaste ⌫.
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
- **Zwei Sounds:** Du legst fest, welche Tasten Sound 1 und welche Sound 2 haben, oder Sound 1 bei allen Tasten
- **Eigene Sounds:** WAV oder MP3 im Fenster auswählen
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
quack.exe --sound datei.mp3   eigene Sounddatei für Sound 1
quack.exe --sound2 datei.mp3  eigene Sounddatei für Sound 2
```

## 🛠️ Selbst bauen

Du brauchst [Rust](https://rustup.rs) (unter Windows mit den Visual Studio C++ Build Tools).

```powershell
cargo build --release
```

Das Fenster ist mit [egui](https://github.com/emilk/egui) gebaut. Die `quack.wav` wird beim Bauen direkt in die exe eingebaut. Durch `.cargo/config.toml` braucht die exe keine zusätzlichen Microsoft-Bibliotheken.

**Setup bauen** (mit [NSIS](https://nsis.sourceforge.io)):

1. `target/release/quack.exe` und `quack.wav` in den Ordner `installer/` kopieren
2. Im Ordner `installer/`: `makensis -INPUTCHARSET UTF8 einstellungen.nsi`
3. Danach: `makensis -INPUTCHARSET UTF8 quack.nsi` erzeugt `QuackSetup.exe`

Unter Linux läuft Quack auch. Dein Benutzer muss dafür in der Gruppe `input` sein: `sudo usermod -aG input $USER`.

## 🔊 Sounds

- Ente: freesound_community (Pixabay)
- Sound 2: „Kann es sein, dass du dumm bist oder so xD“

---

Gemacht von **kein_internet** 🦆
