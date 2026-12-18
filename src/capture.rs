//! Captura de pantalla (xcap/DXGI). Fase 1: solo en memoria, nunca a disco
//! (requisito de seguridad: las capturas no persisten).

use image::ImageEncoder;
use std::io::Cursor;

pub struct Screenshot {
    pub width: u32,
    pub height: u32,
    pub png: Vec<u8>,
}

/// Captura el monitor primario y la codifica PNG en memoria.
pub fn capture_primary_png() -> Result<Screenshot, String> {
    let monitors = xcap::Monitor::all().map_err(|e| format!("no se pudo listar monitores: {e}"))?;
    let monitor = monitors.into_iter().find(|m| m.is_primary().unwrap_or(false))
        .ok_or_else(|| "no se encontro monitor primario".to_string())?;
    let rgba = monitor.capture_image().map_err(|e| format!("captura fallida: {e}"))?;
    let (width, height) = (rgba.width(), rgba.height());
    let mut png = Vec::new();
    image::codecs::png::PngEncoder::new(Cursor::new(&mut png))
        .write_image(rgba.as_raw(), width, height, image::ExtendedColorType::Rgba8)
        .map_err(|e| format!("PNG invalido: {e}"))?;
    Ok(Screenshot { width, height, png })
}
