#!/bin/bash
# Instala o Sintonia Social para o usuário atual (sem precisar de root).
set -euo pipefail
cd "$(dirname "$0")"
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
install -m755 sintonia-social ~/.local/bin/
install -m755 sintonia-social-servidor ~/.local/bin/
install -m644 icone-256.png ~/.local/share/icons/hicolor/256x256/apps/sintonia-social.png
install -m644 sintonia-social.desktop ~/.local/share/applications/
echo "Instalado. Procure por \"Sintonia Social\" no menu de aplicativos."
echo "Se não abrir, instale: sudo apt install libxkbcommon-x11-0 libgl1"
