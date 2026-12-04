# ⚡ LLM Router Local (Rust Natif + `llama-server` Multi-Modèles)

Routeur LLM local ultra-léger conçu pour fonctionner sur **Linux ou macOS** avec une contrainte matérielle stricte (**VPS vCPU, 8 Go RAM, SSD 150 Go** ou laptop/PC équivalent), **100 % en inférence CPU locale** et **sans dépendance Python** (binaire natif Rust `std` + `llama.cpp`).

---

## 🏗️ Architecture & Budget Mémoire (8 Go RAM / 150 Go SSD)

Le système repose sur deux composants natifs :
1. **`llm-router`** (Binaire Rust compilé en release ~450 Ko, `< 5 Mo` de RAM résidente) :
   - Expose une API compatible OpenAI (`POST /v1/chat/completions`), un endpoint de routage explicite (`POST /v1/route`), une interface Web UI temps-réel (`GET /`) et une CLI complète (`route`, `chat`, `status`, `benchmark`).
   - Interroge le **Modèle de décision N0** (`LiquidAI/d1-Omni-2B` ou `d1-2B`) en une seule passe (`POST /v1/systemone`) pour classifier et calculer les probabilités calibrées sur **N1**, **N2** et **N3**.
2. **`llama-server`** (`llama.cpp` b9620+ / v0.8.0+) lancé en **mode routeur multi-modèles LRU** (`--models-preset config/models.ini --models-max 2`) :
   - Charge dynamiquement les modèles GGUF à la demande et décharge automatiquement le modèle le moins récemment utilisé (LRU) afin de ne **jamais dépasser les 8 Go de RAM**.

**Le test et la redirection fonctionnent bien via la page web, pour le reste 8 Go en CPU, faut pas etre exigent**

### Cartographie des Modèles (N0 → N1, N2, N3)

| Profil | Rôle & Critère de décision | Modèle GGUF sélectionné (Q4_K_M) | Disque (SSD) | RAM CPU Active |
| :--- | :--- | :--- | :--- | :--- |
| **N0** | **Modèle de décision en entrée** (Single-pass `/v1/systemone`) | `LiquidAI/d1-Omni-2B-GGUF` (+ `mmproj`) | ~1.5 Go | ~1.4 Go |
| **N1** | `"Coding agent tasks: writing or editing source code, shell commands, debugging, repository work, tool use, multi-step agent execution, and general technical reasoning."` | `Qwen2.5-Coder-3B-Instruct-Q4_K_M` | ~1.9 Go | ~2.1 Go (16K ctx) |
| **N2** | `"Audio, speech, transcription, voice input, audio analysis, or multimodal requests centered on sound."` | `LiquidAI/LFM3-Audio-2B-Q4_K_M` (+ `mmproj`) | ~1.6 Go | ~1.8 Go (8K ctx) |
| **N3** | `"Long-context analysis, research, document review, comparing sources, summarizing large material, and careful multi-source synthesis."` | `LiquidAI/LFM3-1.7B-Q4_K_M` (Architecture tri-hybride 256K) | ~1.1 Go | ~1.9 Go (32K ctx Q8_0) |

- **Total stockage SSD** : **~6.1 Go** sur 150 Go disponibles.
- **Total RAM max (`--models-max 2`, N0 + 1 expert actif + OS)** : **~4.5 Go / 8 Go RAM**.
- **Déchargement proactif pour très longs contextes** : Si une requête est routée vers **N3** et dépasse `24 000` caractères, `llm-router` envoie automatiquement `POST /models/unload` sur `n0-decision` pour libérer 1.4 Go de RAM supplémentaires avant la synthèse longue.

---

## 🚀 Démarrage Rapide

### 1. Compiler le binaire natif Rust
```bash
cargo build --release
```
Le binaire optimisé est généré dans `./target/release/llm-router`.

### 2. Télécharger les modèles GGUF (Optionnel pour tester le routage seul)
```bash
./scripts/download_models.sh
```

### 3. Lancer la pile complète (`llama-server` + `llm-router` + Web UI)
```bash
./scripts/start_all.sh
```
- **Interface Web UI interactive** : `http://127.0.0.1:8000`
- **API Routeur (OpenAI-compatible)** : `http://127.0.0.1:8000/v1/chat/completions`
- **API Décision N0 explicite** : `http://127.0.0.1:8000/v1/route`

---

## 💻 Utilisation en Ligne de Commande (CLI)

### Vérifier le benchmark des 3 profils (N1, N2, N3)
```bash
./target/release/llm-router benchmark
```

### Tester une décision de routage N0 (`route`)
```bash
# Routage vers N1 (Coding Agent)
./target/release/llm-router route "Write a Rust function and bash script to debug a Linux segfault"

# Routage vers N2 (Audio / Speech / Transcription)
./target/release/llm-router route --audio recording.wav "Transcribe this voice note and analyze the sound"

# Routage vers N3 (Long-Context Analysis & Multi-Source Synthesis)
./target/release/llm-router route "Compare these three 50-page research reports and summarize the key findings"
```

### Exécuter une requête complète (`chat`)
```bash
./target/release/llm-router chat "Write a shell command to find all large files in a git repo"
```

---

## 🔌 Exemples d'Appels API HTTP (`curl`)

### 1. Décision seule (`POST /v1/route`)
```bash
curl -X POST http://127.0.0.1:8000/v1/route \
  -H "Content-Type: application/json" \
  -d '{
    "prompt": "Compare and synthesize these three research documents into a structured executive summary."
  }'
```

### 2. Chat Completions compatible OpenAI (`POST /v1/chat/completions`)
En passant `"model": "auto"`, le routeur interroge d'abord **N0**, sélectionne automatiquement `n1-coding`, `n2-audio` ou `n3-longctx`, injecte les en-têtes HTTP `X-Routed-Profile`, `X-Routed-Model`, `X-Route-Confidence` et `X-Route-Latency-Ms`, puis transmet la requête au modèle expert :
```bash
curl -X POST http://127.0.0.1:8000/v1/chat/completions \
  -H "Content-Type: application/json" \
  -d '{
    "model": "auto",
    "messages": [
      {"role": "user", "content": "Write a Python script to parse nginx logs and debug 502 errors."}
    ]
  }'
```
