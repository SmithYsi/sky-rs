//! Voz local: frontera de entrada para transcripcion offline.
//! Parsea WAV PCM 16-bit/mono/16kHz y expone la configuracion del modelo.
//! shortcut: sin motor de inferencia, conectar whisper-rs/voxa cuando se verifique build en Windows.

use std::fs;
use std::path::{Path, PathBuf};

pub const SAMPLE_RATE: u32 = 16_000;

#[derive(Debug, Clone, PartialEq)]
pub struct VoiceConfig {
    /// Ruta a un modelo ggml local (no se descarga nada automaticamente).
    pub model_path: PathBuf,
}

impl VoiceConfig {
    pub fn new(model_path: impl Into<PathBuf>) -> Self {
        Self { model_path: model_path.into() }
    }

    /// Validacion de ruta: existe, es archivo y parece un modelo ggml.
    pub fn validate(&self) -> Result<(), String> {
        let p = &self.model_path;
        if !p.is_file() {
            return Err(format!("modelo no encontrado: {}", p.display()));
        }
        if p.extension().and_then(|e| e.to_str()) != Some("bin") {
            return Err(format!("modelo ggml esperado *.bin: {}", p.display()));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct WavAudio {
    pub sample_rate: u32,
    pub channels: u16,
    pub samples: Vec<i16>,
}

impl WavAudio {
    pub fn duration_secs(&self) -> f64 {
        self.samples.len() as f64 / (self.sample_rate as f64 * self.channels as f64)
    }
}

fn u16le(b: &[u8]) -> u16 { u16::from_le_bytes([b[0], b[1]]) }
fn u32le(b: &[u8]) -> u32 { u32::from_le_bytes([b[0], b[1], b[2], b[3]]) }

/// Parsea cabecera RIFF/WAVE y devuelve muestras i16. Solo PCM 16-bit mono 16kHz.
pub fn parse_wav(bytes: &[u8]) -> Result<WavAudio, String> {
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err("WAV invalido: falta cabecera RIFF/WAVE".into());
    }
    // Siempre 12: con `WAVEfmt ` pegado el id fmt  empieza en 12; con los
    // chunks estandar `WAVE` + `fmt ` tambien empieza en 12.
    let mut pos = 12usize;
    let mut fmt: Option<(u16, u16, u32, u16)> = None; // (audio_fmt, channels, rate, bits)
    let mut data: Option<&[u8]> = None;
    while pos + 8 <= bytes.len() {
        let id = &bytes[pos..pos + 4];
        let len = u32le(&bytes[pos + 4..pos + 8]) as usize;
        let start = pos + 8;
        let end = start.saturating_add(len).min(bytes.len());
        if id == b"fmt " {
            if end < start + 16 { return Err("WAV invalido: fmt truncado".into()); }
            // `start` ya apunta al PAYLOAD del chunk fmt (los 8 bytes de
            // id+len se consumieron arriba). Leer desde `bytes[start..]`
            // hacia atras daba "0 canales" con un WAV perfectamente valido.
            let b = &bytes[start..end];
            if b.len() < 16 { return Err("WAV invalido: fmt truncado".into()); }
            fmt = Some((u16le(&b[0..2]), u16le(&b[2..4]), u32le(&b[4..8]), u16le(&b[14..16])));
        } else if id == b"data" {
            data = Some(&bytes[start..end]);
        }
        pos = end + (len % 2); // chunks WAV alineados a 2 bytes
    }
    let (audio_fmt, channels, sample_rate, bits) =
        fmt.ok_or_else(|| "WAV invalido: sin chunk fmt".to_string())?;
    if audio_fmt != 1 { return Err(format!("WAV no PCM (formato {audio_fmt})")); }
    if channels != 1 { return Err(format!("WAV no mono ({channels} canales)")); }
    if sample_rate != SAMPLE_RATE { return Err(format!("WAV no 16kHz ({sample_rate} Hz)")); }
    if bits != 16 { return Err(format!("WAV no 16-bit ({bits} bits)")); }
    let data = data.ok_or_else(|| "WAV invalido: sin chunk data".to_string())?;
    if data.len() % 2 != 0 { return Err("WAV invalido: muestras impares".into()); }
    let samples = data.chunks_exact(2).map(|c| i16::from_le_bytes([c[0], c[1]])).collect();
    Ok(WavAudio { sample_rate, channels, samples })
}

pub fn read_wav(path: &Path) -> Result<WavAudio, String> {
    let bytes = fs::read(path).map_err(|e| format!("no se pudo leer {}: {e}", path.display()))?;
    parse_wav(&bytes)
}

/// Chequeo de CLI: solo valida y reporta duracion; nunca ejecuta inferencia.
pub fn voice_check(file: &Path) -> Result<String, String> {
    let wav = read_wav(file)?;
    Ok(format!(
        "{}: OK {} Hz mono 16-bit PCM, {} muestras, {:.3} s",
        file.display(), wav.sample_rate, wav.samples.len(), wav.duration_secs()
    ))
}

/// Frontera de transcripcion local (Whisper offline, sin nube).
/// shortcut: motor de inferencia pendiente (whisper-rs o candle-transformers).
pub fn transcribe(_cfg: &VoiceConfig, _wav: &WavAudio) -> Result<String, String> {
    Err("Voz local no disponible aún: motor Whisper pendiente (modo 100% local, sin nube)".into())
}

#[cfg(test)]
fn wav_bytes(sample_count: usize) -> Vec<u8> {
    let data_len = sample_count * 2;
    let mut b = Vec::with_capacity(44 + data_len);
    b.extend_from_slice(b"RIFF");
    b.extend_from_slice(&((36 + data_len) as u32).to_le_bytes());
    b.extend_from_slice(b"WAVEfmt ");
    b.extend_from_slice(&16u32.to_le_bytes()); // fmt chunk size
    b.extend_from_slice(&1u16.to_le_bytes());  // PCM
    b.extend_from_slice(&1u16.to_le_bytes());  // mono
    b.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
    b.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
    b.extend_from_slice(&2u16.to_le_bytes());
    b.extend_from_slice(&16u16.to_le_bytes());
    b.extend_from_slice(b"data");
    b.extend_from_slice(&(data_len as u32).to_le_bytes());
    for _ in 0..sample_count { b.extend_from_slice(&0i16.to_le_bytes()); }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_valid_wav_and_counts_duration() {
        let wav = parse_wav(&wav_bytes(SAMPLE_RATE as usize * 2)).unwrap();
        assert_eq!(wav.sample_rate, SAMPLE_RATE);
        assert_eq!(wav.channels, 1);
        assert_eq!(wav.samples.len(), 32_000);
        assert_eq!(wav.duration_secs(), 2.0);
    }

    #[test]
    fn acepta_chunks_separados_wave_fmt() {
        // Caso real (scripts/make-tone.ps1): "WAVE" + "fmt " por separado.
        // Antes daba "WAV no mono (0 canales)" aunque el archivo es valido.
        let mut sep = Vec::new();
        sep.extend_from_slice(b"RIFF");
        sep.extend_from_slice(&(36u32 + 32).to_le_bytes());
        sep.extend_from_slice(b"WAVE");
        sep.extend_from_slice(b"fmt ");
        sep.extend_from_slice(&16u32.to_le_bytes());
        sep.extend_from_slice(&1u16.to_le_bytes());
        sep.extend_from_slice(&1u16.to_le_bytes());
        sep.extend_from_slice(&SAMPLE_RATE.to_le_bytes());
        sep.extend_from_slice(&(SAMPLE_RATE * 2).to_le_bytes());
        sep.extend_from_slice(&2u16.to_le_bytes());
        sep.extend_from_slice(&16u16.to_le_bytes());
        sep.extend_from_slice(b"data");
        sep.extend_from_slice(&32u32.to_le_bytes());
        sep.extend_from_slice(&[0u8; 32]);
        let wav = parse_wav(&sep).unwrap();
        assert_eq!(wav.channels, 1);
        assert_eq!(wav.samples.len(), 16);
    }

    #[test]
    fn parser_real_del_archivo_generado() {
        // Prueba funcional: si scripts/make-tone.ps1 corrio, el WAV real
        // debe dar 1 canal y 32000 muestras (2s @16kHz).
        if let Ok(bytes) = std::fs::read("test-tone.wav") {
            let wav = parse_wav(&bytes).unwrap_or_else(|e| panic!("WAV real rechazado: {e}"));
            assert_eq!(wav.channels, 1);
            assert_eq!(wav.samples.len(), 32_000);
        }
    }

    #[test]
    fn extracts_i16_little_endian_samples() {
        let mut b = wav_bytes(2);
        let n = b.len();
        b[n - 4..n - 2].copy_from_slice(&(-1234i16).to_le_bytes());
        b[n - 2..n].copy_from_slice(&32767i16.to_le_bytes());
        assert_eq!(parse_wav(&b).unwrap().samples, vec![-1234, 32767]);
    }

    #[test]
    fn rejects_bad_header_format_rate_channels_and_bits() {
        assert!(parse_wav(b"not a wav at all...........................").is_err());
        let mut b = wav_bytes(1);
        b[20..22].copy_from_slice(&3u16.to_le_bytes()); // float, no PCM
        assert!(parse_wav(&b).unwrap_err().contains("no PCM"));
        let mut b = wav_bytes(1);
        b[22..24].copy_from_slice(&2u16.to_le_bytes()); // estereo
        assert!(parse_wav(&b).unwrap_err().contains("no mono"));
        let mut b = wav_bytes(1);
        b[24..28].copy_from_slice(&44_100u32.to_le_bytes());
        assert!(parse_wav(&b).unwrap_err().contains("no 16kHz"));
        let mut b = wav_bytes(1);
        b[34..36].copy_from_slice(&8u16.to_le_bytes());
        assert!(parse_wav(&b).unwrap_err().contains("no 16-bit"));
    }

    #[test]
    fn rejects_truncated_data_and_missing_chunks() {
        let b = wav_bytes(10);
        assert!(parse_wav(&b[..b.len() - 1]).unwrap_err().contains("muestras impares"));
        let mut b = wav_bytes(1);
        b[36..40].copy_from_slice(b"JUNK");
        assert!(parse_wav(&b).unwrap_err().contains("sin chunk data"));
    }

    #[test]
    fn config_validates_path_without_loading_model() {
        let cfg = VoiceConfig::new("no/existe.ggml");
        assert!(cfg.validate().is_err());
        assert_eq!(cfg.model_path, PathBuf::from("no/existe.ggml"));
    }

    #[test]
    fn transcribe_reports_local_engine_pending() {
        let cfg = VoiceConfig::new("modelo.bin");
        let wav = parse_wav(&wav_bytes(16)).unwrap();
        let err = transcribe(&cfg, &wav).unwrap_err();
        assert!(err.contains("Voz local no disponible"), "{err}");
        assert!(err.contains("sin nube"), "{err}");
    }
}
