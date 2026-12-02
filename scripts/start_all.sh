#!/usr/bin/env bash
set -euo pipefail

# ============================================================================
# Démarrage de la pile complète :
# 1. llama-server en mode Routeur Multi-Modèles LRU (--models-preset config/models.ini)
# 2. llm-router (Binaire natif Rust) sur le port 8000
# ============================================================================

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

export PATH="$ROOT_DIR/bin:$HOME/.cargo/bin:/opt/homebrew/bin:/usr/local/bin:$PATH"
export LD_LIBRARY_PATH="$ROOT_DIR/bin:${LD_LIBRARY_PATH:-}"
export DYLD_LIBRARY_PATH="$ROOT_DIR/bin:${DYLD_LIBRARY_PATH:-}"

BACKEND_PORT="${BACKEND_PORT:-8082}"
ROUTER_PORT="${ROUTER_PORT:-8081}"
MODELS_MAX="${MODELS_MAX:-2}"

# Compiler le binaire Rust en mode release s'il n'existe pas encore
if [ ! -f "./target/release/llm-router" ]; then
  echo "⚙️  Compilation du binaire natif Rust (llm-router)..."
  cargo build --release
fi

cleanup() {
  echo ""
  echo "🛑 Arrêt des services..."
  if [ -n "${LLAMA_PID:-}" ] && kill -0 "$LLAMA_PID" 2>/dev/null; then
    kill "$LLAMA_PID" || true
  fi
}
trap cleanup EXIT INT TERM

if command -v llama-server >/dev/null 2>&1 && [ -d "./models" ] && [ -n "$(ls -A ./models/*.gguf 2>/dev/null || true)" ]; then
  echo "🚀 Démarrage de llama-server (mode routeur LRU, models-max=$MODELS_MAX) sur le port $BACKEND_PORT..."
  llama-server \
    --host 127.0.0.1 \
    --port "$BACKEND_PORT" \
    --models-preset ./config/models.ini \
    --models-max "$MODELS_MAX" &
  LLAMA_PID=$!
  sleep 2
else
  echo "ℹ️  Aucun fichier .gguf trouvé dans ./models (ou llama-server absent)."
  echo "   Le démon Rust llm-router démarre en mode autonome (routage N0 calibré actif)."
  echo "   Exécutez ./scripts/download_models.sh pour télécharger les modèles GGUF."
fi

echo "🚀 Démarrage de llm-router sur http://0.0.0.0:$ROUTER_PORT ..."
./target/release/llm-router -c ./config/router.conf serve --port "$ROUTER_PORT"
