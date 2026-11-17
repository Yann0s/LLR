mod config;
mod http;
mod json;
mod router;
mod webui;

use config::RouterConfig;
use http::{http_request_backend, parse_http_request, write_http_response};
use json::JsonVal;
use router::{RouterEngine, DESC_N1, DESC_N2, DESC_N3};
use std::net::{TcpListener, TcpStream};
use std::sync::Arc;
use std::thread;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let mut config_path = "config/router.conf".to_string();

    // Parse simple CLI flags before subcommand
    let mut i = 1;
    let mut subcmd = "serve".to_string();
    let mut sub_args: Vec<String> = Vec::new();

    while i < args.len() {
        match args[i].as_str() {
            "-c" | "--config" => {
                if i + 1 < args.len() {
                    config_path = args[i + 1].clone();
                    i += 2;
                } else {
                    i += 1;
                }
            }
            "serve" | "route" | "chat" | "status" | "benchmark" | "help" | "--help" | "-h" => {
                subcmd = args[i].clone();
                sub_args = args[i + 1..].to_vec();
                break;
            }
            _ => {
                sub_args.push(args[i].clone());
                i += 1;
            }
        }
    }

    let mut cfg = RouterConfig::load(&config_path);
    for (idx, a) in sub_args.iter().enumerate() {
        if (a == "--port" || a == "-p") && idx + 1 < sub_args.len() {
            if let Ok(p) = sub_args[idx + 1].parse() {
                cfg.router_port = p;
            }
        } else if a == "--mock" {
            cfg.mock_backend = true;
        }
    }

    let engine = Arc::new(RouterEngine::new(cfg.clone()));

    match subcmd.as_str() {
        "serve" => run_server(engine),
        "route" => run_cli_route(&engine, &sub_args),
        "chat" => run_cli_chat(&engine, &sub_args),
        "status" => run_cli_status(&engine),
        "benchmark" => run_cli_benchmark(&engine),
        _ => print_help(),
    }
}

fn print_help() {
    println!(
        r#"LLM Router Local (N0 -> N1, N2, N3) — Native Rust Binary for 8GB RAM CPU
Usage:
  llm-router [OPTIONS] <SUBCOMMAND>

Options:
  -c, --config <FILE>   Chemin vers le fichier de configuration (défaut: config/router.conf)

Subcommands:
  serve [--port 8000] [--mock]   Démarrer le serveur HTTP OpenAI-compatible + Web UI
  route [--audio <wav>] <TEXT>   Analyser une requête avec le modèle N0 et afficher le routage
  chat  [--audio <wav>] <TEXT>   Router et exécuter une complétion complète via N1/N2/N3
  status                         Vérifier l'état des modèles dans llama-server et le budget RAM
  benchmark                      Exécuter une batterie de tests sur les profils N1, N2 et N3
"#
    );
}

fn run_cli_route(engine: &RouterEngine, args: &[String]) {
    let mut audio_file: Option<String> = None;
    let mut text_parts = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--audio" && i + 1 < args.len() {
            audio_file = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--mock" {
            i += 1;
        } else {
            text_parts.push(args[i].clone());
            i += 1;
        }
    }
    let prompt = text_parts.join(" ");
    let mut req = JsonVal::obj();
    req.insert("prompt", JsonVal::Str(prompt.clone()));
    if let Some(af) = audio_file {
        let mut files = JsonVal::arr();
        files.push(JsonVal::Str(af));
        req.insert("files", files);
    }

    let decision = engine.decide_route(&req);
    println!("============================================================");
    println!("🧭 DÉCISION DU MODÈLE N0 ({})", decision.decision_source);
    println!("============================================================");
    println!("Requête         : {}", prompt);
    println!("Profil choisi   : {} -> {}", decision.profile, decision.target_model);
    println!("Spécialité      : {}", decision.description);
    println!("Confiance       : {:.1}%", decision.confidence * 100.0);
    println!("Latence N0      : {:.2} ms", decision.latency_ms);
    println!("Probabilités    :");
    for (k, v) in &decision.probabilities {
        println!("  - {} : {:>5.1}%", k, v * 100.0);
    }
    println!("JSON complet    :\n{}", decision.to_json().to_json_string());
}

