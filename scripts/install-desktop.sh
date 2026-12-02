#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
ICON_SRC="$ROOT_DIR/assets/bigos_icon.png"

if [ ! -f "$ICON_SRC" ]; then
  echo "Erro: icone nao encontrado em $ICON_SRC" >&2
  exit 1
fi

if [ -x "$ROOT_DIR/target/release/bigos" ]; then
  BIN_PATH="$ROOT_DIR/target/release/bigos"
elif [ -x "$ROOT_DIR/target/debug/bigos" ]; then
  BIN_PATH="$ROOT_DIR/target/debug/bigos"
else
  echo "[bigos] Binario ainda nao compilado. Executando build debug..."
  "$ROOT_DIR/scripts/build-bigos.sh" debug
  BIN_PATH="$ROOT_DIR/target/debug/bigos"
fi

ICON_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor/256x256/apps"
APP_DIR="${XDG_DATA_HOME:-$HOME/.local/share}/applications"
ICON_DST="$ICON_DIR/bigos.png"
DESKTOP_DST="$APP_DIR/bigos.desktop"

mkdir -p "$ICON_DIR" "$APP_DIR"
cp "$ICON_SRC" "$ICON_DST"

cat > "$DESKTOP_DST" <<EOF
[Desktop Entry]
Type=Application
Version=1.0
Name=BigOS
GenericName=Retro Workstation Simulator
Comment=Ambiente de desktop retrô anos 90 em Rust puro com assistente Big e mods Lua
Exec=$BIN_PATH
Path=$ROOT_DIR
Icon=$ICON_DST
Terminal=false
Categories=Game;System;Utility;
Keywords=retro;workstation;irix;cde;os;rust;lua;
StartupWMClass=bigos
StartupNotify=true
EOF

chmod +x "$DESKTOP_DST"

if command -v update-desktop-database >/dev/null 2>&1; then
  update-desktop-database "$APP_DIR" >/dev/null 2>&1 || true
fi
if command -v gtk-update-icon-cache >/dev/null 2>&1; then
  gtk-update-icon-cache -f -t "${XDG_DATA_HOME:-$HOME/.local/share}/icons/hicolor" >/dev/null 2>&1 || true
fi

echo "[bigos] Icone instalado em:   $ICON_DST"
echo "[bigos] Atalho instalado em:  $DESKTOP_DST"
echo "[bigos] Executavel associado: $BIN_PATH"
