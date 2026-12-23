#!/usr/bin/env bash
# Gera AVISOS-DE-TERCEIROS.txt a partir do Cargo.lock (precisa do cargo-about).
set -euo pipefail
cd "$(dirname "$0")/.."
# --offline: sem consulta externa; o resultado depende só do código baixado.
cargo fetch --locked
cargo about generate --offline --locked --fail -c about.toml -o AVISOS-DE-TERCEIROS.txt about.hbs
