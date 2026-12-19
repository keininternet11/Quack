<p align="center"><img src="installer/quack.png" width="128" alt="Quack-Icon"></p>

# 🦆 Quack

**Dein PC quakt, wenn du bestimmte Tasten drückst.**

Quack läuft unsichtbar im Hintergrund und funktioniert in jedem Programm: im Browser, in Discord oder im Spiel.
Du kannst **beliebig viele Sounds** haben, jeder mit eigenen Tasten. Am Anfang gibt es eine Ente (Q und Leertaste) und „Kann es sein …“ (Rücktaste ⌫).
Alles stellst du bequem im **Quack-Fenster** ein, ganz ohne Konsole.

## ⬇️ Download

**[QuackSetup.exe herunterladen](https://github.com/keininternet11/Quack/releases/latest/download/QuackSetup.exe)** (Windows 10/11)

**[quack-linux.tar.gz herunterladen](https://github.com/keininternet11/Quack/releases/latest/download/quack-linux.tar.gz)** (Linux: CachyOS, Arch, Fedora, Ubuntu … mit Wayland oder X11)

Oder unter **[Releases](https://github.com/keininternet11/Quack/releases/latest)**, dort liegt auch die Anleitung als HTML-Datei.

> **Windows-Warnung?** Quack ist nicht offiziell signiert. Bei „Der Computer wurde durch Windows geschützt“ klickst du auf **Weitere Informationen → Trotzdem ausführen**.
> Wird das Setup komplett blockiert, ist die *Intelligente App-Steuerung* an:
> Windows-Sicherheit → App- & Browsersteuerung → Intelligente App-Steuerung → Aus.

### 🐧 Linux

```bash
tar xzf quack-linux.tar.gz
cd quack
./installieren.sh
```

Der Installer legt Quack in `~/.local/share/quack` ab, trägt es ins Startmenü ein und schaltet die Tastatur-Freigabe frei (Gruppe `input`, danach einmal ab- und wieder anmelden). Auf CachyOS/Arch installiert er bei Bedarf `pipewire-alsa` für den Ton. Entfernen: `~/.local/share/quack/deinstallieren.sh`.

Auf **CachyOS/Arch** geht auch das PKGBUILD im Ordner [`linux/`](linux): `makepkg -si`.

## ✨ Was Quack kann

- **Quack-Fenster:** Starten, Stoppen, Pausieren und alle Einstellungen mit Knöpfen, gespeichert wird per Knopf (Strg+S)
- **Beliebig viele Sounds:** jeder mit eigenen Tasten, Tastenkombis (z. B. Strg + Z), Farbe, Lautstärke, Wartezeit und Tonhöhen-Variation
- **Varianten:** mehrere Dateien pro Sound, zufällig, der Reihe nach oder gemischt
- **🎲 Zufalls-Sound:** spielt einen deiner anderen Sounds
- **Mikrofon-Aufnahme:** eigene Sounds aufnehmen, die Stille wird automatisch abgeschnitten
- **Sound-Schnitt:** Wellenform mit Griffen für Anfang und Ende
- **Profile:** z. B. „Gaming“ und „Stream“, Wechsel per Strg + Alt + W oder über die Taskleiste
- **Soundboard:** große Knöpfe zum Abspielen, auch als eigenes Fenster und auf Wunsch immer im Vordergrund
- **Sound-Pakete (.quackpack):** Profile mit allen Sounds exportieren und importieren
- **Statistik:** heute, insgesamt, meistgedrückte Tasten und Sounds
- **Pausieren per Tastenkombi** (Strg + Alt + Q) und eine **Ente in der Taskleiste**
- **Autostart**, **Update-Hinweis**, Installation ohne Admin-Rechte
- **Windows und Linux** (CachyOS, Arch, Fedora, Ubuntu …)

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

**Unter Linux** bauen (CachyOS/Arch: `sudo pacman -S rust alsa-lib`):

```bash
cargo build --release
```

Die Tasten liest Quack unter Linux direkt über `/dev/input` (klappt unter Wayland und X11). Dein Benutzer muss dafür in der Gruppe `input` sein: `sudo usermod -aG input $USER`. Die Ente in der Taskleiste läuft über StatusNotifierItem (KDE Plasma, unter GNOME mit der AppIndicator-Erweiterung).

## 🔊 Sounds

- Ente: freesound_community (Pixabay)
- „Kann es sein, dass du dumm bist oder so xD“

---

Gemacht von **kein_internet** 🦆
