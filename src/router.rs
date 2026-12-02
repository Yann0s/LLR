use crate::config::RouterConfig;
use crate::http::{http_request_backend, stream_proxy_backend};
use crate::json::JsonVal;
use std::collections::BTreeMap;
use std::net::TcpStream;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};

pub const DESC_N1: &str = "Coding agent tasks: writing or editing source code, shell commands, debugging, repository work, tool use, multi-step agent execution, and general technical reasoning.";
pub const DESC_N2: &str = "Audio, speech, transcription, voice input, audio analysis, or multimodal requests centered on sound.";
pub const DESC_N3: &str = "Long-context analysis, research, document review, comparing sources, summarizing large material, and careful multi-source synthesis.";

#[derive(Clone, Debug)]
pub struct RouteDecision {
    pub profile: String,       // "N1", "N2", or "N3"
    pub target_model: String,  // e.g., "n1-coding", "n2-audio", "n3-longctx"
    pub description: String,
    pub confidence: f64,
    pub probabilities: BTreeMap<String, f64>,
    pub decision_source: String, // "d1-omni-2b (/v1/systemone)" or "d1-heuristic-hybrid"
    pub latency_ms: f64,
    pub has_audio: bool,
    pub state_chars: usize,
    pub n0_unloaded_for_ram: bool,
}

impl RouteDecision {
    pub fn to_json(&self) -> JsonVal {
        let mut obj = JsonVal::obj();
        obj.insert("profile", JsonVal::Str(self.profile.clone()));
        obj.insert("target_model", JsonVal::Str(self.target_model.clone()));
        obj.insert("description", JsonVal::Str(self.description.clone()));
        obj.insert(
            "confidence",
            JsonVal::Num((self.confidence * 1000.0).round() / 1000.0),
        );
        let mut probs = JsonVal::obj();
        for (k, v) in &self.probabilities {
            probs.insert(k, JsonVal::Num((*v * 1000.0).round() / 1000.0));
        }
        obj.insert("probabilities", probs);
        obj.insert(
            "decision_source",
            JsonVal::Str(self.decision_source.clone()),
        );
        obj.insert(
            "latency_ms",
            JsonVal::Num((self.latency_ms * 100.0).round() / 100.0),
        );
        obj.insert("has_audio", JsonVal::Bool(self.has_audio));
        obj.insert("state_chars", JsonVal::Num(self.state_chars as f64));
        obj.insert(
            "n0_unloaded_for_ram",
            JsonVal::Bool(self.n0_unloaded_for_ram),
        );
        obj
    }
}

#[derive(Clone, Debug)]
pub struct RouteHistoryEntry {
    pub timestamp: u64,
    pub preview: String,
    pub decision: RouteDecision,
}

impl RouteHistoryEntry {
    pub fn to_json(&self) -> JsonVal {
        let mut o = JsonVal::obj();
        o.insert("timestamp", JsonVal::Num(self.timestamp as f64));
        o.insert("preview", JsonVal::Str(self.preview.clone()));
        o.insert("decision", self.decision.to_json());
        o
    }
}

#[derive(Default)]
pub struct RouterStats {
    pub total_requests: u64,
    pub n1_count: u64,
    pub n2_count: u64,
    pub n3_count: u64,
    pub history: Vec<RouteHistoryEntry>,
}

pub struct RouterEngine {
    pub config: RouterConfig,
    pub stats: Arc<Mutex<RouterStats>>,
}

impl RouterEngine {
    pub fn new(config: RouterConfig) -> Self {
        Self {
            config,
            stats: Arc::new(Mutex::new(RouterStats::default())),
        }
    }

