//! Proveedores OpenAI-compatibles + comando tipo `connect` de OpenCode:
//! valida base_url/key/modelo y responde "no se puede conectar" si falla.

use serde::Deserialize;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ProviderKind { OpenRouter, Nvidia, Ollama, Custom }

impl ProviderKind {
    pub fn default_base_url(&self) -> &'static str {
        match self {
            ProviderKind::OpenRouter => "https://openrouter.ai/api/v1",
            ProviderKind::Nvidia => "https://integrate.api.nvidia.com/v1",
            ProviderKind::Ollama => "http://localhost:11434/v1",
            ProviderKind::Custom => "",
        }
    }
    pub fn needs_key(&self) -> bool { !matches!(self, ProviderKind::Ollama) }
    pub fn parse(s: &str) -> Result<Self, String> {
        match s.to_lowercase().as_str() {
            "openrouter" => Ok(ProviderKind::OpenRouter),
            "nvidia" | "nvidia-nim" | "nim" => Ok(ProviderKind::Nvidia),
            "ollama" => Ok(ProviderKind::Ollama),
            "custom" => Ok(ProviderKind::Custom),
            other => Err(format!("proveedor desconocido: {other} (openrouter|nvidia|ollama|custom)")),
        }
    }
}

#[derive(Clone)]
pub struct ProviderConfig {
    pub kind: ProviderKind,
    pub base_url: String,
    pub api_key: Option<String>,
    pub model: String,
}

/// Debug redactado: la API key NUNCA sale en logs/errores.
impl std::fmt::Debug for ProviderConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderConfig")
            .field("kind", &self.kind)
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| "***redactada***"))
            .field("model", &self.model)
            .finish()
    }
}

/// Valida presencia del modelo en la lista. `model` vacio = sin chequeo.
pub fn check_model(ids: &[String], model: &str) -> Result<(), String> {
    if model.is_empty() { return Ok(()); }
    if ids.iter().any(|id| id == model) { return Ok(()); }
    Err(format!("conectado, pero el modelo '{model}' no esta entre los {} visibles. Revisa el nombre del modelo.", ids.len()))
}

impl ProviderConfig {
    pub fn new(kind: ProviderKind, base_url: Option<String>, api_key: Option<String>, model: String) -> Result<Self, String> {
        let base_url = base_url.filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| kind.default_base_url().to_string());
        if base_url.is_empty() {
            return Err("base_url vacia: para custom hay que pasar --base-url".into());
        }
        if kind.needs_key() && api_key.as_deref().unwrap_or("").trim().is_empty() {
            return Err("falta API key para este proveedor (o usá --key / variable de entorno)".into());
        }
        let base = base_url.trim_end_matches('/');
        check_base_sane(base)?;
        let has_key = api_key.as_deref().is_some_and(|k| !k.trim().is_empty());
        if (kind.needs_key() || has_key) && !is_loopback_host(base) && !base.starts_with("https://") {
            return Err(format!("la API key viajaria en claro: se exige https:// (salvo localhost exacto). base_url: {base}"));
        }
        Ok(Self { kind, base_url: base_url.trim_end_matches('/').to_string(), api_key, model })
    }
}

/// Host exacto loopback? (localhost / 127.0.0.1 / ::1). Nada de `contains`:
/// `localhost.evil.com` NO es local.
pub fn is_loopback_host(base_url: &str) -> bool {
    // Mismo parser que reqwest (url crate): cero divergencia manual.
    // Fail-closed: URL invalida => NO es loopback (se exige https).
    match reqwest::Url::parse(base_url) {
        Ok(u) => matches!(u.host_str().unwrap_or("").to_lowercase().as_str(), "localhost" | "127.0.0.1" | "::1" | "[::1]"),
        Err(_) => false,
    }
}

/// Rechaza bases ambiguas que cualquier parser podria interpretar distinto.
fn check_base_sane(base: &str) -> Result<(), String> {
    if base.contains('\\') || base.chars().any(|c| c.is_control()) {
        return Err(format!("base_url invalida (backslash/controles no permitidos): {base}"));
    }
    if let Ok(u) = reqwest::Url::parse(base) {
        if !u.username().is_empty() || u.password().is_some() {
            return Err("base_url con userinfo (usuario:clave@) no permitida".into());
        }
    }
    Ok(())
}

#[derive(Debug, Deserialize)]
struct ModelsResp { data: Vec<ModelEntry> }
#[derive(Debug, Deserialize)]
struct ModelEntry { id: String }

