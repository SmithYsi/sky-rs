//! Servidor MCP stdio local. Superficie MINIMA: solo 4 tools de solo lectura
//! o simulacion. Nunca ejecuta input real, nunca toca shell/archivos/red.
//! shortcut: JSON-RPC propio, migrar a rmcp cuando estabilice (3.16.0 exige
//! edition 2024 + tokio/schemars; este crate es sync y edition 2021).

use crate::{capture, commands::Command, safety, uia};
use serde_json::{json, Value};
use std::io::{self, BufRead, Write};

const TOOLS: [&str; 4] = ["elements", "screenshot_info", "preview_click", "speak"];

fn ok(id: Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

fn err(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn text_result(text: String) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

fn tool_defs() -> Value {
    json!({
        "tools": [
            { "name": "elements", "description": "Lista controles de la ventana con foco (UIA).",
              "inputSchema": { "type": "object", "properties": { "max": { "type": "integer", "minimum": 1, "maximum": 500 } }, "additionalProperties": false } },
            { "name": "screenshot_info", "description": "Ancho/alto/bytes del PNG del monitor primario; NUNCA devuelve la imagen.",
              "inputSchema": { "type": "object", "properties": {}, "additionalProperties": false } },
            { "name": "preview_click", "description": "Simula (dry-run) el clic sobre un indice de elements.",
              "inputSchema": { "type": "object", "properties": { "index": { "type": "integer", "minimum": 0 } }, "required": ["index"], "additionalProperties": false } },
            { "name": "speak", "description": "Eco del mensaje para el overlay; sin TTS real.",
              "inputSchema": { "type": "object", "properties": { "message": { "type": "string", "minLength": 1, "maxLength": 2000 } }, "required": ["message"], "additionalProperties": false } }
        ]
    })
}

fn str_arg(args: &Value, key: &str) -> Result<String, String> {
    args.get(key).and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| format!("'{key}' debe ser string"))
}

fn uint_arg(args: &Value, key: &str, max: usize) -> Result<usize, String> {
    // as_u64 descarta negativos y fraccionarios; rechazamos tipo distinto.
    let n = args.get(key).and_then(Value::as_u64)
        .ok_or_else(|| format!("'{key}' debe ser entero >= 0"))?;
    let n = usize::try_from(n).map_err(|_| format!("'{key}' fuera de rango"))?;
    if n > max { return Err(format!("'{key}' excede el maximo {max}")); }
    Ok(n)
}

fn no_extra(args: &Value, allowed: &[&str]) -> Result<(), String> {
    match args {
        Value::Object(map) => {
            if map.keys().any(|k| !allowed.contains(&k.as_str())) {
                Err("argumentos no permitidos".into())
            } else { Ok(()) }
        }
        _ => Err("'arguments' debe ser objeto".into()),
    }
}

/// Todas las tools pasan por safety en Mode::DryRun: el mode del cliente se ignora.
fn call_tool(name: &str, args: &Value) -> Result<Value, String> {
    let stop = safety::StopFlag::new();
    match name {
        "elements" => {
            no_extra(args, &["max"])?;
            let max = match args.get("max") {
                None => 100,
                Some(_) => uint_arg(args, "max", 500)?,
            };
            if max == 0 { return Err("'max' debe ser >= 1".into()); }
            let items = uia::list_focused(max)?;
            // gate sobre la lista completa: un StopFlag detenido bloquea la tool.
            safety::gate(&Command::Done, safety::Mode::DryRun, &stop)?;
            // NUNMAS nombre: es dato no confiable (inyeccion/secretos).
            // Formato MCP estandar (content[].text) para que OpenCode lo lea.
            let elements: Vec<Value> = items.iter().map(|i| json!({
                "index": i.index,
                "control_type": i.control_type,
                "click_point": i.click_point,
                "enabled": i.enabled,
                "is_password": i.is_password,
            })).collect();
            Ok(text_result(serde_json::to_string(&elements).unwrap_or_default()))
        }
        "screenshot_info" => {
            no_extra(args, &[])?;
            safety::gate(&Command::Done, safety::Mode::DryRun, &stop)?;
            let s = capture::capture_primary_png()?;
            // Solo metadata: el PNG (s.png) NUNCA sale del proceso.
            Ok(text_result(format!("{}x{} — {} bytes PNG (imagen NO incluida)", s.width, s.height, s.png.len())))
        }
        "preview_click" => {
            no_extra(args, &["index", "max"])?;
            let index = uint_arg(args, "index", usize::MAX)?;
            let max = match args.get("max") {
                None => 100,
                Some(_) => uint_arg(args, "max", 500)?,
            };
            if max == 0 { return Err("'max' debe ser >= 1".into()); }
            let items = uia::list_focused(max)?;
            let cmd = uia::click_command_for(&items, index)?;
            let verdict = safety::gate(&cmd, safety::Mode::DryRun, &stop)?;
            Ok(text_result(format!("{verdict:?} -> {cmd:?}")))
        }
        "speak" => {
            no_extra(args, &["message"])?;
            let message = str_arg(args, "message")?;
            if message.is_empty() || message.chars().count() > 2000 {
                return Err("'message' debe tener entre 1 y 2000 caracteres".into());
            }
            let cmd = Command::Say { text: message.clone() };
            let verdict = safety::gate(&cmd, safety::Mode::DryRun, &stop)?;
            Ok(text_result(format!("{verdict:?} -> eco: {message}")))
        }
        other => Err(format!("tool desconocida: {other}")),
    }
}

/// Maneja un request JSON-RPC (una linea). Sin stdio: testeable y determinista.
pub fn handle_request(line: &str) -> String {
    let v: Value = match serde_json::from_str(line) {
        Ok(v) => v,
        Err(e) => return err(Value::Null, -32700, &format!("JSON invalido: {e}")).to_string(),
    };
    let id = v.get("id").cloned().unwrap_or(Value::Null);
    if v.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return err(id, -32600, "jsonrpc debe ser '2.0'").to_string();
    }
    let method = match v.get("method").and_then(Value::as_str) {
        Some(m) => m,
        None => return err(id, -32600, "falta 'method'").to_string(),
    };
    match method {
        "initialize" => ok(id, json!({
            "protocolVersion": "2025-06-18",
            "capabilities": { "tools": {} },
            "serverInfo": { "name": "skydive-clone-mcp", "version": "0.1.0" }
        })).to_string(),
        "tools/list" => ok(id, tool_defs()).to_string(),
        "tools/call" => {
            let name = match v.get("params").and_then(|p| p.get("name")).and_then(Value::as_str) {
                Some(n) if TOOLS.contains(&n) => n,
                Some(n) => return err(id, -32602, &format!("tool no expuesta: {n}")).to_string(),
                None => return err(id, -32602, "falta 'params.name'").to_string(),
            };
            let args = v.get("params").and_then(|p| p.get("arguments")).cloned().unwrap_or(json!({}));
            match call_tool(name, &args) {
                Ok(r) => ok(id, r).to_string(),
                Err(e) => err(id, -32602, &e).to_string(),
            }
        }
        "notifications/initialized" | "notifications/cancelled" => String::new(),
        other => err(id, -32601, &format!("metodo no soportado: {other}")).to_string(),
    }
}

