#!/usr/bin/env bash
# Sobe o MediaMTX do soak (Linux, macOS ou Windows/Git Bash). Baixa a versão
# oficial do GitHub para o sistema atual, usa soak/mediamtx.yml e espera a
# Control API (127.0.0.1:9997) responder. Fica rodando em segundo plano.
#
# Uso:    soak/mediamtx.sh [pasta] [versão]
# Parar:  kill "$(cat <pasta>/mediamtx.pid)"
# Mesmo padrão do Sintonia Stream (scripts/soak/mediamtx.sh).
set -euo pipefail

AQUI="$(cd "$(dirname "$0")" && pwd)"
PASTA="${1:-${RUNNER_TEMP:-/tmp}/mediamtx-sintonia-social}"
VERSAO="${2:-${MEDIAMTX_VERSION:-1.21.4}}"
VERSAO="${VERSAO#v}"

case "$(uname -s)" in
  Linux) so=linux; ext=tar.gz; bin=mediamtx ;;
  Darwin) so=darwin; ext=tar.gz; bin=mediamtx ;;
  MINGW* | MSYS* | CYGWIN*) so=windows; ext=zip; bin=mediamtx.exe ;;
  *) echo "sistema não suportado: $(uname -s)"; exit 2 ;;
esac
case "$(uname -m)" in
  x86_64 | amd64) arq=amd64 ;;
  arm64 | aarch64) arq=arm64 ;;
  *) echo "processador não suportado: $(uname -m)"; exit 2 ;;
esac

mkdir -p "$PASTA"
cp "$AQUI/mediamtx.yml" "$PASTA/mediamtx.yml"
cd "$PASTA"
if [ ! -x "$bin" ]; then
  pacote="mediamtx_v${VERSAO}_${so}_${arq}.${ext}"
  url="https://github.com/bluenviron/mediamtx/releases/download/v${VERSAO}/${pacote}"
  echo "== baixando $url"
  curl -fsSL --retry 4 --retry-delay 3 -o "$pacote" "$url"
  if [ "$ext" = zip ]; then
    unzip -oq "$pacote" || 7z x -y "$pacote" > /dev/null
  else
    tar -xzf "$pacote"
  fi
  rm -f "$pacote"
  # O pacote traz um mediamtx.yml de exemplo: vale o nosso.
  cp "$AQUI/mediamtx.yml" mediamtx.yml
fi

echo "== subindo o MediaMTX $VERSAO ($so/$arq)"
nohup "./$bin" mediamtx.yml > mediamtx.log 2>&1 &
echo $! > mediamtx.pid

for _ in $(seq 1 30); do
  if curl -fs http://127.0.0.1:9997/v3/paths/list > /dev/null 2>&1; then
    echo "MediaMTX no ar: RTMP 1935, RTSP 8554, SRT 8890, API 9997 (pasta: $PASTA)"
    exit 0
  fi
  if ! kill -0 "$(cat mediamtx.pid)" 2>/dev/null; then
    echo "o MediaMTX fechou ao abrir:"; tail -20 mediamtx.log; exit 1
  fi
  sleep 1
done
echo "a Control API do MediaMTX não respondeu em 30 s:"; tail -20 mediamtx.log
exit 1