    /// Build the `/v1/systemone` payload for LiquidAI `d1-Omni-2B` / `d1-2B`.
    pub fn build_systemone_payload(&self, state: &str, files: &[String]) -> JsonVal {
        let mut root = JsonVal::obj();
        root.insert("model", JsonVal::Str(self.config.model_n0.clone()));
        root.insert("state", JsonVal::Str(state.to_string()));

        if !files.is_empty() {
            let mut arr = JsonVal::arr();
            for f in files {
                arr.push(JsonVal::Str(f.clone()));
            }
            root.insert("files", arr);
        }

        let mut criteria = JsonVal::obj();
        criteria.insert("N1", JsonVal::Str(DESC_N1.to_string()));
        criteria.insert("N2", JsonVal::Str(DESC_N2.to_string()));
        criteria.insert("N3", JsonVal::Str(DESC_N3.to_string()));

        let mut route_q = JsonVal::obj();
        route_q.insert("type", JsonVal::Str("choice".to_string()));
        route_q.insert(
            "instructions",
            JsonVal::Str(
                "Select the best specialized model profile (N1, N2, or N3) to handle this request."
                    .to_string(),
            ),
        );
        route_q.insert("criteria", criteria);

        let mut questions = JsonVal::obj();
        questions.insert("target_route", route_q);

        root.insert("questions", questions);
        root
    }

    /// Extract user prompt text and any audio/media data URIs from either `/v1/route` or `/v1/chat/completions` JSON.
    pub fn extract_state_and_files(req_json: &JsonVal) -> (String, Vec<String>, bool) {
        let mut texts = Vec::new();
        let mut files = Vec::new();
        let mut has_audio = false;

        // Direct fields in `/v1/route`
        if let Some(s) = req_json.get_str("prompt").or_else(|| req_json.get_str("state")) {
            texts.push(s.to_string());
        }
        if let Some(f_arr) = req_json.get("files").and_then(|v| v.as_arr()) {
            for item in f_arr {
                if let Some(s) = item.as_str() {
                    if s.contains("audio") || s.ends_with(".wav") || s.ends_with(".mp3") || s.ends_with(".ogg") {
                        has_audio = true;
                    }
                    files.push(s.to_string());
                }
            }
        }
        if let Some(audio_str) = req_json.get_str("audio") {
            has_audio = true;
            files.push(audio_str.to_string());
        }

        // OpenAI `/v1/chat/completions` & Anthropic `/v1/messages` messages array.
        // Skip bulky `system` prompts (e.g. Hermes / Claude Code tool schemas) so N0 classifies the actual user intent
        // without overflowing d1-Omni-2B's 8192-token context window.
        if let Some(msgs) = req_json.get("messages").and_then(|v| v.as_arr()) {
            let mut user_texts = Vec::new();
            let mut fallback_texts = Vec::new();
            for msg in msgs {
                let role = msg.get_str("role").unwrap_or("user");
                if role == "system" || role == "developer" {
                    continue;
                }
                let mut msg_chunks = Vec::new();
                if let Some(content_str) = msg.get_str("content") {
                    if content_str.contains("<__media__>") || content_str.contains("data:audio/") {
                        has_audio = true;
                    }
                    msg_chunks.push(content_str.to_string());
                } else if let Some(parts) = msg.get("content").and_then(|v| v.as_arr()) {
                    for part in parts {
                        let ptype = part.get_str("type").unwrap_or("");
                        if ptype == "text" {
                            if let Some(t) = part.get_str("text") {
                                msg_chunks.push(t.to_string());
                            }
                        } else if ptype == "input_audio" || ptype == "audio" || ptype == "audio_url" {
                            has_audio = true;
                            if let Some(ia) = part.get("input_audio") {
                                let data = ia.get_str("data").unwrap_or("");
                                let fmt = ia.get_str("format").unwrap_or("wav");
                                if !data.is_empty() {
                                    files.push(format!("data:audio/{};base64,{}", fmt, data));
                                }
                            } else if let Some(url) = part.get_str("url").or_else(|| part.get_str("data")) {
                                files.push(url.to_string());
                            }
                        }
                    }
                }
                let joined = msg_chunks.join("\n");
                if !joined.is_empty() {
                    if role == "user" {
                        user_texts.push(joined);
                    } else {
                        fallback_texts.push(joined);
                    }
                }
            }
            if let Some(last_user) = user_texts.last() {
                texts.push(last_user.clone());
            } else if let Some(last_fb) = fallback_texts.last() {
                texts.push(last_fb.clone());
            }
        }

        // Check if tools / functions are passed in OpenAI payload
        let state = texts.join("\n");
        (state, files, has_audio)
    }