/// Bucle stdio: una linea JSON por request, una linea JSON por respuesta.
pub fn serve() -> io::Result<()> {
    let stdin = io::stdin();
    let mut stdout = io::stdout().lock();
    for line in stdin.lock().lines() {
        let line = line?;
        if line.trim().is_empty() { continue; }
        let response = handle_request(&line);
        if !response.is_empty() {
            writeln!(stdout, "{response}")?;
            stdout.flush()?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tools_list_devuelve_solo_cuatro_tools() {
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#,
        )).unwrap();
        let names: Vec<&str> = r["result"]["tools"].as_array().unwrap()
            .iter().map(|t| t["name"].as_str().unwrap()).collect();
        assert_eq!(names, vec!["elements", "screenshot_info", "preview_click", "speak"]);
        assert_eq!(r["id"], 1);
    }

    #[test]
    fn tools_call_argumentos_invalidos_no_ejecuta() {
        // index negativo: se rechaza en validacion, antes de tocar UIA/safety.
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"preview_click","arguments":{"index":-1}}}"#,
        )).unwrap();
        assert_eq!(r["error"]["code"], -32602);
        assert!(r["error"]["message"].as_str().unwrap().contains("index"));
        assert!(r.get("result").is_none());

        // Tipo incorrecto y tool no expuesta tambien fallan sin ejecutar.
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"speak","arguments":{"message":42}}}"#,
        )).unwrap();
        assert_eq!(r["error"]["code"], -32602);
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"shell","arguments":{}}}"#,
        )).unwrap();
        assert_eq!(r["error"]["code"], -32602);
    }

    #[test]
    fn results_son_contenido_mcp_y_sin_nombres() {
        // Bug detectado en vivo: OpenCode/Code Mode no interpretaba un
        // `result` crudo; debe ser content[].text (MCP estandar).
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":7,"method":"tools/call","params":{"name":"screenshot_info","arguments":{}}}"#,
        )).unwrap();
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(text.contains("PNG"), "text: {text}");
        assert!(r["result"]["bytes"].is_null(), "no debe haber JSON crudo");
        // La tool elements NUNCA expone el name (dato no confiable).
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":8,"method":"tools/call","params":{"name":"elements","arguments":{"max":5}}}"#,
        )).unwrap();
        let text = r["result"]["content"][0]["text"].as_str().unwrap();
        assert!(!text.contains("\"name\""), "elements filtro nombre: {text}");
        assert!(text.contains("control_type"));
    }

    #[test]
    fn initialize_y_mode_live_ignorado() {
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":5,"method":"initialize","params":{"capabilities":{}}}"#,
        )).unwrap();
        assert_eq!(r["result"]["serverInfo"]["name"], "skydive-clone-mcp");
        // Un cliente que pide live no cambia nada: la tool no acepta 'mode'.
        let r: Value = serde_json::from_str(&handle_request(
            r#"{"jsonrpc":"2.0","id":6,"method":"tools/call","params":{"name":"speak","arguments":{"message":"hola","mode":"live"}}}"#,
        )).unwrap();
        assert_eq!(r["error"]["code"], -32602);
    }
}