fn run_cli_chat(engine: &RouterEngine, args: &[String]) {
    let mut audio_file: Option<String> = None;
    let mut text_parts = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--audio" && i + 1 < args.len() {
            audio_file = Some(args[i + 1].clone());
            i += 2;
        } else if args[i] == "--mock" {
            i += 1;
        } else {
            text_parts.push(args[i].clone());
            i += 1;
        }
    }
    let prompt = text_parts.join(" ");
    let mut req = JsonVal::obj();
    req.insert("model", JsonVal::Str("auto".to_string()));

    let mut msg = JsonVal::obj();
    msg.insert("role", JsonVal::Str("user".to_string()));
    msg.insert("content", JsonVal::Str(prompt.clone()));
    let mut messages = JsonVal::arr();
    messages.push(msg);
    req.insert("messages", messages);

    if let Some(af) = audio_file {
        let mut files = JsonVal::arr();
        files.push(JsonVal::Str(af));
        req.insert("files", files);
    }

    let decision = engine.decide_route(&req);
    println!(
        "🧭 [Routage N0 -> {} ({}) | Confiance {:.1}% | {:.2} ms]",
        decision.profile,
        decision.target_model,
        decision.confidence * 100.0,
        decision.latency_ms
    );

    // Connect via local or fallback
    req.insert("model", JsonVal::Str(decision.target_model.clone()));
    if let Ok(resp) = http_request_backend(
        &engine.config.backend_host,
        engine.config.backend_port,
        "POST",
        "/v1/chat/completions",
        Some(&req.to_json_string()),
        180,
    ) {
        if resp.status == 200 {
            if let Ok(parsed) = JsonVal::parse(&resp.body_str()) {
                if let Some(content) = parsed
                    .get("choices")
                    .and_then(|c| c.as_arr())
                    .and_then(|a| a.first())
                    .and_then(|c0| c0.get("message"))
                    .and_then(|m| m.get_str("content"))
                {
                    println!("\n{}", content);
                    return;
                }
            }
        }
    }

    println!(
        "\n[Mode Simulation Autonome - {}] Le routeur a sélectionné `{}` ({}).\nLancez `llama-server --models-preset config/models.ini --models-max 2` après avoir téléchargé les modèles GGUF pour obtenir la génération complète.",
        decision.profile, decision.target_model, decision.description
    );
}

fn run_cli_status(engine: &RouterEngine) {
    println!("============================================================");
    println!("📡 ÉTAT DU ROUTEUR LLM LOCAL (Contrainte 8 Go RAM / CPU)");
    println!("============================================================");
    println!(
        "Routeur Frontal : http://{}:{}",
        engine.config.router_host, engine.config.router_port
    );
    println!(
        "Backend llama   : http://{}:{} (models_max = {})",
        engine.config.backend_host, engine.config.backend_port, engine.config.models_max
    );
    println!("Modèle N0       : {} (LiquidAI/d1-Omni-2B — Décision /v1/systemone)", engine.config.model_n0);
    println!("Modèle N1       : {} (Qwen2.5-Coder-3B-Instruct Q4_K_M — Code & Agent)", engine.config.model_n1);
    println!("Modèle N2       : {} (LiquidAI/LFM3-Audio-2B Q4_K_M — Audio & Speech)", engine.config.model_n2);
    println!("Modèle N3       : {} (LiquidAI/LFM3-1.7B Q4_K_M — Long-Context 256K)", engine.config.model_n3);
    println!("------------------------------------------------------------");

    match http_request_backend(
        &engine.config.backend_host,
        engine.config.backend_port,
        "GET",
        "/models",
        None,
        3,
    ) {
        Ok(resp) if resp.status == 200 => {
            println!("🟢 llama-server est EN LIGNE. Modèles enregistrés :");
            println!("{}", resp.body_str());
        }
        _ => {
            println!("🟡 llama-server non détecté sur le port {}.", engine.config.backend_port);
            println!("   Le routeur fonctionne en mode autonome (décision N0 calibrée active).");
            println!("   Pour démarrer llama-server : ./scripts/start_all.sh");
        }
    }
}

