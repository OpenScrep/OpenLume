#!/usr/bin/env bash
# Decide se há release e qual a versão. Não altera o repositório.
# Saída (stdout): release=, version=, date=. A lista de mudanças vai para $1.
set -euo pipefail
changes_file=${1:-changes.md}

emit() { printf 'release=%s\nversion=%s\ndate=%s\n' "$1" "$2" "$(date -u +%F)"; }

: > "$changes_file"
# Commit que já está em alguma release (reexecução ou execução atrasada).
if [ -n "$(git tag --contains HEAD --list 'v*')" ]; then
  emit false ""; exit 0
fi

git-cliff --unreleased --strip all --body '{% for commit in commits %}- {% if commit.breaking %}**Incompatível:** {% endif %}{{ commit.message | split(pat="\n") | first }}
{% endfor %}' | sed '/^# Changelog$/d; /^[[:space:]]*$/d' > "$changes_file"

if [ ! -s "$changes_file" ]; then
  emit false ""; exit 0
fi

version=$(git-cliff --unreleased --bumped-version)
version=${version#v}
# Trava: sair de 0.x é decisão humana, não automática.
if ! [[ $version =~ ^0\.[0-9]+\.[0-9]+$ ]]; then
  echo "Versão fora de 0.x ou inválida: $version" >&2; exit 1
fi
emit true "$version"
