//! Protocolo de comandos del planner: una orden por linea, texto plano.

#[derive(Debug, Clone, PartialEq)]
pub enum Command {
    Move { x: i32, y: i32 },
    Click { x: i32, y: i32, double: bool },
    Scroll { dx: i32, dy: i32 },
    Type { text: String },
    Press { key: String },
    Wait { ms: u64 },
    Open { target: String },
    Say { text: String },
    Label { text: String },
    Done,
}

/// Parte "verbo resto" sobre el ORIGINAL (nunca indices de la copia en
/// minuscula). Devuelve None si no hay separador whitespace.
fn split_verb(input: &str) -> Option<(&str, &str)> {
    let input = input.trim();
    let idx = input.find(char::is_whitespace)?;
    let (verb, rest) = input.split_at(idx);
    Some((verb, rest.trim()))
}

/// Comandos locales sin IA (algunas frases en espanol). Una sola linea.
pub fn local_builtin(input: &str) -> Option<Command> {
    if input.contains(['\n', '\r']) { return None; }
    let t = input.trim().to_lowercase();
    match t.as_str() {
        "scroll down" | "baja" | "bajar" | "desplázate hacia abajo" | "desplazate hacia abajo" => {
            Some(Command::Scroll { dx: 0, dy: -3 })
        }
        "scroll up" | "sube" | "subir" | "desplázate hacia arriba" | "desplazate hacia arriba" => {
            Some(Command::Scroll { dx: 0, dy: 3 })
        }
        "next tab" | "pestaña siguiente" | "siguiente pestaña" => Some(Command::Press { key: "ctrl+Tab".into() }),
        _ => {
            let (verb, rest) = split_verb(input)?;
            if rest.is_empty() { return None; }
            match verb.to_lowercase().as_str() {
                "label" | "etiqueta" => Some(Command::Label { text: rest.to_string() }),
                "open" | "abrir" => Some(Command::Open { target: rest.to_string() }),
                _ => None,
            }
        }
    }
}

fn non_empty(rest: &str, verb: &str) -> Result<String, String> {
    if rest.is_empty() { Err(format!("{verb} requiere texto")) } else { Ok(rest.to_string()) }
}

/// Parsea una linea del modelo: `click 100 200`, `type hola`, `press enter`...
pub fn parse_line(line: &str) -> Result<Command, String> {
    if line.contains(['\n', '\r']) { return Err("multilinea no permitida: una orden por linea".into()); }
    let line = line.trim();
    if line.is_empty() || line.starts_with('#') {
        return Err("linea vacia".into());
    }
    let (verb_raw, rest) = split_verb(line).unwrap_or((line, ""));
    let verb = verb_raw.to_lowercase();
    let nums = |s: &str, n: usize| -> Result<Vec<i32>, String> {
        let v: Vec<i32> = s.split_whitespace().map(|p| p.parse::<i32>()).collect::<Result<_, _>>()
            .map_err(|_| format!("coordenadas invalidas: {s}"))?;
        if v.len() != n { return Err(format!("se esperaban exactamente {n} numeros en: {line}")); }
        if v.iter().any(|c| !(0..=10000).contains(c)) { return Err(format!("coordenada fuera de rango (0..=10000): {s}")); }
        Ok(v)
    };
    Ok(match verb.as_str() {
        "move" => { let v = nums(rest, 2)?; Command::Move { x: v[0], y: v[1] } }
        "click" => { let v = nums(rest, 2)?; Command::Click { x: v[0], y: v[1], double: false } }
        "double" => { let v = nums(rest, 2)?; Command::Click { x: v[0], y: v[1], double: true } }
        "scroll" => {
            // Scroll con signo: rango propio, NO el de coordenadas de mouse.
            let v: Vec<i32> = rest.split_whitespace().map(|p| p.parse::<i32>()).collect::<Result<_, _>>()
                .map_err(|_| format!("scroll invalido: {rest}"))?;
            if v.len() != 2 || v.iter().any(|c| !(-100..=100).contains(c)) {
                return Err(format!("scroll requiere dx dy en -100..=100: {rest}"));
            }
            Command::Scroll { dx: v[0], dy: v[1] }
        }
        "type" => Command::Type { text: non_empty(rest, "type")? },
        "press" => Command::Press { key: non_empty(rest, "press")? },
        "wait" => Command::Wait { ms: rest.parse().map_err(|_| "wait requiere ms".to_string())? },
        "open" => Command::Open { target: non_empty(rest, "open")? },
        "say" => Command::Say { text: non_empty(rest, "say")? },
        "done" if rest.is_empty() => Command::Done,
        "done" => return Err("done no lleva argumentos".into()),
        other => return Err(format!("comando desconocido: {other}")),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parsea_click_y_type() {
        assert_eq!(parse_line("click 100 200").unwrap(), Command::Click { x: 100, y: 200, double: false });
        assert_eq!(parse_line("type hola mundo").unwrap(), Command::Type { text: "hola mundo".into() });
        assert!(parse_line("borrar todo").is_err());
    }
    #[test]
    fn builtin_espanol_sin_ia() {
        assert_eq!(local_builtin("baja"), Some(Command::Scroll { dx: 0, dy: -3 }));
        assert_eq!(local_builtin("abrir Descargas"), Some(Command::Open { target: "Descargas".into() }));
        assert_eq!(local_builtin("abrir\tDescargas"), Some(Command::Open { target: "Descargas".into() }));
        assert_eq!(local_builtin("etiqueta İHola"), Some(Command::Label { text: "İHola".into() }));
        assert_eq!(local_builtin("abrir Foo\nclick 1 2"), None);
    }
    #[test]
    fn estricto_del_reviewer() {
        assert!(parse_line("click\t100\t200").is_ok());
        assert!(parse_line("click 100 200 999").is_err());
        assert!(parse_line("click -9999 10").is_err());
        assert!(parse_line("type").is_err());
        assert!(parse_line("press").is_err());
        assert!(parse_line("done extra").is_err());
        assert!(parse_line("click 1 2\ntype x").is_err());
        assert_eq!(parse_line("scroll 0 -3").unwrap(), Command::Scroll { dx: 0, dy: -3 });
        assert_eq!(parse_line("scroll -3 0").unwrap(), Command::Scroll { dx: -3, dy: 0 });
        assert!(parse_line("scroll 0 -101").is_err());
    }
}
