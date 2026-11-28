# 🦆 Quack

**Dein PC quakt, wenn du bestimmte Tasten drückst.**

Quack läuft unsichtbar im Hintergrund und funktioniert in jedem Programm: im Browser, in Discord oder im Spiel.
Es gibt zwei Sounds. **Sound 1** ist eine Ente, **Sound 2** kommt standardmäßig bei der Rücktaste ⌫.

## ⬇️ Download

**[QuackSetup.exe herunterladen](https://github.com/keininternet11/quack/releases/latest/download/QuackSetup.exe)** (Windows 10/11)

Oder unter **[Releases](https://github.com/keininternet11/quack/releases/latest)**, dort liegt auch die Anleitung als HTML-Datei.

> **Windows-Warnung?** Quack ist nicht offiziell signiert. Bei „Der Computer wurde durch Windows geschützt“ klickst du auf **Weitere Informationen → Trotzdem ausführen**.
> Wird das Setup komplett blockiert, ist die *Intelligente App-Steuerung* an:
> Windows-Sicherheit → App- & Browsersteuerung → Intelligente App-Steuerung → Aus.

## ✨ Was Quack kann

- Quakt bei den Tasten, die du festlegst, oder bei jeder Taste
- **Zwei Sounds:** Du legst fest, welche Tasten Sound 1 und welche Sound 2 haben
- **Einstellungsmenü:** Tasten einfach drücken statt eintippen, Änderungen gelten sofort
- **Autostart** mit Windows, läuft unsichtbar im Hintergrund
- **Eigene Sounds:** `quack.wav` / `quack2.wav` (oder `.mp3`) in den Installationsordner legen
- Installation ohne Admin-Rechte, Deinstallation über die Windows-Einstellungen

## 🎮 Benutzen

Nach der Installation findest du im Startmenü unter **Quack**:

| Eintrag | Was passiert |
|---|---|
| Quack starten | startet Quack unsichtbar im Hintergrund |
| Quack einstellen | Tasten für Sound 1 und 2 ändern, Autostart an/aus |
| Quack beenden | stoppt Quack |
| Quack Anleitung | die ausführliche Anleitung |
| Quack deinstallieren | entfernt Quack wieder |

Die komplette Anleitung steht in [`installer/LIESMICH.txt`](installer/LIESMICH.txt).

## ⌨️ Kommandozeile

```
quack.exe                     startet mit den gespeicherten Tasten
quack.exe --einstellen        öffnet das Einstellungsmenü
quack.exe --hintergrund       läuft unsichtbar (für Autostart)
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

Die `quack.wav` wird beim Bauen direkt in die exe eingebaut. Durch `.cargo/config.toml` braucht die exe keine zusätzlichen Microsoft-Bibliotheken.

**Setup bauen** (mit [NSIS](https://nsis.sourceforge.io)):

1. `target/release/quack.exe` und `quack.wav` in den Ordner `installer/` kopieren
2. `makensis -INPUTCHARSET UTF8 installer/einstellungen.nsi`
3. `makensis -INPUTCHARSET UTF8 installer/quack.nsi` erzeugt dann `installer/QuackSetup.exe`

Unter Linux läuft Quack auch. Dein Benutzer muss dafür in der Gruppe `input` sein: `sudo usermod -aG input $USER`.

## 🔊 Sounds

- Ente: freesound_community (Pixabay)
- Sound 2: „Kann es sein, dass du dumm bist oder so xD“

---

Gemacht von **kein_internet** 🦆
