#!/usr/bin/env bash
# =============================================================
#  Quack für Linux installieren
#  (CachyOS, Arch, Manjaro, Fedora, Ubuntu, Mint …)
#
#  Im Terminal in diesem Ordner starten:   ./installieren.sh
#  Admin-Rechte (sudo) braucht es nur für die Tastatur-Freigabe.
# =============================================================
set -e
cd "$(dirname "$(readlink -f "$0")")"

DATEN="${XDG_DATA_HOME:-$HOME/.local/share}"
ZIEL="$DATEN/quack"
BIN="$HOME/.local/bin"
APPS="$DATEN/applications"
ICONS="$DATEN/icons/hicolor/256x256/apps"
AUTOSTART="${XDG_CONFIG_HOME:-$HOME/.config}/autostart"

fragen() {   # fragen "Text" → 0 bei Ja (Standard), 1 bei Nein
    if [ ! -t 0 ]; then return 1; fi   # ohne Terminal nichts ungefragt ändern
    local a
    read -r -p "$1 [J/n] " a
    [[ ! "$a" =~ ^[nN] ]]
}

echo
echo "  🦆  Quack wird installiert ..."
echo

# Läuft Quack schon? Dann erst beenden (für Updates)
[ -x "$ZIEL/quack" ] && "$ZIEL/quack" --stoppen >/dev/null 2>&1 || true
pkill -x quack >/dev/null 2>&1 || true

mkdir -p "$ZIEL" "$BIN" "$APPS" "$ICONS"
install -m 755 quack "$ZIEL/quack"
install -m 755 deinstallieren.sh "$ZIEL/deinstallieren.sh"
install -m 644 LIESMICH.txt Anleitung.html "$ZIEL/"
install -m 644 quack.png "$ICONS/quack.png"
ln -sf "$ZIEL/quack" "$BIN/quack"

# Startmenü-Einträge
cat > "$APPS/quack.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Quack
GenericName=Tasten-Sounds
Comment=Dein PC quakt bei deinen Tasten
Exec="$ZIEL/quack"
Icon=quack
Terminal=false
Categories=AudioVideo;Audio;Utility;
Keywords=quack;ente;sound;soundboard;tasten;
StartupWMClass=quack
DESKTOP

cat > "$APPS/quack-beenden.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Quack beenden
Comment=Stoppt Quack im Hintergrund
Exec="$ZIEL/quack" --stoppen
Icon=quack
Terminal=false
Categories=AudioVideo;Audio;Utility;
DESKTOP

cat > "$APPS/quack-anleitung.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Quack Anleitung
Comment=Die Anleitung von Quack im Browser
Exec=xdg-open "$ZIEL/Anleitung.html"
Icon=quack
Terminal=false
Categories=AudioVideo;Audio;Utility;
DESKTOP

update-desktop-database "$APPS" >/dev/null 2>&1 || true
echo "  ✓ Quack ist installiert (Startmenü → Quack)"

# Ton: auf Systemen mit PipeWire braucht es die ALSA-Brücke
if ! { ldconfig -p 2>/dev/null | grep -q "libasound.so.2"; } && [ ! -e /usr/lib/libasound.so.2 ]; then
    echo
    echo "  ⚠ Für den Ton fehlt alsa-lib. Installieren mit:"
    echo "      CachyOS/Arch:  sudo pacman -S alsa-lib"
    echo "      Fedora:        sudo dnf install alsa-lib"
    echo "      Ubuntu/Mint:   sudo apt install libasound2t64"
fi
if command -v pacman >/dev/null 2>&1 && pacman -Q pipewire >/dev/null 2>&1 \
        && ! pacman -Q pipewire-alsa >/dev/null 2>&1; then
    echo
    echo "  Für den Ton fehlt noch das Paket pipewire-alsa."
    if fragen "  Jetzt installieren? (sudo-Passwort nötig)"; then
        sudo pacman -S --needed pipewire-alsa || echo "  ⚠ Hat nicht geklappt, bitte später selbst installieren."
    fi
fi

# Tastatur-Freigabe: Quack liest die Tastatur über /dev/input (Gruppe "input")
NEU_ANMELDEN=0
if id -nG | grep -qw input; then
    echo "  ✓ Quack darf deine Tastatur lesen"
elif id -nG "$USER" | grep -qw input; then
    NEU_ANMELDEN=1
else
    echo
    echo "  Damit Quack deine Tasten hört, musst du in der Gruppe „input“ sein."
    echo "  (Das geht nur mit sudo. Danach einmal ab- und wieder anmelden.)"
    if fragen "  Jetzt freischalten?"; then
        if sudo usermod -aG input "$USER"; then
            NEU_ANMELDEN=1
            echo "  ✓ Freigeschaltet"
        else
            echo "  ⚠ Hat nicht geklappt. Später selbst ausführen: sudo usermod -aG input \$USER"
        fi
    fi
fi

# Autostart
echo
if fragen "  Soll Quack beim Anmelden automatisch starten?"; then
    mkdir -p "$AUTOSTART"
    cat > "$AUTOSTART/quack.desktop" <<DESKTOP
[Desktop Entry]
Type=Application
Name=Quack
Comment=Quack im Hintergrund
Exec="$ZIEL/quack" --hintergrund
Icon=quack
Terminal=false
X-GNOME-Autostart-enabled=true
DESKTOP
    echo "  ✓ Autostart ist an"
fi

echo
if [ "$NEU_ANMELDEN" = 1 ]; then
    echo "  🦆 Fertig! Melde dich jetzt einmal ab und wieder an."
    echo "     Danach im Startmenü auf „Quack“ klicken und auf „Starten“."
else
    echo "  🦆 Fertig! Das Quack-Fenster geht gleich auf."
    nohup "$ZIEL/quack" >/dev/null 2>&1 &
fi
echo
