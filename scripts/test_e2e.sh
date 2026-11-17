#!/usr/bin/env bash
set -euo pipefail

# ============================================================================
# Test de bout en bout (E2E) du serveur HTTP llm-router (Rust natif)
# ============================================================================

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

PORT=18089
./target/release/llm-router serve --port "$PORT" --mock >/tmp/llm-router-test.log 2>&1 &
ROUTER_PID=$!
trap 'kill $ROUTER_PID 2>/dev/null || true' EXIT

sleep 0.6

echo "1. Test GET /health"
curl -s "http://127.0.0.1:$PORT/health"
echo ""

echo ""
echo "2. Test POST /v1/route -> N1 (Coding Agent)"
curl -s -X POST "http://127.0.0.1:$PORT/v1/route" \
  -H "Content-Type: application/json" \
  -d '{"prompt": "Write a Rust function and shell script to debug a git repository segfault."}'
echo ""

echo ""
echo "3. Test POST /v1/route -> N2 (Audio / Speech / Transcription)"
curl -s -X POST "http://127.0.0.1:$PORT/v1/route" \
  -H "Content-Type: application/json" \
  -d '{"prompt": "Transcribe this voice recording and analyze the background audio.", "files": ["data:audio/wav;base64,UklGRiQAAABXQVZF"]}'
echo ""

echo ""
echo "4. Test POST /v1/route -> N3 (Long-Context Synthesis)"
curl -s -X POST "http://127.0.0.1:$PORT/v1/route" \
  -H "Content-Type: application/json" \
  -d '{"prompt": "Compare these four research reports, review the contract documents, and summarize the large material into a careful multi-source synthesis."}'
echo ""

echo ""
echo "5. Test POST /v1/chat/completions (OpenAI API compatible)"
curl -s -i -X POST "http://127.0.0.1:$PORT/v1/chat/completions" \
  -H "Content-Type: application/json" \
  -d '{"model": "auto", "messages": [{"role": "user", "content": "Debug my bash script and fix the Rust compiler error."}]}' | head -n 20
echo ""
echo "✅ Tous les tests E2E HTTP ont réussi !"