fn run_cli_benchmark(engine: &RouterEngine) {
    println!("============================================================");
    println!("🧪 BENCHMARK DE ROUTAGE MULTI-MODÈLES (N0 -> N1, N2, N3)");
    println!("============================================================");

    let cases = vec![
        (
            "N1",
            "Write a Rust function to parse JSON logs, debug the segfault using gdb, and run a bash script to deploy.",
            false,
        ),
        (
            "N1",
            "Fix the SQL query injection bug in our repository and add unit tests with cargo test.",
            false,
        ),
        (
            "N2",
            "Transcribe this voice recording from the meeting and analyze the speaker's audio tone.",
            true,
        ),
        (
            "N2",
            "Perform speech-to-text ASR on the attached WAV file and detect background sound events.",
            false,
        ),
        (
            "N3",
            "Compare these four 50-page research articles and financial reports, review all legal clauses, and provide a careful multi-source synthesis.",
            false,
        ),
        (
            "N3",
            "Summarize this large technical dossier and synthesize the key findings across all chapters and bibliography sources.",
            false,
        ),
    ];

    let mut passed = 0;
    for (idx, (expected, prompt, has_audio)) in cases.iter().enumerate() {
        let mut req = JsonVal::obj();
        req.insert("prompt", JsonVal::Str((*prompt).to_string()));
        if *has_audio {
            let mut f = JsonVal::arr();
            f.push(JsonVal::Str("data:audio/wav;base64,UklGRiQAAABXQVZF".to_string()));
            req.insert("files", f);
        }
        let d = engine.decide_route(&req);
        let ok = d.profile == *expected;
        if ok {
            passed += 1;
        }
        let icon = if ok { "✅" } else { "❌" };
        println!(
            "Test #{}: {} Attendu={} | Obtenu={} ({}) | Confiance={:.1}% | Latence={:.2}ms",
            idx + 1,
            icon,
            expected,
            d.profile,
            d.target_model,
            d.confidence * 100.0,
            d.latency_ms
        );
        println!("   Prompt : \"{}\"", prompt);
    }
    println!("------------------------------------------------------------");
    println!("Résultat : {}/{} tests validés avec succès.", passed, cases.len());
    if passed != cases.len() {
        std::process::exit(1);
    }
}

fn run_server(engine: Arc<RouterEngine>) {
    let bind_addr = format!("{}:{}", engine.config.router_host, engine.config.router_port);
    let listener = TcpListener::bind(&bind_addr).unwrap_or_else(|e| {
        eprintln!("Impossible de lier le port {}: {}", bind_addr, e);
        std::process::exit(1);
    });

    println!("============================================================");
    println!("🚀 LLM Router Local (Rust Natif) démarré sur http://{}", bind_addr);
    println!("   • Interface Web UI          : http://127.0.0.1:{}/", engine.config.router_port);
    println!("   • Endpoint Décision N0      : POST http://127.0.0.1:{}/v1/route", engine.config.router_port);
    println!("   • Endpoint OpenAI Chat      : POST http://127.0.0.1:{}/v1/chat/completions", engine.config.router_port);
    println!("   • Endpoint Modèles & Profils: GET  http://127.0.0.1:{}/v1/models", engine.config.router_port);
    println!("   • Backend llama-server LRU  : http://{}:{} (models_max={})", engine.config.backend_host, engine.config.backend_port, engine.config.models_max);
    println!("============================================================");

    for stream in listener.incoming() {
        if let Ok(mut s) = stream {
            let eng = Arc::clone(&engine);
            thread::spawn(move || {
                handle_client(&mut s, &eng);
            });
        }
    }
}

