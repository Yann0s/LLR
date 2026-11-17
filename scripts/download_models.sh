#!/usr/bin/env bash
set -euo pipefail

# ============================================================================
# Téléchargement et préparation des modèles GGUF (N0, N1, N2, N3)
# Réutilise par lien symbolique (zéro duplication disque) les modèles déjà
# présents sur le VPS s'ils existent, et télécharge les GGUF manquants.
# ============================================================================

MODELS_DIR="${1:-./models}"
mkdir -p "$MODELS_DIR"

echo "============================================================"
echo "📦 Préparation des modèles GGUF dans $MODELS_DIR"
echo "============================================================"

download_or_link() {
  local dest="$1"
  local url="$2"
  local fallback_existing="${3:-}"

  if [ -f "$dest" ] && [ -s "$dest" ]; then
    echo "✅ Déjà présent : $dest ($(du -h "$dest" | cut -f1))"
    return 0
  fi

  echo "⬇️  Téléchargement : $dest depuis $url ..."
  if curl -L --fail --progress-bar "$url" -o "$dest.part"; then
    mv "$dest.part" "$dest"
    echo "✅ Téléchargé : $dest ($(du -h "$dest" | cut -f1))"
    return 0
  else
    rm -f "$dest.part"
    if [ -n "$fallback_existing" ] && [ -f "$fallback_existing" ]; then
      echo "🔗 Utilisation du modèle local existant via symlink : $fallback_existing -> $dest"
      ln -sf "$fallback_existing" "$dest"
      return 0
    fi
    echo "⚠️  Impossible de télécharger $url"
    return 1
  fi
}

# 1. Modèle N0 : LiquidAI/d1-Omni-2B-GGUF (Décision single-pass /v1/systemone)
echo ""
echo "--- [N0] Modèle de Décision : LiquidAI/d1-Omni-2B-GGUF ---"
download_or_link \
  "$MODELS_DIR/d1-Omni-2B-Q8_0.gguf" \
  "https://huggingface.co/LiquidAI/d1-Omni-2B-GGUF/resolve/main/d1-Omni-2B-Q8_0.gguf" \
  "/home/test/LLMRouterMI/models/decision_model/LFM3-Omni-2B-Q4_0.gguf" || true

download_or_link \
  "$MODELS_DIR/mmproj-d1-Omni-2B-F16.gguf" \
  "https://huggingface.co/LiquidAI/d1-Omni-2B-GGUF/resolve/main/mmproj-d1-Omni-2B-F16.gguf" \
  "" || true

# 2. Modèle N1 : Qwen2.5-Coder-3B-Instruct-GGUF (Coding Agent & Technical Reasoning)
echo ""
echo "--- [N1] Modèle Coding Agent : Qwen2.5-Coder-3B-Instruct (Q4_K_M) ---"
download_or_link \
  "$MODELS_DIR/Qwen2.5-Coder-3B-Instruct-Q4_K_M.gguf" \
  "https://huggingface.co/Qwen/Qwen2.5-Coder-3B-Instruct-GGUF/resolve/main/qwen2.5-coder-3b-instruct-q4_k_m.gguf" \
  "/home/test/LLMRouterMI/models/code_model/deepseek-coder-6.7b-instruct.Q4_K_M.gguf" || true

# 3. Modèle N2 : LiquidAI/LFM3-Audio-2B-GGUF (Audio, Speech, Transcription)
echo ""
echo "--- [N2] Modèle Audio & Speech : LiquidAI/LFM3-Audio-2B (Q4_K_M) ---"
download_or_link \
  "$MODELS_DIR/LFM3-Audio-2B-Q4_K_M.gguf" \
  "https://huggingface.co/LiquidAI/LFM3-Audio-2B-GGUF/resolve/main/LFM3-Audio-2B-Q4_K_M.gguf" \
  "/home/test/LLMRouterMI/models/decision_model/LFM3-Omni-2B-Q4_0.gguf" || true

download_or_link \
  "$MODELS_DIR/mmproj-LFM3-Audio-2B-F16.gguf" \
  "https://huggingface.co/LiquidAI/LFM3-Audio-2B-GGUF/resolve/main/mmproj-LFM3-Audio-2B-F16.gguf" \
  "" || true

# 4. Modèle N3 : LiquidAI/LFM3-1.7B-GGUF (Long-Context 256K, Synthèse multi-sources)
echo ""
echo "--- [N3] Modèle Long-Context : LiquidAI/LFM3-1.7B (Q4_K_M) ---"
download_or_link \
  "$MODELS_DIR/LFM3-1.7B-Q4_K_M.gguf" \
  "https://huggingface.co/LiquidAI/LFM3-1.7B-GGUF/resolve/main/LFM3-1.7B-Q4_K_M.gguf" \
  "/home/test/LLMRouterMI/models/long_context_model/mistral-7b-instruct-v0.2.Q3_K_L.gguf" || true

echo ""
echo "📋 Contenu final de $MODELS_DIR :"
ls -lh "$MODELS_DIR"
