#!/usr/bin/env bash
# Gera um vídeo sintético com o ffmpeg do PATH e roda `openlume <vídeo> --medir 10`.
# Uso: test-video.sh <pasta do pacote> <arquivo de log>
set -euo pipefail

dir=$(cd "${1:?pasta do pacote}" && pwd)
log=${2:?arquivo de log}
ext=""
[ -f "$dir/openlume.exe" ] && ext=".exe"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
cd "$work"
ffmpeg -hide_banner -v error -f lavfi -i testsrc2=size=1280x720:rate=30 \
  -t 15 -c:v libopenh264 -pix_fmt yuv420p teste.mp4

status=0
timeout --kill-after=5 90 "$dir/openlume$ext" teste.mp4 --medir 10 >saida.log 2>&1 || status=$?
cp saida.log "$OLDPWD/$log"
cat saida.log
echo "código de saída: $status"
exit "$status"