fn handle_client(stream: &mut TcpStream, engine: &RouterEngine) {
    let req = match parse_http_request(stream) {
        Ok(r) => r,
        Err(_) => return,
    };

    if req.method == "OPTIONS" {
        let _ = write_http_response(stream, 204, "No Content", "text/plain", &[], b"");
        return;
    }

    let path_clean = req.path.split('?').next().unwrap_or(&req.path);

    match (req.method.as_str(), path_clean) {
        ("GET", "/") | ("GET", "/index.html") => {
            let _ = write_http_response(
                stream,
                200,
                "OK",
                "text/html; charset=utf-8",
                &[],
                webui::INDEX_HTML.as_bytes(),
            );
        }
        ("GET", "/health") | ("GET", "/v1/health") => {
            let mut out = JsonVal::obj();
            out.insert("status", JsonVal::Str("ok".to_string()));
            out.insert("router", JsonVal::Str("llm-router-local-rust".to_string()));
            out.insert("ram_target_gb", JsonVal::Num(8.0));
            out.insert("models_max_lru", JsonVal::Num(engine.config.models_max as f64));
            if let Ok(st) = engine.stats.lock() {
                out.insert("total_routed", JsonVal::Num(st.total_requests as f64));
                out.insert("n1_coding_routed", JsonVal::Num(st.n1_count as f64));
                out.insert("n2_audio_routed", JsonVal::Num(st.n2_count as f64));
                out.insert("n3_longctx_routed", JsonVal::Num(st.n3_count as f64));
                let mut hist = JsonVal::arr();
                for entry in st.history.iter().take(5) {
                    hist.push(entry.to_json());
                }
                out.insert("recent_routes", hist);
            }
            let body = out.to_json_string();
            let _ = write_http_response(
                stream,
                200,
                "OK",
                "application/json",
                &[],
                body.as_bytes(),
            );
        }
        ("GET", "/v1/models") | ("GET", "/models") => {
            let mut data = JsonVal::arr();
            let profiles = [
                ("N0", &engine.config.model_n0, "Decision router model (LiquidAI/d1-Omni-2B / d1-2B)"),
                ("N1", &engine.config.model_n1, DESC_N1),
                ("N2", &engine.config.model_n2, DESC_N2),
                ("N3", &engine.config.model_n3, DESC_N3),
            ];
            for (prof, id, desc) in profiles {
                let mut m = JsonVal::obj();
                m.insert("id", JsonVal::Str(id.clone()));
                m.insert("object", JsonVal::Str("model".to_string()));
                m.insert("profile", JsonVal::Str(prof.to_string()));
                m.insert("description", JsonVal::Str(desc.to_string()));
                m.insert("owned_by", JsonVal::Str("local-cpu-router".to_string()));
                data.push(m);
            }
            let mut out = JsonVal::obj();
            out.insert("object", JsonVal::Str("list".to_string()));
            out.insert("data", data);
            let body = out.to_json_string();
            let _ = write_http_response(
                stream,
                200,
                "OK",
                "application/json",
                &[],
                body.as_bytes(),
            );
        }
        ("POST", "/v1/route") | ("POST", "/route") => {
            let parsed = match JsonVal::parse(&req.body_str()) {
                Ok(v) => v,
                Err(e) => {
                    let err = format!("{{\"error\":\"Invalid JSON: {}\"}}", e);
                    let _ = write_http_response(
                        stream,
                        400,
                        "Bad Request",
                        "application/json",
                        &[],
                        err.as_bytes(),
                    );
                    return;
                }
            };
            let decision = engine.decide_route(&parsed);
            let (state, files, _) = RouterEngine::extract_state_and_files(&parsed);
            let sys1_payload = engine.build_systemone_payload(&state, &files);

            let mut out = JsonVal::obj();
            out.insert("decision", decision.to_json());
            out.insert("systemone_request_preview", sys1_payload);

            let conf_str = format!("{:.3}", decision.confidence);
            let lat_str = format!("{:.2}", decision.latency_ms);
            let headers = [
                ("X-Routed-Profile", decision.profile.as_str()),
                ("X-Routed-Model", decision.target_model.as_str()),
                ("X-Route-Confidence", conf_str.as_str()),
                ("X-Route-Latency-Ms", lat_str.as_str()),
            ];
            let body = out.to_json_string();
            let _ = write_http_response(
                stream,
                200,
                "OK",
                "application/json",
                &headers,
                body.as_bytes(),
            );
        }
        ("POST", "/v1/chat/completions")
        | ("POST", "/chat/completions")
        | ("POST", "/v1/messages")
        | ("POST", "/messages") => {
            let parsed = match JsonVal::parse(&req.body_str()) {
                Ok(v) => v,
                Err(e) => {
                    let err = format!("{{\"error\":\"Invalid JSON: {}\"}}", e);
                    let _ = write_http_response(
                        stream,
                        400,
                        "Bad Request",
                        "application/json",
                        &[],
                        err.as_bytes(),
                    );
                    return;
                }
            };
            let decision = engine.decide_route(&parsed);
            let conf_str = format!("{:.3}", decision.confidence);
            let lat_str = format!("{:.2}", decision.latency_ms);
            let headers = [
                ("X-Routed-Profile", decision.profile.as_str()),
                ("X-Routed-Model", decision.target_model.as_str()),
                ("X-Route-Confidence", conf_str.as_str()),
                ("X-Route-Latency-Ms", lat_str.as_str()),
            ];

            let backend_ep = if path_clean.ends_with("/messages") {
                "/v1/messages"
            } else {
                "/v1/chat/completions"
            };

            match engine.execute_backend_endpoint(backend_ep, parsed, &decision, stream) {
                Ok(Some(resp_json)) => {
                    let body = resp_json.to_json_string();
                    let _ = write_http_response(
                        stream,
                        200,
                        "OK",
                        "application/json",
                        &headers,
                        body.as_bytes(),
                    );
                }
                Ok(None) => {
                    // Streamed directly via SSE
                }
                Err(e) => {
                    let err = format!("{{\"error\":\"{}\"}}", e);
                    let _ = write_http_response(
                        stream,
                        502,
                        "Bad Gateway",
                        "application/json",
                        &headers,
                        err.as_bytes(),
                    );
                }
            }
        }
        _ => {
            let err = r#"{"error":"Not Found"}"#;
            let _ = write_http_response(
                stream,
                404,
                "Not Found",
                "application/json",
                &[],
                err.as_bytes(),
            );
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_n1_coding_routing() {
        let cfg = RouterConfig {
            mock_backend: true,
            ..RouterConfig::default()
        };
        let eng = RouterEngine::new(cfg);
        let req = JsonVal::parse(
            r#"{"prompt": "Write a Rust function and bash script to debug a git repository error."}"#,
        )
        .unwrap();
        let d = eng.decide_route(&req);
        assert_eq!(d.profile, "N1");
        assert_eq!(d.target_model, "n1-coding");
    }

    #[test]
    fn test_n2_audio_routing() {
        let cfg = RouterConfig {
            mock_backend: true,
            ..RouterConfig::default()
        };
        let eng = RouterEngine::new(cfg);
        let req = JsonVal::parse(
            r#"{"prompt": "Transcribe this voice recording and analyze the audio speech."}"#,
        )
        .unwrap();
        let d = eng.decide_route(&req);
        assert_eq!(d.profile, "N2");
        assert_eq!(d.target_model, "n2-audio");
    }

    #[test]
    fn test_n3_long_context_routing() {
        let cfg = RouterConfig {
            mock_backend: true,
            ..RouterConfig::default()
        };
        let eng = RouterEngine::new(cfg);
        let req = JsonVal::parse(
            r#"{"prompt": "Compare these three research reports, summarize the large material, and provide a careful multi-source synthesis."}"#,
        )
        .unwrap();
        let d = eng.decide_route(&req);
        assert_eq!(d.profile, "N3");
        assert_eq!(d.target_model, "n3-longctx");
    }

    #[test]
    fn test_systemone_payload_structure() {
        let cfg = RouterConfig::default();
        let eng = RouterEngine::new(cfg);
        let files = vec!["data:audio/wav;base64,UklGRiQ=".to_string()];
        let payload = eng.build_systemone_payload("Transcribe this voice note", &files);
        assert_eq!(payload.get_str("model"), Some("n0-decision"));
        let q = payload
            .get("questions")
            .and_then(|q| q.get("target_route"))
            .unwrap();
        assert_eq!(q.get_str("type"), Some("choice"));
        let crit = q.get("criteria").unwrap();
        assert_eq!(crit.get_str("N1"), Some(DESC_N1));
        assert_eq!(crit.get_str("N2"), Some(DESC_N2));
        assert_eq!(crit.get_str("N3"), Some(DESC_N3));
    }
}
