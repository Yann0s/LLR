pub const INDEX_HTML: &str = r##"<!DOCTYPE html>
<html lang="fr">
<head>
  <meta charset="UTF-8">
  <meta name="viewport" content="width=device-width, initial-scale=1.0">
  <!-- MANDATORY: Declare support for both light and dark themes -->
  <meta name="color-scheme" content="light dark">
  <title>LLM Router Local — N0 Decision Engine (8GB RAM CPU)</title>
  <style>
    :root {
      /* MANDATORY: Automatically adapt native UI to user system preferences */
      color-scheme: light dark;

      /* Light/Dark palette tokens with mandatory fallback + light-dark() */
      --bg-canvas-light: #f4f6fb;
      --bg-canvas-dark: #0b0f19;
      --bg-surface-light: #ffffff;
      --bg-surface-dark: #131b2e;
      --bg-elevated-light: #eef2f9;
      --bg-elevated-dark: #1b253d;
      --text-primary-light: #0f172a;
      --text-primary-dark: #f1f5f9;
      --text-muted-light: #475569;
      --text-muted-dark: #94a3b8;
      --border-light: #cbd5e1;
      --border-dark: #2dd4bf33;

      --brand-light: #2563eb;
      --brand-dark: #38bdf8;
      --n1-color-light: #0284c7;
      --n1-color-dark: #38bdf8;
      --n2-color-light: #7c3aed;
      --n2-color-dark: #c084fc;
      --n3-color-light: #059669;
      --n3-color-dark: #34d399;

      --bg-canvas: var(--bg-canvas-light);
      --bg-surface: var(--bg-surface-light);
      --bg-elevated: var(--bg-elevated-light);
      --text-primary: var(--text-primary-light);
      --text-muted: var(--text-muted-light);
      --border-color: var(--border-light);
      --brand-accent: var(--brand-light);
      --n1-color: var(--n1-color-light);
      --n2-color: var(--n2-color-light);
      --n3-color: var(--n3-color-light);

      --scrollbar-track: #e2e8f0;
      --scrollbar-thumb: #64748b;

      @media (prefers-color-scheme: dark) {
        --bg-canvas: var(--bg-canvas-dark);
        --bg-surface: var(--bg-surface-dark);
        --bg-elevated: var(--bg-elevated-dark);
        --text-primary: var(--text-primary-dark);
        --text-muted: var(--text-muted-dark);
        --border-color: #334155;
        --brand-accent: var(--brand-dark);
        --n1-color: var(--n1-color-dark);
        --n2-color: var(--n2-color-dark);
        --n3-color: var(--n3-color-dark);
        --scrollbar-track: #0f172a;
        --scrollbar-thumb: #475569;
      }

      @supports (color: light-dark(white, black)) {
        --bg-canvas: light-dark(var(--bg-canvas-light), var(--bg-canvas-dark));
        --bg-surface: light-dark(var(--bg-surface-light), var(--bg-surface-dark));
        --bg-elevated: light-dark(var(--bg-elevated-light), var(--bg-elevated-dark));
        --text-primary: light-dark(var(--text-primary-light), var(--text-primary-dark));
        --text-muted: light-dark(var(--text-muted-light), var(--text-muted-dark));
        --border-color: light-dark(#cbd5e1, #334155);
        --brand-accent: light-dark(var(--brand-light), var(--brand-dark));
        --n1-color: light-dark(var(--n1-color-light), var(--n1-color-dark));
        --n2-color: light-dark(var(--n2-color-light), var(--n2-color-dark));
        --n3-color: light-dark(var(--n3-color-light), var(--n3-color-dark));
        --scrollbar-track: light-dark(#e2e8f0, #0f172a);
        --scrollbar-thumb: light-dark(#64748b, #475569);
      }

      accent-color: var(--brand-accent);
      scrollbar-width: thin;
      scrollbar-color: var(--scrollbar-thumb) var(--scrollbar-track);
    }

    @media (forced-colors: active) {
      :root {
        --border-color: CanvasText;
      }
    }

    * {
      box-sizing: border-box;
      margin: 0;
      padding: 0;
    }

    body {
      font-family: -apple-system, BlinkMacSystemFont, "Segoe UI", Roboto, Inter, sans-serif;
      background-color: var(--bg-canvas);
      color: var(--text-primary);
      line-height: 1.5;
      padding: 1.5rem;
      max-width: 1280px;
      margin: 0 auto;
    }

    header {
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: center;
      gap: 1rem;
      padding-bottom: 1.25rem;
      margin-bottom: 1.5rem;
      border-bottom: 1px solid var(--border-color);
    }

    .title-group h1 {
      font-size: 1.5rem;
      font-weight: 700;
      letter-spacing: -0.02em;
      display: flex;
      align-items: center;
      gap: 0.6rem;
    }

    .title-group p {
      color: var(--text-muted);
      font-size: 0.9rem;
      margin-top: 0.25rem;
    }

    .badge-hw {
      font-size: 0.78rem;
      font-weight: 600;
      padding: 0.35rem 0.75rem;
      border-radius: 999px;
      background-color: var(--bg-elevated);
      border: 1px solid var(--border-color);
      display: inline-flex;
      align-items: center;
      gap: 0.4rem;
    }

    .grid-models {
      display: grid;
      grid-template-columns: repeat(auto-fit, minmax(265px, 1fr));
      gap: 1rem;
      margin-bottom: 1.5rem;
    }

    .model-card {
      background-color: var(--bg-surface);
      border: 1.5px solid var(--border-color);
      border-radius: 0.75rem;
      padding: 1rem 1.15rem;
      transition: transform 0.15s ease, border-color 0.15s ease;
    }

    .model-card.active-route {
      border-width: 2px;
      border-color: var(--brand-accent);
      transform: translateY(-2px);
    }

    .model-card-header {
      display: flex;
      justify-content: space-between;
      align-items: center;
      margin-bottom: 0.5rem;
    }

    .model-tag {
      font-weight: 700;
      font-size: 0.85rem;
      padding: 0.2rem 0.55rem;
      border-radius: 0.375rem;
      background-color: var(--bg-elevated);
      border: 1px solid var(--border-color);
    }

    .model-name {
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      font-size: 0.82rem;
      font-weight: 600;
      color: var(--brand-accent);
    }

    .model-desc {
      font-size: 0.82rem;
      color: var(--text-muted);
    }

    .workspace-grid {
      display: grid;
      grid-template-columns: 1.15fr 0.85fr;
      gap: 1.25rem;
    }

    @media (max-width: 900px) {
      .workspace-grid {
        grid-template-columns: 1fr;
      }
    }

    .panel {
      background-color: var(--bg-surface);
      border: 1px solid var(--border-color);
      border-radius: 0.75rem;
      padding: 1.25rem;
    }

    .panel h2 {
      font-size: 1.05rem;
      margin-bottom: 0.85rem;
      display: flex;
      align-items: center;
      justify-content: space-between;
    }

    .preset-bar {
      display: flex;
      flex-wrap: wrap;
      gap: 0.5rem;
      margin-bottom: 0.9rem;
    }

    button {
      cursor: pointer;
      font-family: inherit;
      font-size: 0.84rem;
      font-weight: 600;
      padding: 0.5rem 0.9rem;
      border-radius: 0.5rem;
      border: 1px solid var(--border-color);
      background-color: var(--bg-elevated);
      color: var(--text-primary);
      transition: opacity 0.15s ease;
    }

    button:hover {
      opacity: 0.9;
    }

    button.primary {
      background-color: var(--brand-accent);
      color: #0b0f19;
      border-color: transparent;
      font-weight: 700;
    }

    textarea {
      width: 100%;
      min-height: 125px;
      padding: 0.75rem;
      border-radius: 0.5rem;
      border: 1.5px solid var(--border-color);
      background-color: var(--bg-canvas);
      color: var(--text-primary);
      font-family: inherit;
      font-size: 0.92rem;
      resize: vertical;
      margin-bottom: 0.85rem;
    }

    .controls-row {
      display: flex;
      flex-wrap: wrap;
      justify-content: space-between;
      align-items: center;
      gap: 0.75rem;
      margin-bottom: 1rem;
    }

    .checkbox-label {
      display: inline-flex;
      align-items: center;
      gap: 0.45rem;
      font-size: 0.85rem;
      cursor: pointer;
    }

    .prob-row {
      margin-bottom: 0.75rem;
    }

    .prob-header {
      display: flex;
      justify-content: space-between;
      font-size: 0.84rem;
      font-weight: 600;
      margin-bottom: 0.25rem;
    }

    .prob-bar-bg {
      width: 100%;
      height: 10px;
      background-color: var(--bg-elevated);
      border-radius: 999px;
      overflow: hidden;
      border: 1px solid var(--border-color);
    }

    .prob-bar-fill {
      height: 100%;
      width: 0%;
      transition: width 0.25s ease;
    }

    .fill-n1 { background-color: var(--n1-color); }
    .fill-n2 { background-color: var(--n2-color); }
    .fill-n3 { background-color: var(--n3-color); }

    pre, code {
      color-scheme: dark;
      accent-color: var(--brand-accent);
      font-family: ui-monospace, SFMono-Regular, Menlo, Monaco, Consolas, monospace;
      font-size: 0.82rem;
    }

    pre.response-box {
      background-color: #0d1322;
      color: #e2e8f0;
      padding: 0.9rem;
      border-radius: 0.5rem;
      border: 1px solid var(--border-color);
      overflow-x: auto;
      white-space: pre-wrap;
      word-break: break-word;
      max-height: 280px;
      overflow-y: auto;
      scrollbar-gutter: stable;
    }

    .meta-pills {
      display: flex;
      flex-wrap: wrap;
      gap: 0.5rem;
      margin-bottom: 1rem;
    }

    .meta-pill {
      font-size: 0.78rem;
      padding: 0.25rem 0.6rem;
      border-radius: 0.375rem;
      background-color: var(--bg-elevated);
      border: 1px solid var(--border-color);
    }
  </style>
</head>
<body>
  <header>
    <div class="title-group">
      <h1>⚡ LLM Router Local <span class="badge-hw">Rust Natif • CPU 8 Go RAM • llama-server LRU</span></h1>
      <p>Routage intelligent en une passe via <strong>N0 (LiquidAI d1-Omni-2B / d1-2B)</strong> vers les experts locaux <strong>N1 (Coding)</strong>, <strong>N2 (Audio)</strong> et <strong>N3 (Long-Context)</strong>.</p>
    </div>
    <div class="badge-hw" id="serverStatus">🟢 Routeur Actif</div>
  </header>

  <section class="grid-models" aria-label="Architecture des modèles">
    <div class="model-card" id="card-N0">
      <div class="model-card-header">
        <span class="model-tag">🧭 Modèle N0 (Entrée)</span>
        <span class="model-name">LiquidAI/d1-Omni-2B</span>
      </div>
      <p class="model-desc">Modèle de décision single-pass (<code>/v1/systemone</code>). Évalue l'état multimodal (texte, code, audio) et calcule les probabilités calibrées en quelques millisecondes.</p>
    </div>
    <div class="model-card" id="card-N1">
      <div class="model-card-header">
        <span class="model-tag">💻 Modèle N1 (Code & Agent)</span>
        <span class="model-name">Qwen2.5-Coder-3B-Q4_K_M</span>
      </div>
      <p class="model-desc">Coding agent tasks: writing or editing source code, shell commands, debugging, repository work, tool use, multi-step agent execution, and general technical reasoning.</p>
    </div>
    <div class="model-card" id="card-N2">
      <div class="model-card-header">
        <span class="model-tag">🎙️ Modèle N2 (Audio & Voix)</span>
        <span class="model-name">LiquidAI/LFM3-Audio-2B</span>
      </div>
      <p class="model-desc">Audio, speech, transcription, voice input, audio analysis, or multimodal requests centered on sound.</p>
    </div>
    <div class="model-card" id="card-N3">
      <div class="model-card-header">
        <span class="model-tag">📚 Modèle N3 (Long-Context)</span>
        <span class="model-name">LiquidAI/LFM3-1.7B (256K)</span>
      </div>
      <p class="model-desc">Long-context analysis, research, document review, comparing sources, summarizing large material, and careful multi-source synthesis.</p>
    </div>
  </section>

  <main class="workspace-grid">
    <section class="panel">
      <h2>
        <span>🧪 Console de Test & Simulation de Requête</span>
        <span style="font-size: 0.78rem; color: var(--text-muted);">Compatible OpenAI <code>/v1/chat/completions</code></span>
      </h2>

      <div class="preset-bar">
        <button type="button" onclick="loadExample('N1')">Exemple N1 (Code / Debug Rust & Shell)</button>
        <button type="button" onclick="loadExample('N2')">Exemple N2 (Transcription & Audio WAV)</button>
        <button type="button" onclick="loadExample('N3')">Exemple N3 (Synthèse Multi-Sources Longue)</button>
      </div>

      <textarea id="promptInput" placeholder="Saisissez votre requête ici..."></textarea>

      <div class="controls-row">
        <label class="checkbox-label">
          <input type="checkbox" id="audioToggle">
          <span>🎙️ Joindre un flux audio WAV (<code>input_audio</code> / <code>files</code>)</span>
        </label>
        <div style="display: flex; gap: 0.5rem;">
          <button type="button" onclick="runRouteOnly()">🔍 Tester Décision N0 (/v1/route)</button>
          <button type="button" class="primary" onclick="runChatCompletion()">🚀 Exécuter via Routeur (/v1/chat/completions)</button>
        </div>
      </div>

      <h2 style="margin-top: 1.25rem;">💬 Réponse du Modèle Expert Sélectionné</h2>
      <pre class="response-box" id="chatOutput">Sélectionnez un exemple ou écrivez une requête pour observer le routage N0 → N1 / N2 / N3.</pre>
    </section>

    <section class="panel">
      <h2>📊 Décision Temps-Réel du Modèle N0</h2>
      <div class="meta-pills">
        <span class="meta-pill" id="pillWinner">Cible : —</span>
        <span class="meta-pill" id="pillModel">Modèle : —</span>
        <span class="meta-pill" id="pillConf">Confiance : —</span>
        <span class="meta-pill" id="pillLatency">Latence N0 : —</span>
      </div>

      <div class="prob-row">
        <div class="prob-header">
          <span>💻 N1 — Coding Agent & Technical Reasoning</span>
          <span id="probTextN1">0.0%</span>
        </div>
        <div class="prob-bar-bg"><div class="prob-bar-fill fill-n1" id="barN1"></div></div>
      </div>

      <div class="prob-row">
        <div class="prob-header">
          <span>🎙️ N2 — Audio, Speech & Sound Multimodal</span>
          <span id="probTextN2">0.0%</span>
        </div>
        <div class="prob-bar-bg"><div class="prob-bar-fill fill-n2" id="barN2"></div></div>
      </div>

      <div class="prob-row">
        <div class="prob-header">
          <span>📚 N3 — Long-Context Research & Document Synthesis</span>
          <span id="probTextN3">0.0%</span>
        </div>
        <div class="prob-bar-bg"><div class="prob-bar-fill fill-n3" id="barN3"></div></div>
      </div>

      <h2 style="margin-top: 1.25rem;">🔍 Payload JSON de Décision (<code>/v1/systemone</code>)</h2>
      <pre class="response-box" id="decisionJsonOutput">{}</pre>
    </section>
  </main>

  <script>
    const EXAMPLES = {
      N1: {
        text: "Write a bash script and a Rust function to debug a memory leak in a Linux systemd service, parse the stacktrace with regex, and commit the fix to the git repository.",
        audio: false
      },
      N2: {
        text: "Perform speech-to-text transcription on this voice recording, identify the speaker's tone, and analyze the background audio noise.",
        audio: true
      },
      N3: {
        text: "Compare and synthesize the following three architectural research reports and financial audit documents. Summarize the key findings across all sources, review contractual risks, and provide a careful multi-source synthesis of the 45-page material.",
        audio: false
      }
    };

    function loadExample(profile) {
      const ex = EXAMPLES[profile];
      document.getElementById('promptInput').value = ex.text;
      document.getElementById('audioToggle').checked = ex.audio;
      runRouteOnly();
    }

    function updateDecisionUI(d) {
      if (!d) return;
      document.getElementById('pillWinner').textContent = '✅ Profil : ' + d.profile;
      document.getElementById('pillModel').textContent = '🎯 Preset : ' + d.target_model;
      document.getElementById('pillConf').textContent = '🎯 Confiance : ' + ((d.confidence || 0) * 100).toFixed(1) + '%';
      document.getElementById('pillLatency').textContent = '⚡ Latence : ' + (d.latency_ms || 0).toFixed(2) + ' ms';

      const probs = d.probabilities || {};
      const p1 = (probs.N1 || 0) * 100;
      const p2 = (probs.N2 || 0) * 100;
      const p3 = (probs.N3 || 0) * 100;

      document.getElementById('probTextN1').textContent = p1.toFixed(1) + '%';
      document.getElementById('probTextN2').textContent = p2.toFixed(1) + '%';
      document.getElementById('probTextN3').textContent = p3.toFixed(1) + '%';

      document.getElementById('barN1').style.width = p1 + '%';
      document.getElementById('barN2').style.width = p2 + '%';
      document.getElementById('barN3').style.width = p3 + '%';

      ['N1', 'N2', 'N3'].forEach(id => {
        const el = document.getElementById('card-' + id);
        if (d.profile === id) {
          el.classList.add('active-route');
        } else {
          el.classList.remove('active-route');
        }
      });

      document.getElementById('decisionJsonOutput').textContent = JSON.stringify(d, null, 2);
    }

    async function runRouteOnly() {
      const prompt = document.getElementById('promptInput').value.trim();
      const hasAudio = document.getElementById('audioToggle').checked;
      const payload = {
        prompt: prompt,
        files: hasAudio ? ["data:audio/wav;base64,UklGRiQAAABXQVZFZm10IBAAAAABAAEARKwAAIhYAQACABAAZGF0YQAAAAA="] : []
      };
      try {
        const res = await fetch('/v1/route', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload)
        });
        const data = await res.json();
        updateDecisionUI(data.decision);
      } catch (err) {
        document.getElementById('decisionJsonOutput').textContent = 'Erreur: ' + err;
      }
    }

    async function runChatCompletion() {
      const prompt = document.getElementById('promptInput').value.trim();
      const hasAudio = document.getElementById('audioToggle').checked;
      document.getElementById('chatOutput').textContent = '⏳ Analyse N0 et routage vers le modèle expert en cours...';

      let content = prompt;
      if (hasAudio) {
        content = [
          { type: "text", text: prompt },
          { type: "input_audio", input_audio: { data: "UklGRiQAAABXQVZFZm10IBAAAAABAAEARKwAAIhYAQACABAAZGF0YQAAAAA=", format: "wav" } }
        ];
      }

      const payload = {
        model: "auto",
        messages: [{ role: "user", content: content }]
      };

      try {
        const res = await fetch('/v1/chat/completions', {
          method: 'POST',
          headers: { 'Content-Type': 'application/json' },
          body: JSON.stringify(payload)
        });
        const data = await res.json();
        if (data.x_router_decision) {
          updateDecisionUI(data.x_router_decision);
        }
        const msg = data.choices && data.choices[0] && data.choices[0].message
          ? data.choices[0].message.content
          : JSON.stringify(data, null, 2);
        document.getElementById('chatOutput').textContent = msg;
      } catch (err) {
        document.getElementById('chatOutput').textContent = 'Erreur: ' + err;
      }
    }

    // Load default example on start
    loadExample('N1');
  </script>
</body>
</html>
"##;
