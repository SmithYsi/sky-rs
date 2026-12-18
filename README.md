# skydive-clone (Fase 1)

Clon tipo OpenAI **Skydive** en Rust puro, Windows primero. Código nuevo,
inspirado en las ideas de `saadkamal/opensky` y `Anil-matcha/open-skydive`
(ambos MIT; acá no se copia código).

## Estado: Fase 1 — núcleo + loop de revisión

- `commands`: parser estricto del protocolo (`click x y`, `type ...`) y
  comandos locales sin IA en español (`baja`, `abrir ...`, `etiqueta ...`).
- `safety`: gate ÚNICO para dry-run y live (también chequea adentro del
  ejecutor): confirmación para enviar/borrar/pagar, bloqueo destructivo
  con espacios normalizados, StopFlag programático. El overlay egui ya
  cierra con Escape (en su ventana); el hook global Esc×2 todavía no
  existe, no se promete.
- `input`: ejecutor REAL vía enigo/SendInput, solo tras pasar el gate.
  `run` sin `--live` nunca toca mouse/teclado.
- `capture` (`shot`): captura PNG en memoria (xcap/DXGI); no guarda nada
  en disco. La ejecuta solo quien corre el comando CLI explícito.
- `provider`: OpenRouter / NVIDIA / Ollama / custom OpenAI-compatible, con
  `connect` real (`GET /models`) que responde "no se puede conectar: ..."
  si falla. HTTPS obligatorio con key (salvo localhost); `Debug` redacta
  la key. Ojo: `/models` OK ≠ inferencia OK.

- `uia` (`elements`): lista numerada de controles de la ventana con foco
  (solo lectura; campos contraseña enmascarados fail-closed).
- overlay egui (`examples/overlay_spike`): spike aprobado en revisión y
  probado en runtime; se está integrando con etiquetas UIA reales.

- `watchdog`: doble Escape en <=600 ms y timeout de 15 min
  detienen la sesión; cableado al overlay (shortcut: sin hook global nativo).
- Empaquetado: manifiesto `asInvoker`/`PerMonitorV2` y `scripts/release.ps1`
  con SHA256SUMS. Voz: parser WAV local sin inferencia (shortcut).
- Modo 100% local: se dio de baja la integración MCP con OpenCode. La opción
  de proveedor (`connect` / `plan`) sigue disponible si conectás una IA
  local o externa.

Todavía no hay: hook global nativo de Escape, motor Whisper (la función
`voice::transcribe` devuelve `"Voz local no disponible aún"`) ni firma del
instalador. El overlay ya incluye toggle `DRY-RUN` ↔ `LIVE` con confirmación
explícita por clic. Ver `ROADMAP.md`.

## Uso

```powershell
cargo test
cargo run -- doctor
cargo run -- run --text "baja"                  # dry-run: no toca nada
cargo run -- run --text "click 100 200"
cargo run -- shot                                   # captura en memoria, sin archivo
cargo run -- elements --max 20                      # controles UIA numerados (solo lectura)
cargo run --example overlay_spike                   # overlay egui (DRY-RUN, Escape cierra)
cargo run -- connect --provider ollama --model qwen3-vl:2b
$env:OPENROUTER_API_KEY="sk-or-..."             # nunca commitear keys
cargo run -- connect --provider openrouter --model "<modelo gratis con vision>"
```

## Roadmap

1. Núcleo: captura + UI Automation por número + ejecutor Windows real + overlay.
2. Planner con modelo (OpenRouter/NVIDIA/Ollama) y voz local Whisper.
3. Robustez UX: hook global Esc×2 nativo y firma del instalador.