/// Prueba real de conexion: GET {base_url}/models. Devuelve la lista de
/// modelos visibles, o un error claro tipo "no se puede conectar: ...".
pub fn test_connect(cfg: &ProviderConfig) -> Result<Vec<String>, String> {
    let mut req = reqwest::blocking::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .map_err(|e| format!("no se puede conectar: cliente HTTP invalido: {e}"))?
        .get(format!("{}/models", cfg.base_url));
    if let Some(k) = &cfg.api_key {
        req = req.bearer_auth(k);
    }
    let resp = req.send()
        .map_err(|e| format!("no se puede conectar con {} ({}): {e}", cfg.base_url, cfg.model))?;
    let status = resp.status();
    if !status.is_success() {
        let body: String = resp.text().unwrap_or_default();
        return Err(format!("no se puede conectar: HTTP {status} desde {}: {}", cfg.base_url, body.chars().take(300).collect::<String>()));
    }
    let parsed: ModelsResp = resp.json()
        .map_err(|e| format!("no se puede conectar: respuesta no valida /models: {e}"))?;
    let ids: Vec<String> = parsed.data.into_iter().map(|m| m.id).collect();
    // GET /models OK solo prueba que el endpoint responde; el chequeo de
    // modelo (si se pidio uno) es separado y honesto.
    check_model(&ids, &cfg.model)?;
    Ok(ids)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn defaults_y_validacion() {
        let c = ProviderConfig::new(ProviderKind::Ollama, None, None, "qwen3-vl:2b".into()).unwrap();
        assert_eq!(c.base_url, "http://localhost:11434/v1");
        assert!(ProviderConfig::new(ProviderKind::OpenRouter, None, None, "free".into()).is_err());
        assert!(ProviderKind::parse("nvidia").is_ok());
    }
    #[test]
    fn reviewer_fixes() {
        // Debug nunca filtra la key
        let c = ProviderConfig::new(ProviderKind::OpenRouter, None, Some("sk-secret-123".into()), "m".into()).unwrap();
        assert!(!format!("{c:?}").contains("sk-secret-123"));
        // http con key fuera de localhost: rechazado
        assert!(ProviderConfig::new(ProviderKind::Custom, Some("http://evil.example.com/v1".into()), Some("k".into()), "m".into()).is_err());
        // https con key: OK; localhost sin https (Ollama): OK
        assert!(ProviderConfig::new(ProviderKind::Custom, Some("https://x.example.com/v1".into()), Some("k".into()), "m".into()).is_ok());
        // check_model: vacio = sin chequeo; lista vacia con modelo = error
        assert!(check_model(&[], "").is_ok());
        assert!(check_model(&[], "pedido").is_err());
        assert!(check_model(&["a".into()], "b").is_err());
        assert!(check_model(&["a".into()], "a").is_ok());
        // Bypass HTTPS del reviewer: subdominios "localhost.*" no son loopback
        assert!(ProviderConfig::new(ProviderKind::Custom, Some("http://localhost.evil.example.com/v1".into()), Some("k".into()), "m".into()).is_err());
        assert!(ProviderConfig::new(ProviderKind::Custom, Some("http://127.0.0.1.evil.example.com/v1".into()), Some("k".into()), "m".into()).is_err());
        // Ollama con key explicita y base remota http: tambien en claro -> error
        assert!(ProviderConfig::new(ProviderKind::Ollama, Some("http://192.168.1.9:11434/v1".into()), Some("k".into()), "m".into()).is_err());
        // Loopback exacto (con puerto y userinfo tramposo) si pasa
        assert!(is_loopback_host("http://localhost:11434/v1"));
        assert!(is_loopback_host("http://127.0.0.1:11434/v1"));
        assert!(!is_loopback_host("http://user@localhost.evil.com/v1"));
        assert!(!is_loopback_host("https://openrouter.ai/api/v1"));
        assert!(is_loopback_host("http://[::1]:11434/v1"));
        // Bypass backslash del reviewer (ronda 3): url lo normaliza a '/', el
        // host real seria evil.example.com -> debe rechazarse, no ser loopback.
        assert!(!is_loopback_host("http://evil.example.com\\@localhost/v1"));
        assert!(ProviderConfig::new(ProviderKind::Custom, Some("http://evil.example.com\\@localhost/v1".into()), Some("k".into()), "m".into()).is_err());
        assert!(ProviderConfig::new(ProviderKind::Custom, Some("http://user:pass@localhost:11434/v1".into()), None, "m".into()).is_err());
    }
}
