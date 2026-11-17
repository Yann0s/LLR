#!/usr/bin/env bash
set -euo pipefail

# ============================================================================
# Installation et compilation sur le VPS Ubuntu (x86_64) :
# /home/test/LLMRouterLocal-Antigravity/
# 1. Installation de Rust (cargo / rustc) si absent
# 2. Compilation du binaire natif `llm-router` (release)
# 3. Installation / récupération de `llama-server` (llama.cpp) si absent
# 4. Téléchargement des modèles GGUF Q4_K_M dans ./models
# ============================================================================

PROJECT_DIR="/home/test/LLMRouterLocal-Antigravity"
mkdir -p "$PROJECT_DIR"
cd "$PROJECT_DIR"

export PATH="$HOME/.cargo/bin:$HOME/.local/bin:/usr/local/bin:$PATH"

echo "============================================================"
echo "1. Vérification / Installation de la chaîne Rust (rustc/cargo)"
echo "============================================================"
if ! command -v cargo >/dev/null 2>&1; then
  echo "⬇️  Installation de Rust via rustup..."
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal
  source "$HOME/.cargo/env"
else
  echo "✅ Rust déjà installé : $(rustc --version)"
fi

echo ""
echo "============================================================"
echo "2. Compilation du routeur natif Rust (llm-router --release)"
echo "============================================================"
cargo build --release
echo "✅ Binaire compilé : $PROJECT_DIR/target/release/llm-router ($(du -h target/release/llm-router | cut -f1))"

echo ""
echo "============================================================"
echo "3. Vérification / Installation de llama-server (llama.cpp)"
echo "============================================================"
if command -v llama-server >/dev/null 2>&1; then
  echo "✅ llama-server déjà présent dans le PATH : $(command -v llama-server)"
elif [ -x "$PROJECT_DIR/bin/llama-server" ]; then
  echo "✅ llama-server déjà présent dans $PROJECT_DIR/bin/llama-server"
  export PATH="$PROJECT_DIR/bin:$PATH"
else
  mkdir -p "$PROJECT_DIR/bin"
  echo "⬇️  Récupération de la dernière release Ubuntu x64 de llama.cpp..."
  RELEASE_URL=$(curl -s https://api.github.com/repos/ggml-org/llama.cpp/releases/latest \
    | grep "browser_download_url" \
    | grep -E "bin-ubuntu-x64\.(zip|tar\.gz)" \
    | head -n 1 \
    | cut -d '"' -f 4 || true)

  if [ -n "$RELEASE_URL" ]; then
    echo "   Archive trouvée : $RELEASE_URL"
    TMP_ARCHIVE="/tmp/llama-cpp-ubuntu-x64.archive"
    curl -L --fail --progress-bar "$RELEASE_URL" -o "$TMP_ARCHIVE"
    if [[ "$RELEASE_URL" == *.tar.gz ]]; then
      tar -xzf "$TMP_ARCHIVE" -C "$PROJECT_DIR/bin" --strip-components=1 || tar -xzf "$TMP_ARCHIVE" -C "$PROJECT_DIR/bin"
    else
      unzip -o "$TMP_ARCHIVE" -d "$PROJECT_DIR/bin"
    fi
    rm -f "$TMP_ARCHIVE"
    # Si les binaires sont dans un sous-dossier build/bin, les remonter
    find "$PROJECT_DIR/bin" -type f -name "llama-server" -exec cp -f {} "$PROJECT_DIR/bin/llama-server" \; 2>/dev/null || true
    find "$PROJECT_DIR/bin" -type f -name "*.so*" -exec cp -f {} "$PROJECT_DIR/bin/" \; 2>/dev/null || true
    chmod +x "$PROJECT_DIR/bin/llama-server" || true
  else
    echo "⚙️  Compilation de llama-server depuis les sources (CPU optimisé AVX2)..."
    git clone --depth 1 https://github.com/ggml-org/llama.cpp.git /tmp/llama-cpp-src
    cmake -S /tmp/llama-cpp-src -B /tmp/llama-cpp-build -DCMAKE_BUILD_TYPE=Release -DGGML_NATIVE=ON -DLLAMA_BUILD_SERVER=ON
    cmake --build /tmp/llama-cpp-build --target llama-server -j "$(nproc)"
    cp /tmp/llama-cpp-build/bin/llama-server "$PROJECT_DIR/bin/"
    cp /tmp/llama-cpp-build/bin/*.so* "$PROJECT_DIR/bin/" 2>/dev/null || true
    rm -rf /tmp/llama-cpp-src /tmp/llama-cpp-build
  fi
  echo "✅ llama-server installé dans $PROJECT_DIR/bin/llama-server"
fi

echo ""
echo "============================================================"
echo "4. Téléchargement des modèles GGUF Q4_K_M dans ./models"
echo "============================================================"
chmod +x ./scripts/download_models.sh ./scripts/start_all.sh ./scripts/test_e2e.sh
./scripts/download_models.sh "$PROJECT_DIR/models"

# Ajuster config/models.ini si les fichiers mmproj optionnels ne sont pas présents
if [ ! -f "$PROJECT_DIR/models/mmproj-d1-Omni-2B-F16.gguf" ]; then
  sed -i.bak 's/^mmproj = \.\/models\/mmproj-d1-Omni-2B-F16\.gguf/# mmproj = .\/models\/mmproj-d1-Omni-2B-F16.gguf/' "$PROJECT_DIR/config/models.ini"
fi
if [ ! -f "$PROJECT_DIR/models/mmproj-LFM3-Audio-2B-F16.gguf" ]; then
  sed -i.bak 's/^mmproj = \.\/models\/mmproj-LFM3-Audio-2B-F16\.gguf/# mmproj = .\/models\/mmproj-LFM3-Audio-2B-F16.gguf/' "$PROJECT_DIR/config/models.ini"
fi

echo ""
echo "============================================================"
echo "5. Exécution du benchmark de validation N0 -> N1, N2, N3"
echo "============================================================"
./target/release/llm-router benchmark

echo ""
echo "✅ Déploiement terminé avec succès dans $PROJECT_DIR !"
echo "Pour démarrer la pile complète (llama-server + llm-router) :"
echo "  cd $PROJECT_DIR && PATH=\"$PROJECT_DIR/bin:\$PATH\" LD_LIBRARY_PATH=\"$PROJECT_DIR/bin:\${LD_LIBRARY_PATH:-}\" ./scripts/start_all.sh"
