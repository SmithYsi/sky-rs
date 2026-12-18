// Overlay fullscreen transparente + always-on-top con etiquetas UIA reales.
// Solo lectura + preview dry-run por número: cero clics reales, sin red.
// Escape cierra; F5/botón recarga UIA; Enter en la barra previsualiza.
use egui::{Area, Color32, Id, Painter, Pos2, Stroke, TextEdit, Vec2};
use skydive_clone::commands::Command;
use skydive_clone::safety::{gate, Mode, StopFlag, Verdict};

struct Etiqueta {
    index: usize,
    pos: Pos2,
    enabled: bool,
    is_password: bool,
    control_type: String,
}

struct Overlay {
    texto: String,
    etiquetas: Vec<Etiqueta>,
    error: Option<String>,
    mensaje: Option<String>,
    stop: StopFlag,
    /// Doble Escape real en <=600 ms detiene la sesion (Fase 7).
    esc: skydive_clone::watchdog::EscWatcher,
    deadline: skydive_clone::watchdog::SessionDeadline,
    barra_visible: bool,
    icono_pos: Pos2,
}

impl Overlay {
    fn nuevo() -> Self {
        let mut o = Self {
            texto: String::new(),
            etiquetas: Vec::new(),
            error: None,
            mensaje: None,
            stop: StopFlag::new(),
            esc: skydive_clone::watchdog::EscWatcher::new(),
            deadline: skydive_clone::watchdog::SessionDeadline::new(std::time::Duration::from_secs(15 * 60)),
            barra_visible: true,
            icono_pos: Pos2::new(30.0, 700.0),
        };
        o.refrescar();
        o
    }

    fn refrescar(&mut self) {
        // Los nombres ya vienen enmascarados de uia.rs; acá solo se usan
        // índice, punto y flags. No se procesa ningún nombre.
        match skydive_clone::uia::list_focused(40) {
            Ok(items) => {
                self.etiquetas = items
                    .iter()
                    .filter_map(|it| {
                        it.click_point.map(|(x, y)| Etiqueta {
                            index: it.index,
                            pos: Pos2::new(x as f32, y as f32),
                            enabled: it.enabled,
                            is_password: it.is_password,
                            control_type: it.control_type.clone(),
                        })
                    })
                    .collect();
                self.error = None;
                self.mensaje = None;
            }
            Err(e) => {
                self.etiquetas.clear();
                self.error = Some(e);
            }
        }
    }

    // Preview SOLO dry-run: arma el Click y lo pasa por gate; nunca ejecuta.
    fn previsualizar(&mut self) {
        let texto = std::mem::take(&mut self.texto);
        let Ok(n) = texto.trim().parse::<usize>() else {
            self.mensaje = Some(format!("no es un número: {}", texto.trim()));
            return;
        };
        let Some(e) = self.etiquetas.iter().find(|e| e.index == n) else {
            self.mensaje = Some(format!("no existe #{n}"));
            return;
        };
        if e.is_password {
            self.mensaje = Some("negado: campo contraseña".into());
            return;
        }
        if !e.enabled {
            self.mensaje = Some(format!("negado: deshabilitado #{n}"));
            return;
        }
        let (x, y, control_type) = (e.pos.x as i32, e.pos.y as i32, e.control_type.clone());
        let cmd = Command::Click { x, y, double: false };
        self.mensaje = Some(match gate(&cmd, Mode::DryRun, &self.stop) {
            Ok(Verdict::Allow) => format!("[dry-run] clicaría #{n} en ({x},{y}) '{control_type}'"),
            Ok(Verdict::Blocked(r)) => format!("Bloqueado: {r}"),
            Ok(Verdict::NeedsConfirm(r)) => format!("Requiere confirmación: {r}"),
            Err(err) => err,
        });
    }
}

impl Overlay {
    /// Ícono flotante (docs/ICON.md): círculo 44px con dos arcos = voz+salto.
    /// Dibujado con Painter, sin assets; color según modo real (dry-run cian).
    fn dibujar_icono(&mut self, ctx: &egui::Context) {
        Area::new(Id::unique("sky-icono"))
            .fixed_pos(self.icono_pos)
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                let (rect, resp) = ui.allocate_exact_size(Vec2::splat(44.0), egui::Sense::click_and_drag());
                // ICON.md: cian=dry-run, gris=detenido (ámbar sería live real).
                let color = if self.stop.stopped() {
                    Color32::from_hex("#94A3B8").unwrap_or(Color32::GRAY)
                } else {
                    Color32::from_hex("#5EEAD4").unwrap_or(Color32::CYAN)
                };
                let p: Painter = ui.painter().clone();
                p.circle_filled(rect.center(), 22.0, Color32::from_rgba_premultiplied(15, 23, 42, 217));
                p.circle_stroke(rect.center(), 22.0, Stroke::new(1.0, color));
                p.circle_stroke(rect.center(), 12.0, Stroke::new(2.0, color));
                p.line_segment([rect.center() + Vec2::new(-5.0, 6.0), rect.center() + Vec2::new(5.0, 6.0)], Stroke::new(2.0, color));
                if resp.dragged() {
                    self.icono_pos += resp.drag_delta();
                }
                if resp.double_clicked() {
                    self.stop.stop();
                    self.mensaje = Some("STOP: tarea detenida".into());
                } else if resp.clicked() {
                    self.barra_visible = !self.barra_visible;
                }
                resp.on_hover_text("sky-rs · dry-run (Enter = número, F5 = actualizar)");
            });
    }
}

impl eframe::App for Overlay {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            // 1er Escape: arma; 2do en <=600ms: Stop real. Cerrar siempre.
            let now = std::time::Instant::now();
            let (state, expired) = skydive_clone::watchdog::check_both(
                &mut self.esc, &self.deadline, || now,
            );
            if state == skydive_clone::watchdog::EscState::Stopped || expired {
                if !self.stop.stopped() { self.stop.stop(); }
                self.mensaje = Some("STOP: doble Escape / timeout".into());
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        if ctx.input(|i| i.key_pressed(egui::Key::F5)) {
            self.refrescar();
        }

        let mut actualizar = false;
        let mut enviar = false;
        self.dibujar_icono(&ctx);
        if self.barra_visible {
        Area::new(Id::unique("barra"))
            .fixed_pos(Pos2::new(8.0, 8.0))
            .order(egui::Order::Foreground)
            .show(&ctx, |ui| {
                ui.horizontal(|ui| {
                    let resp = ui.add(TextEdit::singleline(&mut self.texto).hint_text("número + Enter"));
                    if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                        enviar = true;
                    }
                    ui.label("DRY-RUN");
                    if ui.button("Actualizar (F5)").clicked() {
                        actualizar = true;
                    }
                });
                if let Some(m) = &self.mensaje {
                    ui.label(m);
                }
                if let Some(e) = &self.error {
                    ui.colored_label(Color32::RED, e);
                }
            });
        }
        if enviar {
            self.previsualizar();
        }
        if actualizar {
            self.refrescar();
        }

        for et in &self.etiquetas {
            Area::new(Id::unique(("etiqueta", et.index)))
                .fixed_pos(et.pos)
                .order(egui::Order::Foreground)
                .show(&ctx, |ui| {
                    ui.label(format!("{}", et.index));
                });
        }
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }
}

fn main() -> eframe::Result<()> {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_transparent(true)
            .with_always_on_top()
            .with_fullscreen(true)
            .with_decorations(false),
        ..Default::default()
    };
    eframe::run_native("overlay-spike", options, Box::new(|_cc| Ok(Box::new(Overlay::nuevo()))))
}
