#!/usr/bin/env bash
# Grava a versão em Cargo.toml e Cargo.lock (só no runner; nada é commitado).
set -euo pipefail
version=${1:?uso: set-version.sh X.Y.Z}
[[ $version =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "versão inválida: $version" >&2; exit 1; }

# Troca a primeira linha `version` depois de `name = "openlume"` (aceita CRLF).
for file in Cargo.toml Cargo.lock; do
  awk -v v="$version" '
    /^name = "openlume"\r?$/ { found = 1 }
    found && !done && /^version = / { sub(/"[^"]*"/, "\"" v "\""); done = 1 }
    { print }
    END { if (!done) exit 1 }
  ' "$file" > "$file.tmp" || { echo "openlume não encontrado em $file" >&2; exit 1; }
  mv "$file.tmp" "$file"
done
