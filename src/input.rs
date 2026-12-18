//! Ejecutor real de entrada (enigo -> SendInput en Windows).
//! `apply` vuelve a pasar el safety-gate SIEMPRE (defensa en profundidad):
//! ningun caller puede saltearlo llamando directo.

use crate::commands::Command;
use crate::safety::{Mode, StopFlag, Verdict};
use enigo::{Button, Coordinate, Direction, Enigo, Keyboard, Mouse, Settings};

pub struct LiveInput(Enigo);

impl LiveInput {
    pub fn new() -> Result<Self, String> {
        Enigo::new(&Settings::default())
            .map(LiveInput)
            .map_err(|e| format!("input no disponible: {e}"))
    }

    pub fn apply(&mut self, cmd: &Command, stop: &StopFlag) -> Result<String, String> {
        crate::safety::point_allowed(cmd)?;
        match crate::safety::gate(cmd, Mode::Live, stop)? {
            Verdict::Allow => {}
            Verdict::NeedsConfirm(r) => return Err(format!("REQUIERE CONFIRMACION: {r}")),
            Verdict::Blocked(r) => return Err(format!("BLOQUEADO: {r}")),
        }
        let e = &mut self.0;
        match cmd {
            Command::Move { x, y } => {
                e.move_mouse(*x, *y, Coordinate::Abs).map_err(err)?;
                Ok("move".into())
            }
            Command::Click { x, y, double } => {
                e.move_mouse(*x, *y, Coordinate::Abs).map_err(err)?;
                e.button(Button::Left, Direction::Click).map_err(err)?;
                if *double { e.button(Button::Left, Direction::Click).map_err(err)?; }
                Ok("click".into())
            }
            Command::Scroll { dx, dy } => {
                if *dy != 0 { e.scroll(*dy, enigo::Axis::Vertical).map_err(err)?; }
                if *dx != 0 { e.scroll(*dx, enigo::Axis::Horizontal).map_err(err)?; }
                Ok("scroll".into())
            }
            Command::Type { text } => {
                e.text(text).map_err(err)?;
                Ok("type".into())
            }
            other => Err(format!("comando aun no soportado en live (Fase 1): {other:?}")),
        }
    }
}

fn err(e: impl std::fmt::Display) -> String { format!("input fallo: {e}") }