    /// Evaluate N0 routing decision via `llama-server` `/v1/systemone` (LiquidAI d1-Omni-2B / d1-2B),
    /// with calibrated hybrid feature scoring fallback when running in CPU simulation or while GGUF models are downloading.
    pub fn decide_route(&self, req_json: &JsonVal) -> RouteDecision {
        let start = Instant::now();
        let (state, files, has_audio) = Self::extract_state_and_files(req_json);
        let state_chars = state.chars().count();

        // Check if caller explicitly forced a profile (e.g., "model": "n1-coding" or "N1")
        if let Some(m) = req_json.get_str("model") {
            let m_low = m.to_lowercase();
            if m_low == "n1" || m_low == "n1-coding" {
                return self.build_forced_decision("N1", state_chars, has_audio, start);
            } else if m_low == "n2" || m_low == "n2-audio" {
                return self.build_forced_decision("N2", state_chars, has_audio, start);
            } else if m_low == "n3" || m_low == "n3-longctx" {
                return self.build_forced_decision("N3", state_chars, has_audio, start);
            }
        }

        // 1. Try querying LiquidAI d1-Omni-2B / d1-2B on llama-server `/v1/systemone`
        if !self.config.mock_backend {
            // Cap the state sent to N0 (d1-Omni-2B has 8192 ctx) to avoid slow prefill or context overflow
            let n0_state: String = state.chars().take(6000).collect();
            let sys1_payload = self.build_systemone_payload(&n0_state, &files);
            let body_str = sys1_payload.to_json_string();
            if let Ok(resp) = http_request_backend(
                &self.config.backend_host,
                self.config.backend_port,
                "POST",
                "/v1/systemone",
                Some(&body_str),
                60,
            ) {
                if resp.status == 200 {
                    if let Ok(parsed) = JsonVal::parse(&resp.body_str()) {
                        if let Some(ans) = parsed
                            .get("answers")
                            .and_then(|a| a.get("target_route"))
                        {
                            let choice = ans.get_str("choice").unwrap_or("N1").to_uppercase();
                            let conf = ans.get_f64("confidence").unwrap_or(0.80);
                            let mut probs = BTreeMap::new();
                            if let Some(p_obj) = ans.get("probabilities").and_then(|p| p.as_obj()) {
                                for (k, v) in p_obj {
                                    probs.insert(k.to_uppercase(), v.as_f64().unwrap_or(0.0));
                                }
                            }
                            if probs.is_empty() {
                                probs.insert(choice.clone(), conf);
                            }

                            let mut n0_unloaded = false;
                            if choice == "N3" && state_chars >= self.config.strict_unload_n0_above_chars {
                                n0_unloaded = self.unload_model(&self.config.model_n0);
                            }

                            let decision = self.finalize_decision(
                                &choice,
                                conf,
                                probs,
                                "d1-omni-2b (/v1/systemone)",
                                start.elapsed().as_secs_f64() * 1000.0,
                                has_audio,
                                state_chars,
                                n0_unloaded,
                            );
                            self.record_stats(&state, &decision);
                            return decision;
                        }
                    }
                }
            }
        }

        // 2. Calibrated N0 Decision Scoring (used when llama-server is offline or in mock/test mode,
        //    matching d1-Omni-2B's single-pass probability calibration over N1, N2, N3 criteria).
        let has_tools = req_json.get("tools").is_some() || req_json.get("functions").is_some();
        let (choice, conf, probs) = Self::score_d1_calibrated(&state, has_audio, has_tools);

        let mut n0_unloaded = false;
        if choice == "N3" && state_chars >= self.config.strict_unload_n0_above_chars && !self.config.mock_backend {
            n0_unloaded = self.unload_model(&self.config.model_n0);
        }

        let source = if self.config.mock_backend {
            "d1-omni-2b (simulated-single-pass)"
        } else {
            "d1-omni-2b (local-calibrated-fallback)"
        };

        let decision = self.finalize_decision(
            &choice,
            conf,
            probs,
            source,
            start.elapsed().as_secs_f64() * 1000.0,
            has_audio,
            state_chars,
            n0_unloaded,
        );
        self.record_stats(&state, &decision);
        decision
    }

