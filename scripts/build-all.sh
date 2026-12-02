#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROFILE="${1:-debug}"

echo "=== BigOS: build-all ($PROFILE) ==="
"$SCRIPT_DIR/build-bigos.sh" "$PROFILE"
echo "=== Build completo concluido com sucesso ==="
