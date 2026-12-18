//! Parada de emergencia: doble Escape en <=600 ms y deadline de sesion.
//! shortcut: hook global nativo pendiente; el overlay reporta Escape al watchdog.
//! No registra otras teclas: solo recibe `press(now)` desde el overlay.

use std::time::{Duration, Instant};

pub const ESC_WINDOW: Duration = Duration::from_millis(600);
pub const SESSION_MAX: Duration = Duration::from_secs(15 * 60);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EscState { Armed, Stopped }

/// Detecta dos pulsaciones de Escape dentro de la ventana.
pub struct EscWatcher {
    first: Option<Instant>,
}

impl EscWatcher {
    pub fn new() -> Self { Self { first: None } }

    /// Devuelve el estado tras la pulsacion en `now`.
    pub fn press(&mut self, now: Instant) -> EscState {
        match self.first {
            Some(t) if now.duration_since(t) <= ESC_WINDOW => {
                self.first = None;
                EscState::Stopped
            }
            // Fuera de ventana: reinicia la marca, no detiene.
            _ => { self.first = Some(now); EscState::Armed }
        }
    }

    pub fn reset(&mut self) { self.first = None; }

    pub fn is_armed(&self) -> bool { self.first.is_some() }
}

impl Default for EscWatcher { fn default() -> Self { Self::new() } }

/// Timeout de sesion: expira tras `max` desde `start(now)`.
pub struct SessionDeadline {
    started: Option<Instant>,
    max: Duration,
}

impl SessionDeadline {
    pub fn new(max: Duration) -> Self { Self { started: None, max } }

    pub fn start(&mut self, now: Instant) { self.started = Some(now); }

    pub fn expired(&self, now: Instant) -> bool {
        self.started.is_some_and(|t| now.duration_since(t) >= self.max)
    }

    /// Tiempo restante; cero si expiro o no hay sesion iniciada.
    pub fn remaining(&self, now: Instant) -> Duration {
        match self.started {
            Some(t) => self.max.saturating_sub(now.duration_since(t)),
            None => Duration::ZERO,
        }
    }
}

/// Evalua ambas condiciones con un unico reloj inyectable.
pub fn check_both<F: Fn() -> Instant>(
    watcher: &mut EscWatcher,
    deadline: &SessionDeadline,
    now: F,
) -> (EscState, bool) {
    if deadline.expired(now()) {
        return (EscState::Stopped, true);
    }
    (watcher.press(now()), false)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    struct Clock { t: Instant }
    impl Clock {
        fn new() -> Self { Self { t: Instant::now() } }
        fn advance(&mut self, ms: u64) -> Instant {
            self.t += Duration::from_millis(ms);
            self.t
        }
    }

    #[test]
    fn doble_escape_dentro_de_ventana_detiene() {
        let mut c = Clock::new();
        let mut w = EscWatcher::new();
        assert_eq!(w.press(c.t), EscState::Armed);
        assert_eq!(w.press(c.advance(599)), EscState::Stopped);
    }

    #[test]
    fn escape_fuera_de_ventana_reinicia_sin_detener() {
        let mut c = Clock::new();
        let mut w = EscWatcher::new();
        w.press(c.t);
        assert_eq!(w.press(c.advance(601)), EscState::Armed);
        assert!(w.is_armed());
        assert_eq!(w.press(c.advance(100)), EscState::Stopped);
    }

    #[test]
    fn reset_desarma_y_ventana_exacta_es_valida() {
        let mut c = Clock::new();
        let mut w = EscWatcher::new();
        w.press(c.t);
        w.reset();
        assert!(!w.is_armed());
        w.press(c.t);
        assert_eq!(w.press(c.advance(600)), EscState::Stopped);
    }

    #[test]
    fn deadline_expira_y_remaining_baja_lineal() {
        let mut c = Clock::new();
        let mut d = SessionDeadline::new(Duration::from_secs(15 * 60));
        assert_eq!(d.remaining(c.t), Duration::ZERO);
        d.start(c.t);
        assert_eq!(d.remaining(c.t), Duration::from_secs(15 * 60));
        assert!(!d.expired(c.advance(1000)));
        assert!(d.remaining(c.t) < Duration::from_secs(15 * 60));
        assert!(d.expired(c.advance(15 * 60 * 1000)));
        assert_eq!(d.remaining(c.t), Duration::ZERO);
    }

    #[test]
    fn deadline_gana_a_la_doble_pulsacion() {
        let mut c = Clock::new();
        let mut w = EscWatcher::new();
        let mut d = SessionDeadline::new(Duration::from_secs(15 * 60));
        w.press(c.t);
        d.start(c.t);
        let futuro = c.advance(15 * 60 * 1000);
        let (state, expired) = check_both(&mut w, &d, || futuro);
        assert_eq!(state, EscState::Stopped);
        assert!(expired);
    }
}