    fn build_forced_decision(
        &self,
        profile: &str,
        state_chars: usize,
        has_audio: bool,
        start: Instant,
    ) -> RouteDecision {
        let mut probs = BTreeMap::new();
        probs.insert("N1".to_string(), if profile == "N1" { 1.0 } else { 0.0 });
        probs.insert("N2".to_string(), if profile == "N2" { 1.0 } else { 0.0 });
        probs.insert("N3".to_string(), if profile == "N3" { 1.0 } else { 0.0 });
        self.finalize_decision(
            profile,
            1.0,
            probs,
            "explicit-model-override",
            start.elapsed().as_secs_f64() * 1000.0,
            has_audio,
            state_chars,
            false,
        )
    }

    #[allow(clippy::too_many_arguments)]
    fn finalize_decision(
        &self,
        profile: &str,
        confidence: f64,
        probabilities: BTreeMap<String, f64>,
        source: &str,
        latency_ms: f64,
        has_audio: bool,
        state_chars: usize,
        n0_unloaded_for_ram: bool,
    ) -> RouteDecision {
        let (norm_prof, target_model, desc) = match profile {
            "N2" => ("N2", self.config.model_n2.clone(), DESC_N2),
            "N3" => ("N3", self.config.model_n3.clone(), DESC_N3),
            _ => ("N1", self.config.model_n1.clone(), DESC_N1),
        };
        RouteDecision {
            profile: norm_prof.to_string(),
            target_model,
            description: desc.to_string(),
            confidence,
            probabilities,
            decision_source: source.to_string(),
            latency_ms,
            has_audio,
            state_chars,
            n0_unloaded_for_ram,
        }
    }

    fn record_stats(&self, state: &str, decision: &RouteDecision) {
        if let Ok(mut st) = self.stats.lock() {
            st.total_requests += 1;
            match decision.profile.as_str() {
                "N1" => st.n1_count += 1,
                "N2" => st.n2_count += 1,
                "N3" => st.n3_count += 1,
                _ => {}
            }
            let preview: String = state.chars().take(120).collect();
            let now = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            st.history.insert(
                0,
                RouteHistoryEntry {
                    timestamp: now,
                    preview,
                    decision: decision.clone(),
                },
            );
            if st.history.len() > 25 {
                st.history.pop();
            }
        }
    }

