#!/bin/bash
# Monta "Sintonia Social.app" (uso: criar-app.sh <executavel-app> [executavel-servidor]).
# Roda no macOS (usa sips e iconutil). O servidor sem janela vai junto, em
# Contents/MacOS, para quem quiser rodar pelo Terminal.
set -euo pipefail
BIN="$1"
SERVIDOR="${2:-}"
RAIZ="$(cd "$(dirname "$0")/../.." && pwd)"
VERSAO="$(grep -m1 '^version' "$RAIZ/Cargo.toml" | cut -d'"' -f2)"
APP="Sintonia Social.app"
rm -rf "$APP"
mkdir -p "$APP/Contents/MacOS" "$APP/Contents/Resources"
cp "$BIN" "$APP/Contents/MacOS/sintonia-social"
chmod +x "$APP/Contents/MacOS/sintonia-social"
if [ -n "$SERVIDOR" ]; then
  cp "$SERVIDOR" "$APP/Contents/MacOS/sintonia-social-servidor"
  chmod +x "$APP/Contents/MacOS/sintonia-social-servidor"
fi

# Ícone .icns a partir do PNG de 1024 px do Sintonia (tamanhos normal e @2x).
ICONSET="$(mktemp -d)/sintonia.iconset"
mkdir -p "$ICONSET"
ORIGEM="$RAIZ/assets/icones/icone-1024.png"
for t in 16 32 128 256 512; do
  sips -z $t $t "$ORIGEM" --out "$ICONSET/icon_${t}x${t}.png" >/dev/null
  sips -z $((t*2)) $((t*2)) "$ORIGEM" --out "$ICONSET/icon_${t}x${t}@2x.png" >/dev/null
done
iconutil -c icns "$ICONSET" -o "$APP/Contents/Resources/sintonia.icns"

sed "s/__VERSAO__/$VERSAO/g" "$RAIZ/packaging/macos/Info.plist" > "$APP/Contents/Info.plist"
# Assinatura ad-hoc: sem ela o macOS em Apple Silicon recusa o binário universal.
codesign --force --deep --sign - "$APP" >/dev/null 2>&1 || true
echo "Criado: $APP ($VERSAO)"
