//! Typed interfaces for local llama.cpp (writing/parsing) and whisper.cpp (voice)
//! behind supervised low-privilege helper pipe framing and SHA-256 model verification.

use medha_core::{CancellationFlag, MedhaError, Result};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::Path;

pub const HELPER_PROTOCOL_VERSION: u32 = 1;
pub const MAX_FRAME_BYTES: usize = 256 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelKind {
    WritingLlm,
    SpeechAsr,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelStatus {
    NotInstalled,
    Staged,
    VerifiedActive,
    VerificationFailed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ModelManifestEntry {
    pub id: String,
    pub display_name: String,
    pub kind: ModelKind,
    pub source_repo: String,
    pub revision: String,
    pub license_id: String,
    pub byte_size: u64,
    pub disk_requirement_bytes: u64,
    /// Reviewed immutable SHA-256 digest when pinned for release; never invented.
    pub expected_sha256: Option<String>,
    pub status: ModelStatus,
}

/// Curated candidate inventory metadata (Stage 2 & 3 targets; weights downloaded or imported separately).
pub fn default_model_catalog() -> Vec<ModelManifestEntry> {
    vec![
        ModelManifestEntry {
            id: "qwen3-4b-instruct-q4_k_m".to_string(),
            display_name: "Qwen3-4B-GGUF (Q4_K_M)".to_string(),
            kind: ModelKind::WritingLlm,
            source_repo: "https://huggingface.co/Qwen/Qwen3-4B-GGUF".to_string(),
            revision: "pending-release-pin".to_string(),
            license_id: "Apache-2.0".to_string(),
            byte_size: 2_600_000_000,
            disk_requirement_bytes: 3_200_000_000,
            expected_sha256: None,
            status: ModelStatus::NotInstalled,
        },
        ModelManifestEntry {
            id: "whisper-base-multilingual".to_string(),
            display_name: "whisper.cpp base (multilingual)".to_string(),
            kind: ModelKind::SpeechAsr,
            source_repo: "https://github.com/ggml-org/whisper.cpp".to_string(),
            revision: "pending-release-pin".to_string(),
            license_id: "MIT".to_string(),
            byte_size: 148_000_000,
            disk_requirement_bytes: 256_000_000,
            expected_sha256: None,
            status: ModelStatus::NotInstalled,
        },
    ]
}

/// Computes SHA-256 of a local model file in streaming 64 KiB chunks.
pub fn compute_file_sha256(path: &Path) -> Result<String> {
    let mut file = std::fs::File::open(path)
        .map_err(|e| MedhaError::Io(format!("Unable to open model file: {e}")))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file
            .read(&mut buf)
            .map_err(|e| MedhaError::Io(format!("Failed reading model file: {e}")))?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

/// Verifies a local model file against an expected 64-char hex SHA-256 digest before activation.
pub fn verify_model_file(path: &Path, expected_sha256: &str) -> Result<String> {
    let normalized = expected_sha256.trim().to_ascii_lowercase();
    if normalized.len() != 64 || !normalized.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(MedhaError::Validation(
            "Expected SHA-256 checksum must be 64 hexadecimal characters.".to_string(),
        ));
    }
    let actual = compute_file_sha256(path)?;
    if actual != normalized {
        return Err(MedhaError::Validation(format!(
            "Model checksum mismatch (expected {normalized}, got {actual}); activation blocked."
        )));
    }
    Ok(actual)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelperRequest {
    pub protocol_version: u32,
    pub task_id: String,
    pub max_tokens: u32,
    pub timeout_ms: u64,
    pub prompt: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct HelperResponse {
    pub protocol_version: u32,
    pub task_id: String,
    pub ok: bool,
    pub text: String,
    pub error_code: Option<String>,
}

/// Writes a bounded length-prefixed UTF-8 JSON message over a private pipe.
pub fn write_framed_json<W: Write, T: Serialize>(writer: &mut W, payload: &T) -> Result<()> {
    let bytes = serde_json::to_vec(payload)
        .map_err(|e| MedhaError::Validation(format!("Failed to serialize helper frame: {e}")))?;
    if bytes.len() > MAX_FRAME_BYTES {
        return Err(MedhaError::Validation(
            "Helper frame exceeds maximum bounded size.".to_string(),
        ));
    }
    let len = bytes.len() as u32;
    writer
        .write_all(&len.to_le_bytes())
        .and_then(|()| writer.write_all(&bytes))
        .and_then(|()| writer.flush())
        .map_err(|e| MedhaError::Io(format!("Failed writing helper pipe frame: {e}")))?;
    Ok(())
}

/// Reads and bounds-checks a length-prefixed UTF-8 JSON message from a private pipe.
pub fn read_framed_json<R: Read, T: for<'de> Deserialize<'de>>(reader: &mut R) -> Result<T> {
    let mut len_buf = [0u8; 4];
    reader
        .read_exact(&mut len_buf)
        .map_err(|e| MedhaError::Io(format!("Failed reading helper frame length: {e}")))?;
    let len = u32::from_le_bytes(len_buf) as usize;
    if len == 0 || len > MAX_FRAME_BYTES {
        return Err(MedhaError::Validation(format!(
            "Invalid helper frame length {len}; rejecting untrusted output."
        )));
    }
    let mut body = vec![0u8; len];
    reader
        .read_exact(&mut body)
        .map_err(|e| MedhaError::Io(format!("Failed reading helper frame body: {e}")))?;
    serde_json::from_slice(&body)
        .map_err(|e| MedhaError::Validation(format!("Malformed helper JSON output: {e}")))
}

/// Typed interface for local paragraph generation (Stage 2).
pub trait TextGenerator: Send + Sync {
    fn is_ready(&self) -> bool;
    fn generate_paragraph(
        &self,
        task_id: &str,
        topic: &str,
        cancel: &CancellationFlag,
    ) -> Result<String>;
}

/// Typed interface for local 16 kHz mono PCM speech recognition (Stage 3).
pub trait SpeechRecognizer: Send + Sync {
    fn is_ready(&self) -> bool;
    fn transcribe_pcm16(
        &self,
        task_id: &str,
        samples: &[i16],
        cancel: &CancellationFlag,
    ) -> Result<String>;
}

/// Default text-only backend used in Stage 0/1 when no local models are installed.
#[derive(Debug, Default)]
pub struct UnavailableInference;

impl TextGenerator for UnavailableInference {
    fn is_ready(&self) -> bool {
        false
    }

    fn generate_paragraph(
        &self,
        _task_id: &str,
        _topic: &str,
        _cancel: &CancellationFlag,
    ) -> Result<String> {
        Err(MedhaError::ModelUnavailable(
            "Local writing model is not installed yet. Literal writing and file opening remain available offline.".to_string(),
        ))
    }
}

impl SpeechRecognizer for UnavailableInference {
    fn is_ready(&self) -> bool {
        false
    }

    fn transcribe_pcm16(
        &self,
        _task_id: &str,
        _samples: &[i16],
        _cancel: &CancellationFlag,
    ) -> Result<String> {
        Err(MedhaError::ModelUnavailable(
            "Local speech model is not installed yet. You can type commands offline.".to_string(),
        ))
    }
}