    /// Calibrated probability scoring across N1, N2, N3 criteria.
    pub fn score_d1_calibrated(
        state: &str,
        has_audio: bool,
        has_tools: bool,
    ) -> (String, f64, BTreeMap<String, f64>) {
        let low = state.to_lowercase();
        let char_len = state.chars().count();

        let mut logits_n1: f64 = 1.0;
        let mut logits_n2: f64 = 0.6;
        let mut logits_n3: f64 = 0.7;

        // N2 signals: Audio, speech, transcription, voice input, audio analysis, sound
        if has_audio {
            logits_n2 += 5.5;
        }
        let n2_keywords = [
            "audio",
            "speech",
            "transcri",
            "voice",
            "sound",
            "wav",
            "mp3",
            "microphone",
            "whisper",
            "vocal",
            "écoute",
            "ecoute",
            "enregistrement",
            "locuteur",
            "sonore",
            "tts",
            "asr",
            "bruit",
            "podcast",
            "acoustic",
            "phonetic",
            "parle",
        ];
        for kw in n2_keywords {
            if low.contains(kw) {
                logits_n2 += 1.85;
            }
        }

        // N1 signals: Coding agent tasks, source code, shell commands, debugging, repo work, tool use
        if has_tools {
            logits_n1 += 3.0;
        }
        if low.contains("```") || low.contains("fn ") || low.contains("def ") || low.contains("class ") {
            logits_n1 += 2.4;
        }
        let n1_keywords = [
            "code",
            "coding",
            "debug",
            "bug",
            "erreur",
            "error",
            "stacktrace",
            "compile",
            "rust",
            "python",
            "javascript",
            "typescript",
            "golang",
            "bash",
            "shell",
            "terminal",
            "git",
            "repository",
            "repo",
            "commit",
            "dockerfile",
            "sql",
            "regex",
            "function",
            "fonction",
            "algorithm",
            "api",
            "json",
            "refactor",
            "unit test",
            "cargo",
            "npm",
            "pip",
            "linux",
            "command",
            "commande",
            "script",
            "implement",
            "écrire un programme",
            "corriger",
        ];
        for kw in n1_keywords {
            if low.contains(kw) {
                logits_n1 += 1.35;
            }
        }

        // N3 signals: Long-context analysis, research, document review, comparing sources, summarizing large material
        if char_len > 2500 {
            logits_n3 += 2.8;
        }
        if char_len > 8000 {
            logits_n3 += 3.5;
        }
        let n3_keywords = [
            "summarize",
            "summary",
            "résume",
            "resumer",
            "résumé",
            "synthèse",
            "synthese",
            "synthesis",
            "synthesize",
            "compare",
            "comparer",
            "comparaison",
            "sources",
            "document",
            "article",
            "rapport",
            "report",
            "research",
            "recherche",
            "long-context",
            "analyse approfondie",
            "literature",
            "review",
            "revue",
            "chapitre",
            "chapter",
            "pdf",
            "contrat",
            "contract",
            "multi-source",
            "extract key findings",
            "dossier",
            "bibliograph",
        ];
        for kw in n3_keywords {
            if low.contains(kw) {
                logits_n3 += 1.65;
            }
        }

        // Softmax over (logits_n1, logits_n2, logits_n3)
        let max_l = logits_n1.max(logits_n2).max(logits_n3);
        let e1 = (logits_n1 - max_l).exp();
        let e2 = (logits_n2 - max_l).exp();
        let e3 = (logits_n3 - max_l).exp();
        let sum = e1 + e2 + e3;

        let p1 = e1 / sum;
        let p2 = e2 / sum;
        let p3 = e3 / sum;

        let mut probs = BTreeMap::new();
        probs.insert("N1".to_string(), p1);
        probs.insert("N2".to_string(), p2);
        probs.insert("N3".to_string(), p3);

        let (winner, win_p) = if p2 >= p1 && p2 >= p3 {
            ("N2", p2)
        } else if p3 >= p1 && p3 >= p2 {
            ("N3", p3)
        } else {
            ("N1", p1)
        };

        // Calibrated confidence metric (margin between top choice and uniform 1/3)
        let confidence = ((win_p - 0.3333) / 0.6667).clamp(0.15, 0.99);
        (winner.to_string(), confidence, probs)
    }

    /// Explicitly request `llama-server` router to unload a model to free RAM on the 8GB VPS.
    pub fn unload_model(&self, model_name: &str) -> bool {
        let mut req = JsonVal::obj();
        req.insert("model", JsonVal::Str(model_name.to_string()));
        let body = req.to_json_string();
        if let Ok(resp) = http_request_backend(
            &self.config.backend_host,
            self.config.backend_port,
            "POST",
            "/models/unload",
            Some(&body),
            5,
        ) {
            return resp.status == 200;
        }
        false
    }

