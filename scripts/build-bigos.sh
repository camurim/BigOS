#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
PROFILE="${1:-debug}"

cd "$ROOT_DIR"

case "$PROFILE" in
  debug)
    echo "[bigos] Compilando em modo debug..."
    cargo build
    echo "[bigos] Binario gerado em: target/debug/bigos"
    ;;
  release)
    echo "[bigos] Compilando em modo release..."
    cargo build --release
    echo "[bigos] Binario gerado em: target/release/bigos"
    ;;
  *)
    echo "Uso: $0 [debug|release]" >&2
    exit 1
    ;;
esac
