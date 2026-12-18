# Ícono flotante — diseño (Fase 5)

Objetivo: un botón pequeño, siempre visible, que abra la barra; estilo
Skydive pero propio (sin copiar arte de terceros).

## Forma
- Círculo 44×44 px con borde 1 px semitransparente; fondo oscuro con
  opacidad 0.85 y desenfoque suave del fondo (egui: `Area` + `Frame`).
- Glifo: dos arcos concéntricos que sugieren "voz + salto" (paracaídas),
  dibujados con `egui::Painter` (path), sin archivos de imagen: cero
  dependencias de assets, escala limpia en DPI alto.
- Colores: estado **dry-run** = cian `#5EEAD4`; **live** = ámbar `#FBBF24`;
  **detenido** = gris `#94A3B8`. El indicador cambia con el modo real del
  `StopFlag`/`Mode`, nunca al revés.

## Comportamiento
- Click abre/cierra la barra; arrastrar lo mueve (esquina de la pantalla).
- Doble click = Stop (solo si hay tarea en curso).
- Escape cierra siempre; en live, primera pulsación para, segunda oculta.
- Tooltip: `sky-rs · dry-run (Enter = número, F5 = actualizar)`.

## Accesibilidad
- Contraste ≥ 4.5:1 sobre fondos claros y oscuros (borde oscuro + sombra).
- Respeta `ui.visuals().dark_mode` para el fondo del botón.
- Área táctil mínima 44×44, aunque el glifo sea menor.