    /// Forward `/v1/chat/completions` to the selected model on `llama-server` (or return a simulated response if mock/offline).
    #[allow(dead_code)]
    pub fn execute_chat_completion(
        &self,
        req_json: JsonVal,
        decision: &RouteDecision,
        client_stream: &mut TcpStream,
    ) -> Result<Option<JsonVal>, String> {
        self.execute_backend_endpoint("/v1/chat/completions", req_json, decision, client_stream)
    }

    /// Forward `/v1/messages` (Anthropic Messages API for Claude Code) or `/v1/chat/completions` (OpenAI API)
    /// to the selected model on `llama-server`.
    pub fn execute_backend_endpoint(
        &self,
        endpoint_path: &str,
        mut req_json: JsonVal,
        decision: &RouteDecision,
        client_stream: &mut TcpStream,
    ) -> Result<Option<JsonVal>, String> {
        // Rewrite the `model` field to the target expert preset in `models.ini`
        req_json.insert("model", JsonVal::Str(decision.target_model.clone()));
        let is_stream = req_json.get_bool("stream").unwrap_or(false);
        let payload = req_json.to_json_string();

        if !self.config.mock_backend {
            if is_stream {
                let conf_str = format!("{:.3}", decision.confidence);
                let lat_str = format!("{:.2}", decision.latency_ms);
                let headers = [
                    ("X-Routed-Profile", decision.profile.as_str()),
                    ("X-Routed-Model", decision.target_model.as_str()),
                    ("X-Route-Confidence", conf_str.as_str()),
                    ("X-Route-Latency-Ms", lat_str.as_str()),
                ];
                if stream_proxy_backend(
                    client_stream,
                    &self.config.backend_host,
                    self.config.backend_port,
                    endpoint_path,
                    &payload,
                    &headers,
                )
                .is_ok()
                {
                    return Ok(None); // Already streamed to client
                }
            } else if let Ok(resp) = http_request_backend(
                &self.config.backend_host,
                self.config.backend_port,
                "POST",
                endpoint_path,
                Some(&payload),
                1800,
            ) {
                if resp.status == 200 {
                    if let Ok(mut backend_json) = JsonVal::parse(&resp.body_str()) {
                        backend_json.insert("x_router_decision", decision.to_json());
                        return Ok(Some(backend_json));
                    }
                }
            }
        }

        // Fallback / Mock response when `llama-server` does not have the GGUF loaded yet
        let (state, _, _) = Self::extract_state_and_files(&req_json);
        let preview: String = state.chars().take(160).collect();
        let reply_text = format!(
            "[Routeur Local CPU 8Go — Profil {} ({})] Décision prise par N0 ({}) avec une confiance de {:.1}% (latence routage: {:.2} ms).\n\nSpécialité sélectionnée : \"{}\"\n\nRequête analysée : \"{}\"\n\n(Note : Le serveur de routage fonctionne en mode autonome. Téléchargez les modèles GGUF via `./scripts/download_models.sh` et lancez `llama-server --models-preset config/models.ini --models-max 2` pour activer l'inférence GGUF complète.)",
            decision.profile,
            decision.target_model,
            decision.decision_source,
            decision.confidence * 100.0,
            decision.latency_ms,
            decision.description,
            preview
        );

        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let mut msg = JsonVal::obj();
        msg.insert("role", JsonVal::Str("assistant".to_string()));
        msg.insert("content", JsonVal::Str(reply_text));

        let mut choice0 = JsonVal::obj();
        choice0.insert("index", JsonVal::Num(0.0));
        choice0.insert("message", msg);
        choice0.insert("finish_reason", JsonVal::Str("stop".to_string()));

        let mut choices = JsonVal::arr();
        choices.push(choice0);

        let mut out = JsonVal::obj();
        out.insert("id", JsonVal::Str(format!("chatcmpl-router-{}", now)));
        out.insert("object", JsonVal::Str("chat.completion".to_string()));
        out.insert("created", JsonVal::Num(now as f64));
        out.insert("model", JsonVal::Str(decision.target_model.clone()));
        out.insert("choices", choices);
        out.insert("x_router_decision", decision.to_json());

        Ok(Some(out))
    }
}
