#!/usr/bin/env bash
# Quack wieder entfernen.   Starten mit:  ~/.local/share/quack/deinstallieren.sh
DATEN="${XDG_DATA_HOME:-$HOME/.local/share}"
ZIEL="$DATEN/quack"
KONFIG="${XDG_CONFIG_HOME:-$HOME/.config}"

echo "🦆 Quack wird entfernt ..."
[ -x "$ZIEL/quack" ] && "$ZIEL/quack" --stoppen >/dev/null 2>&1
pkill -x quack >/dev/null 2>&1

rm -f "$DATEN/applications/quack.desktop" \
      "$DATEN/applications/quack-beenden.desktop" \
      "$DATEN/applications/quack-anleitung.desktop" \
      "$DATEN/icons/hicolor/256x256/apps/quack.png" \
      "$KONFIG/autostart/quack.desktop"
[ -L "$HOME/.local/bin/quack" ] && rm -f "$HOME/.local/bin/quack"
update-desktop-database "$DATEN/applications" >/dev/null 2>&1

if [ -d "$KONFIG/Quack" ]; then
    a="j"
    if [ -t 0 ]; then read -r -p "Auch Einstellungen, eigene Sounds und Statistik löschen? [j/N] " a; else a="n"; fi
    [[ "$a" =~ ^[jJyY] ]] && rm -rf "$KONFIG/Quack" && echo "  ✓ Einstellungen gelöscht"
fi

rm -rf "$ZIEL"
echo "  ✓ Quack ist entfernt. Tschüss! 🦆"
