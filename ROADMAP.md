# sky-rs · roadmap (loop de mejoras: implementar → reviewer → fixes → commit)

## Fase 1 — Núcleo ✅ APROBADO
Parser estricto, safety-gate único (dry-run por defecto), connect a proveedores
OpenAI-compatibles con validación HTTPS fail-closed, captura en memoria,
ejecutor real vía enigo, UIA numerado (password enmascarado), overlay egui.
Commits: ver historial.

## Fase 2 — Planner con modelo (en curso)
- Proveedor configurable (OpenRouter gratis / NVIDIA / Ollama local / custom).
- Entrada: instrucción del usuario + snapshot UIA (texto, sin imagen si alcanza)
  y captura PNG Reducida en memoria solo cuando el modelo la pida.
- Salida: líneas del protocolo (`click x y`, `type ...`), una por línea,
  ejecutadas por el gate. Nunca el modelo autoriza por sí mismo una acción
  sensible: contenido de pantalla = dato no confiable (prompt injection).

## Fase 3 — Voz local (Whisper)
- Push-to-talk, transcripción local (audio no sale de la PC), comandos
  builtin sin red. Live conversation según proveedor, con aviso claro.

## Fase 4 — MCP para OpenCode
- Servidor MCP stdio local (`rmcp`), tools: `elements`, `screenshot`, `click`,
  `type`, `scroll`, `speak`. Mismo gate: OpenCode consume tokens de su sesión,
  pero no puede saltar confirmaciones ni modo dry-run.

## Fase 5 — Credenciales y ajustes UI
- API keys en Windows Credential Manager (DPAPI vía keyring), nunca en texto
  plano ni en CLI; pantalla de ajustes con "Probar conexión" tipo `connect`.
- Overlay: diseño del ícono flotante (ver `docs/ICON.md`), barra plegable,
  indicador de estado dry-run/live bien visible.

## Fase 6 — Injects y pruebas
- Suite de inyección: prompts hostiles en pantalla/web/UIA que intenten
  borrar/enviar/pedir claves; assertions de que el gate bloquea.
- Fuzz del parser y del validador de URL; tests de integración con servidor
  mock (401, JSON inválido, SSE, timeouts).
- Smoke tests en Windows real: DPI 100/150%, doble monitor, multi-ventana.

## Fase 7 — Robustez y UX
- Hook global Esc×2 real (solo observa Esc, no registra otras teclas).
- Parada al perder foco/cambiar de ventana; timeout máximo de sesión live.
- Replay con tiempos (estilo `openskydive replay`) y logs sin secretos.
- Empaquetado: instalador Windows firmado, manifiesto `asInvoker`,
  `PerMonitorV2`. (Firmado real requiere certificado del usuario.)

## Fase 8 — Idiomas y difusión
- Comandos builtin en español (ya), guía README completa, releases con
  SHA256SUMS, y comparación honesta contra Skydive/opensky/open-skydive.

Riesgo permanente: `xcap`/`rmcp`/`egui` publican minors con breaking changes;
todas las dependencias van pinneadas con `=` y se suben con tests de humo.
