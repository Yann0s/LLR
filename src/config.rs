use std::fs;

#[derive(Clone, Debug)]
pub struct RouterConfig {
    pub router_host: String,
    pub router_port: u16,
    pub backend_host: String,
    pub backend_port: u16,
    pub models_max: usize,
    pub model_n0: String,
    pub model_n1: String,
    pub model_n2: String,
    pub model_n3: String,
    pub confidence_threshold: f64,
    pub strict_unload_n0_above_chars: usize,
    pub mock_backend: bool,
}

impl Default for RouterConfig {
    fn default() -> Self {
        Self {
            router_host: "0.0.0.0".to_string(),
            router_port: 8000,
            backend_host: "127.0.0.1".to_string(),
            backend_port: 8080,
            models_max: 2,
            model_n0: "n0-decision".to_string(),
            model_n1: "n1-coding".to_string(),
            model_n2: "n2-audio".to_string(),
            model_n3: "n3-longctx".to_string(),
            confidence_threshold: 0.25,
            strict_unload_n0_above_chars: 24000,
            mock_backend: false,
        }
    }
}

impl RouterConfig {
    pub fn load(path: &str) -> Self {
        let mut cfg = Self::default();
        if let Ok(content) = fs::read_to_string(path) {
            for line in content.lines() {
                let trimmed = line.trim();
                if trimmed.is_empty() || trimmed.starts_with('#') {
                    continue;
                }
                if let Some((k, v)) = trimmed.split_once('=') {
                    let key = k.trim();
                    let val = v.trim();
                    match key {
                        "router_host" => cfg.router_host = val.to_string(),
                        "router_port" => {
                            if let Ok(p) = val.parse() {
                                cfg.router_port = p;
                            }
                        }
                        "backend_host" => cfg.backend_host = val.to_string(),
                        "backend_port" => {
                            if let Ok(p) = val.parse() {
                                cfg.backend_port = p;
                            }
                        }
                        "models_max" => {
                            if let Ok(m) = val.parse() {
                                cfg.models_max = m;
                            }
                        }
                        "model_n0" => cfg.model_n0 = val.to_string(),
                        "model_n1" => cfg.model_n1 = val.to_string(),
                        "model_n2" => cfg.model_n2 = val.to_string(),
                        "model_n3" => cfg.model_n3 = val.to_string(),
                        "confidence_threshold" => {
                            if let Ok(c) = val.parse() {
                                cfg.confidence_threshold = c;
                            }
                        }
                        "strict_unload_n0_above_chars" => {
                            if let Ok(s) = val.parse() {
                                cfg.strict_unload_n0_above_chars = s;
                            }
                        }
                        _ => {}
                    }
                }
            }
        }
        if let Ok(env_port) = std::env::var("ROUTER_PORT") {
            if let Ok(p) = env_port.parse() {
                cfg.router_port = p;
            }
        }
        if let Ok(env_bport) = std::env::var("BACKEND_PORT") {
            if let Ok(p) = env_bport.parse() {
                cfg.backend_port = p;
            }
        }
        if let Ok(env_mock) = std::env::var("MOCK_BACKEND") {
            cfg.mock_backend = env_mock == "1" || env_mock.eq_ignore_ascii_case("true");
        }
        cfg
    }
}
