use skydive_clone::provider::{ProviderConfig, ProviderKind};
use skydive_clone::safety::{Mode, StopFlag};
use skydive_clone::{capture, commands, input, mcp, planner, provider, safety, uia, voice, watchdog};

fn flag<'a>(args: &'a [String], name: &str) -> Option<&'a str> {
    args.windows(2).find(|w| w[0] == name).map(|w| w[1].as_str())
}
fn has(args: &[String], name: &str) -> bool { args.iter().any(|a| a == name) }

fn cfg_from_args(args: &[String]) -> Result<ProviderConfig, String> {
    let kind_s = flag(args, "--provider").unwrap_or("ollama");
    let kind = ProviderKind::parse(kind_s)?;
    let key = flag(args, "--key").map(str::to_string)
        .or_else(|| std::env::var("OPENROUTER_API_KEY").ok().filter(|_| kind == ProviderKind::OpenRouter))
        .or_else(|| std::env::var("NVIDIA_API_KEY").ok().filter(|_| kind == ProviderKind::Nvidia));
    let model = flag(args, "--model").unwrap_or("").to_string();
    ProviderConfig::new(kind, flag(args, "--base-url").map(str::to_string), key, model)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cmd = args.first().map(String::as_str).unwrap_or("doctor");
    match cmd {
        "doctor" => {
            println!("skydive-clone v0.1.0 (Fase 1: nucleo, dry-run)");
            println!("OS: {}", std::env::consts::OS);
            println!("Uso:");
            println!("  run [--live] --text \"<orden o comando>\"   (por defecto: dry-run, no toca nada)");
            println!("  shot                                                captura PNG en memoria (no guarda archivo)");
            println!("  elements [--max N]                                lista controles de la ventana con foco (UIA, solo lectura)");
            println!("  click-num N [--live]                            clic en el control N de la lista (dry-run salvo --live)");
            println!("  plan --text \"<instruccion>\" [--provider P] [--model M] [--live]");
            println!("                                                     planner LLM -> pasos, gateados antes de ejecutar");
            println!("  connect --provider openrouter|nvidia|ollama|custom [--base-url U] [--key K] [--model M]");
            println!("  voice-check --file <wav>                          valida WAV local 16k/mono/16bit (sin inferencia)");
            println!("  mcp-serve                                        servidor MCP stdio para OpenCode (solo dry-run)");
            println!("  watchdog-demo <ms>...                            simula Escape en esos ms y muestra el estado (Fase 7)");
            println!("Parada de emergencia (Fase 7): doble Escape en <=600 ms o timeout de 15 min detiene la sesion.");
            println!("Ejemplos: \"baja\", \"abrir Descargas\", \"click 100 200\", \"type hola\"");
        }
        "connect" => match cfg_from_args(&args) {
            Err(e) => { eprintln!("Config invalida: {e}"); std::process::exit(2); }
            Ok(cfg) => match provider::test_connect(&cfg) {
                Ok(models) => {
                    println!("OK conectado a {} — {} modelos visibles", cfg.base_url, models.len());
                    if cfg.model.is_empty() { println!("(sin --model: elegi uno de la lista del proveedor)"); }
                }
                Err(e) => { eprintln!("{e}"); std::process::exit(1); }
            },
        },
        "run" => {
            let mode = if has(&args, "--live") { Mode::Live } else { Mode::DryRun };
            let text = match flag(&args, "--text") {
                Some(t) => t.to_string(),
                None => { eprintln!("falta --text \"<orden>\""); std::process::exit(2); }
            };
            let stop = StopFlag::new();
            // Distinguir "sin comando" (lo resuelve el planner en Fase 2) de
            // "comando invalido" (error visible, exit 2).
            const VERBS: &[&str] = &["move", "click", "double", "scroll", "type", "press", "wait", "open", "say", "done", "label", "etiqueta", "abrir"];
            let primera = text.split_whitespace().next().unwrap_or("").to_lowercase();
            let command = commands::local_builtin(&text).or_else(|| match commands::parse_line(&text) {
                Ok(c) => Some(c),
                Err(e) if VERBS.contains(&primera.as_str()) => {
                    eprintln!("Comando invalido: {e}");
                    std::process::exit(2);
                }
                Err(_) => None,
            });
            match command {
                Some(c) => {
                    let result = match mode {
                        Mode::DryRun => safety::execute(&c, mode, &stop),
                        Mode::Live => match safety::gate(&c, mode, &stop) {
                            Ok(safety::Verdict::Allow) => match input::LiveInput::new() {
                                Ok(mut li) => li.apply(&c, &stop),
                                Err(e) => Err(e),
                            },
                            Ok(safety::Verdict::NeedsConfirm(r)) => Err(format!("REQUIERE CONFIRMACION: {r}")),
                            Ok(safety::Verdict::Blocked(r)) => Err(format!("BLOQUEADO: {r}")),
                            Err(e) => Err(e),
                        },
                    };
                    match result {
                        Ok(msg) => println!("{msg}"),
                        Err(e) => { eprintln!("{e}"); std::process::exit(1); }
                    }
                }
                None => {
                    println!("Sin comando local para: {text:?}");
                    println!("En Fase 1 solo hay builtin/parser. El planner con modelo (OpenRouter/Ollama/NVIDIA o MCP OpenCode) llega en Fase 2.");
                }
            }
        }
        "shot" => match capture::capture_primary_png() {
            Ok(s) => println!("captura OK {}x{} — PNG en memoria: {} bytes (no se guardo nada en disco)", s.width, s.height, s.png.len()),
            Err(e) => { eprintln!("{e}"); std::process::exit(1); }
        },
        "elements" => {
            let max: usize = flag(&args, "--max").and_then(|v| v.parse().ok()).unwrap_or(60);
            match uia::list_focused(max) {
                Ok(items) => {
                    for it in &items {
                        let pt = it.click_point.map(|(x, y)| format!(" ({x},{y})")).unwrap_or_default();
                        let dis = if it.enabled { "" } else { " [deshabilitado]" };
                        println!("{}: [{}] {}{} {}", it.index, it.control_type, it.name, pt, dis);
                    }
                    println!("--- {} controles (solo lectura, nada clickeado)", items.len());
                }
                Err(e) => { eprintln!("{e}"); std::process::exit(1); }
            }
        }
        "click-num" => {
            let n: usize = match args.get(1).and_then(|v| v.parse().ok()) {
                Some(n) => n,
                None => { eprintln!("uso: click-num <N> [--live]"); std::process::exit(2); }
            };
            let mode = if has(&args, "--live") { Mode::Live } else { Mode::DryRun };
            let stop = StopFlag::new();
            let outcome = uia::list_focused(500)
                .and_then(|items| uia::click_command_for(&items, n))
                .and_then(|c| match mode {
                    Mode::DryRun => safety::execute(&c, mode, &stop).map_err(|e| e),
                    Mode::Live => match safety::gate(&c, mode, &stop) {
                        Ok(safety::Verdict::Allow) => input::LiveInput::new().and_then(|mut li| li.apply(&c, &stop)),
                        Ok(safety::Verdict::NeedsConfirm(r)) => Err(format!("REQUIERE CONFIRMACION: {r}")),
                        Ok(safety::Verdict::Blocked(r)) => Err(format!("BLOQUEADO: {r}")),
                        Err(e) => Err(e),
                    },
                });
            match outcome {
                Ok(msg) => println!("{msg}"),
                Err(e) => { eprintln!("{e}"); std::process::exit(1); }
            }
        }
        "plan" => {
            let instruction = match flag(&args, "--text") {
                Some(t) => t.to_string(),
                None => { eprintln!("falta --text \"<instruccion>\""); std::process::exit(2); }
            };
            // Sin modelo configurado: nunca se inventa una red. Los modelos
            // gratuitos requieren nombre explicito (disponibilidad varia).
            let cfg = match cfg_from_args(&args) {
                Ok(c) if !c.model.is_empty() => c,
                Ok(_) => { eprintln!("falta --model (elegi un modelo del proveedor)"); std::process::exit(2); }
                Err(e) => { eprintln!("Config invalida: {e}"); std::process::exit(2); }
            };
            let mode = if has(&args, "--live") { Mode::Live } else { Mode::DryRun };
            let stop = StopFlag::new();
            let elements = uia::list_focused(40).unwrap_or_else(|e| {
                eprintln!("UIA no disponible (se planea sin snapshot): {e}");
                Vec::new()
            });
            let steps = match planner::plan(&cfg, &instruction, &elements) {
                Ok(s) => s,
                Err(e) => { eprintln!("plan fallo: {e}"); std::process::exit(1); }
            };
            let steps = if steps.len() > 20 { eprintln!("plan demasiado largo"); std::process::exit(1); } else { steps };
            // Fail-closed: solo se pueden clickear puntos de la lista UIA
            // vigente, aunque el modelo invente coordenadas.
            safety::allow_points(elements.iter().filter_map(|i| i.click_point).collect());
            for c in steps {
                match mode {
                    Mode::DryRun => match safety::point_allowed(&c).and_then(|_| safety::execute(&c, mode, &stop)) {
                        Ok(m) => println!("{m}"),
                        Err(e) => { eprintln!("{e}"); break; }
                    },
                    Mode::Live => match safety::gate(&c, mode, &stop) {
                        Ok(safety::Verdict::Allow) => match input::LiveInput::new().and_then(|mut li| li.apply(&c, &stop)) {
                            Ok(m) => println!("{m}"),
                            Err(e) => { eprintln!("{e}"); break; }
                        },
                        Ok(safety::Verdict::NeedsConfirm(r)) => { eprintln!("REQUIERE CONFIRMACION: {r}"); break; }
                        Ok(safety::Verdict::Blocked(r)) => { eprintln!("BLOQUEADO: {r}"); break; }
                        Err(e) => { eprintln!("{e}"); break; }
                    },
                }
            }
        }
        "voice-check" => match flag(&args, "--file") {
            Some(f) => match voice::voice_check(std::path::Path::new(f)) {
                Ok(msg) => println!("{msg}"),
                Err(e) => { eprintln!("{e}"); std::process::exit(1); }
            },
            None => { eprintln!("voice-check requiere --file <wav>"); std::process::exit(2); }
        },
        "mcp-serve" => match mcp::serve() {
            Ok(()) => {}
            Err(e) => { eprintln!("mcp-serve fallo: {e}"); std::process::exit(1); }
        },
        "watchdog-demo" => {
            let offsets: Vec<u64> = args[1..].iter().filter_map(|s| s.parse().ok()).collect();
            if offsets.is_empty() { eprintln!("uso: watchdog-demo <ms>... (ej. 0 400)"); std::process::exit(2); }
            let base = std::time::Instant::now();
            let mut w = watchdog::EscWatcher::new();
            let mut state = watchdog::EscState::Armed;
            for ms in offsets {
                state = w.press(base + std::time::Duration::from_millis(ms));
                println!("Escape en +{ms} ms -> {state:?}");
                if state == watchdog::EscState::Stopped { break; }
            }
            println!("resultado: {state:?}");
        }
        other => { eprintln!("comando desconocido: {other} (doctor|connect|run|shot|elements|click-num|plan|voice-check|mcp-serve|watchdog-demo)"); std::process::exit(2); }
    }
}
