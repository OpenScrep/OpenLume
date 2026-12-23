#!/usr/bin/env bash
# Baixa ffmpeg/ffprobe SÓ para o teste da release no CI. Não entram nos pacotes
# nem nos anexos (decisão do CTO: esta versão não distribui o ffmpeg).
# Uso: fetch-ffmpeg.sh <linux|windows> <pasta de destino>
#
# Origem: BtbN/FFmpeg-Builds, build LGPL do fim do mês (mantido por 2 anos).
# Este link deixa de existir por volta de 11/2028.
set -euo pipefail

TAG=autobuild-2026-11-30-12-45
BASE=n8.1.3-1018-g945159fc5b

os=${1:?uso: fetch-ffmpeg.sh <linux|windows> <pasta>}
dest=${2:?uso: fetch-ffmpeg.sh <linux|windows> <pasta>}
case $os in
  linux)
    name="ffmpeg-$BASE-linux64-lgpl-8.1" file="$name.tar.xz" ext=""
    sha=254dbd9798cfd2248168239121a3385f06c6d41919051ebe11a5317c2ac2af5e ;;
  windows)
    name="ffmpeg-$BASE-win64-lgpl-8.1" file="$name.zip" ext=".exe"
    sha=a38f0e8a61686838186ac51e7b81afe3e23a5950b5e9346b38114689da8e02bc ;;
  *) echo "sistema desconhecido: $os" >&2; exit 2 ;;
esac

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
curl -sSfL --retry 3 -o "$tmp/$file" \
  "https://github.com/BtbN/FFmpeg-Builds/releases/download/$TAG/$file"
echo "$sha  $tmp/$file" | sha256sum -c -

files=("$name/bin/ffmpeg$ext" "$name/bin/ffprobe$ext")
if [ "$os" = linux ]; then
  tar -xJf "$tmp/$file" -C "$tmp" "${files[@]}"
else
  # O Git Bash do runner não tem unzip; o 7z está no PATH.
  7z x -y -o"$tmp" "$tmp/$file" "${files[@]}" >/dev/null
fi

mkdir -p "$dest"
cp "$tmp/$name/bin/ffmpeg$ext" "$tmp/$name/bin/ffprobe$ext" "$dest/"
