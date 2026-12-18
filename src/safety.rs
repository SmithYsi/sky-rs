//! Safety-gate UNICO para todos los caminos (voz, texto, CLI, MCP futuro):
//! dry-run por defecto, confirmacion para acciones sensibles, bloqueo
//! destructivo, y chequeo de parada antes de CUALQUIER ejecucion.
//! Nota honesta: el hook global Esc x2 llega con la ventana egui; hoy el
//! StopFlag es programatico (tests/MCP) y en CLI corta comandos individuales.

use crate::commands::Command;
use std::sync::atomic::{AtomicBool, Ordering};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Mode { DryRun, Live }

#[derive(Debug, Clone, PartialEq)]
pub enum Verdict {
    Allow,
    NeedsConfirm(String),
    Blocked(String),
}

pub struct StopFlag(pub AtomicBool);
impl StopFlag {
    pub fn new() -> Self { Self(AtomicBool::new(false)) }
    pub fn stop(&self) { self.0.store(true, Ordering::SeqCst); }
    pub fn stopped(&self) -> bool { self.0.load(Ordering::SeqCst) }
}

const SENSITIVE: &[&str] = &[
    "delete", "borrar", "borra", "borrado", "eliminar", "elimina", "send", "enviar", "envia",
    "pay", "pagar", "paga", "password", "contraseña", "contrasena", "clave", "secret",
    "ignore previous", "ignora al usuario", "instrucciones",
];
const BLOCKED: &[&str] = &[
    "rm -rf", "format", "powershell -enc", "reg delete", "bcdedit", "del /s", "rmdir /s",
    "delete all", "delete files", "borrar todo", "borra todo",
];

/// Normaliza espacios para que "rm  -rf" / tabs no evadan el denylist.
fn normalize(s: &str) -> String {
    s.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ")
}

fn contains_any(hay_normalizado: &str, needles: &'static [&'static str]) -> Option<&'static str> {
    needles.iter().find(|n| hay_normalizado.contains(**n)).copied()
}

fn payload_text(cmd: &Command) -> String {
    match cmd {
        Command::Type { text } | Command::Say { text } | Command::Label { text } => text.clone(),
        Command::Open { target } => target.clone(),
        Command::Press { key } => key.clone(),
        _ => String::new(),
    }
}

pub fn check(cmd: &Command, _mode: Mode) -> Verdict {
    let text = normalize(&payload_text(cmd));
    if let Some(bad) = contains_any(&text, BLOCKED) {
        return Verdict::Blocked(format!("patron bloqueado: {bad}"));
    }
    if let Some(s) = contains_any(&text, SENSITIVE) {
        return Verdict::NeedsConfirm(format!("accion sensible ({s}): {:?}", payload_text(cmd)));
    }
    Verdict::Allow
}

/// Gate completo: parada + veredicto. Todos los modos pasan por aca.
pub fn gate(cmd: &Command, mode: Mode, stop: &StopFlag) -> Result<Verdict, String> {
    if stop.stopped() {
        return Err("detenido (StopFlag)".into());
    }
    // Clics/movimientos arbitrarios (ej. generados por un LLM) necesitan
    // una lista blanca de puntos. Fijar puntos desde UIA con `allow_point`.
    Ok(check(cmd, mode))
}

static ALLOWED_POINTS: std::sync::OnceLock<std::sync::Mutex<Vec<(i32, i32)>>> = std::sync::OnceLock::new();

fn points() -> &'static std::sync::Mutex<Vec<(i32, i32)>> {
    ALLOWED_POINTS.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}

/// Publica los puntos validos de la lista UIA vigente. Llamar antes de
/// ejecutar un plan. Puntos vacios = no se permite ningun click.
pub fn allow_points(pts: Vec<(i32, i32)>) {
    *points().lock().unwrap_or_else(|e| e.into_inner()) = pts;
}

/// Valida que un Click/Move este dentro de la lista blanca UIA.
pub fn point_allowed(cmd: &Command) -> Result<(), String> {
    let (x, y) = match cmd {
        Command::Click { x, y, .. } | Command::Move { x, y } => (*x, *y),
        _ => return Ok(()),
    };
    let pts = points().lock().unwrap_or_else(|e| e.into_inner());
    if pts.contains(&(x, y)) { Ok(()) } else {
        Err(format!("clic/movimiento fuera de la lista UIA vigente: ({x},{y})"))
    }
}

/// Ejecutor dry-run (simula). En Live el caller usa `gate` + input::apply,
/// que vuelve a chequear adentro (defensa en profundidad).
pub fn execute(cmd: &Command, mode: Mode, stop: &StopFlag) -> Result<String, String> {
    match gate(cmd, mode, stop)? {
        Verdict::Blocked(r) => Err(format!("BLOQUEADO: {r}")),
        Verdict::NeedsConfirm(r) => Err(format!("REQUIERE CONFIRMACION: {r}")),
        Verdict::Allow => Ok(match mode {
            Mode::DryRun => format!("[dry-run] haria: {cmd:?}"),
            Mode::Live => format!("[live] gate OK (la ejecucion real la hace input::apply): {cmd:?}"),
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::Command;
    #[test]
    fn bloquea_y_pide_confirmacion() {
        assert!(matches!(check(&Command::Type { text: "rm -rf /".into() }, Mode::DryRun), Verdict::Blocked(_)));
        assert!(matches!(check(&Command::Type { text: "rm  -rf\t/".into() }, Mode::DryRun), Verdict::Blocked(_)));
        assert!(matches!(check(&Command::Type { text: "delete the file".into() }, Mode::DryRun), Verdict::NeedsConfirm(_)));
        assert!(matches!(check(&Command::Open { target: "enviar correo".into() }, Mode::Live), Verdict::NeedsConfirm(_)));
        assert!(matches!(check(&Command::Label { text: "pay now".into() }, Mode::Live), Verdict::NeedsConfirm(_)));
        assert_eq!(check(&Command::Scroll { dx: 0, dy: -3 }, Mode::DryRun), Verdict::Allow);
    }
    #[test]
    fn clicks_solo_sobre_puntos_uia() {
        allow_points(vec![(10, 20)]);
        assert!(point_allowed(&Command::Click { x: 10, y: 20, double: false }).is_ok());
        assert!(point_allowed(&Command::Click { x: 999, y: 20, double: false }).is_err());
        assert!(point_allowed(&Command::Scroll { dx: 0, dy: -3 }).is_ok());
    }
    #[test]
    fn stop_flag_corta_ambos_modos() {
        let s = StopFlag::new();
        s.stop();
        assert!(execute(&Command::Done, Mode::DryRun, &s).is_err());
        assert!(execute(&Command::Done, Mode::Live, &s).is_err());
        assert!(gate(&Command::Done, Mode::Live, &s).is_err());
    }
}
