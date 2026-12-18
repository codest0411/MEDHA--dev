use crate::approval::{ExecutionPlan, PlanScope};
use crate::error::{MedhaError, Result};
use crate::intent::Intent;
use sha2::{Digest, Sha256};

/// Reserved Windows DOS device names (invalid with or without extensions).
const RESERVED_DOS_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9", "CONIN$",
    "CONOUT$", "CLOCK$",
];

/// Runtime policy context checked before preview and again before every effect.
#[derive(Debug, Clone)]
pub struct PolicyContext {
    pub offline_mode: bool,
    pub allow_remote_volumes: bool,
    pub destination_is_remote: bool,
    pub destination_is_reparse: bool,
    pub max_note_bytes: usize,
}

impl Default for PolicyContext {
    fn default() -> Self {
        Self {
            offline_mode: true,
            allow_remote_volumes: false,
            destination_is_remote: false,
            destination_is_reparse: false,
            max_note_bytes: 64 * 1024,
        }
    }
}

/// Computes lowercase SHA-256 hex digest of arbitrary bytes.
pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

/// Checks whether a Unicode scalar value is deceptive formatting / bidi control.
fn is_deceptive_unicode(ch: char) -> bool {
    matches!(
        ch,
        '\u{200B}'..='\u{200F}' // zero-width & LRM/RLM
            | '\u{202A}'..='\u{202E}' // bidi embeddings & overrides (RLO, etc.)
            | '\u{2066}'..='\u{2069}' // bidi isolates
            | '\u{FEFF}' // BOM / ZWNBSP
            | '\u{00AD}' // soft hyphen
            | '\u{2028}'
            | '\u{2029}'
    )
}

/// Validates a destination leaf filename for `.txt` note creation.
///
/// Rejects path separators, traversal, NTFS alternate data streams,
/// Windows reserved device names (with or without extensions),
/// trailing spaces or dots, embedded control characters, deceptive Unicode,
/// and non-`.txt` extensions.
pub fn validate_txt_leaf_name(name: &str) -> Result<()> {
    if name.is_empty() || name.len() > 128 {
        return Err(MedhaError::Validation(
            "Filename must be between 1 and 128 characters.".to_string(),
        ));
    }
    if name.trim().is_empty() {
        return Err(MedhaError::Validation(
            "Filename cannot be blank.".to_string(),
        ));
    }
    if name.starts_with(' ') || name.ends_with(' ') || name.ends_with('.') {
        return Err(MedhaError::Validation(
            "Filename cannot start with space or end with space or dot.".to_string(),
        ));
    }
    if name == "." || name == ".." || name.contains("..") {
        return Err(MedhaError::Validation(
            "Filename cannot contain path traversal segments.".to_string(),
        ));
    }

    for ch in name.chars() {
        if ch.is_control() || is_deceptive_unicode(ch) {
            return Err(MedhaError::Validation(
                "Filename contains disallowed control or deceptive Unicode characters.".to_string(),
            ));
        }
        if matches!(
            ch,
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*'
        ) {
            return Err(MedhaError::Validation(format!(
                "Filename contains forbidden Windows path character '{ch}'."
            )));
        }
    }

    // Must end with .txt (case-insensitive) and have a non-empty stem.
    let lower = name.to_ascii_lowercase();
    if !lower.ends_with(".txt") || name.len() <= 4 {
        return Err(MedhaError::Validation(
            "Only plain-text .txt filenames with a non-empty stem are permitted in v1.".to_string(),
        ));
    }

    let stem = &name[..name.len() - 4];
    if stem.ends_with(' ') || stem.ends_with('.') {
        return Err(MedhaError::Validation(
            "Filename stem cannot end with space or dot.".to_string(),
        ));
    }

    // Check Windows reserved device names against the first dot-separated segment.
    let first_segment = stem.split('.').next().unwrap_or(stem).trim();
    let upper_segment = first_segment.to_ascii_uppercase();
    if RESERVED_DOS_NAMES.contains(&upper_segment.as_str()) {
        return Err(MedhaError::Validation(format!(
            "'{first_segment}' is a reserved Windows device name."
        )));
    }

    Ok(())
}

/// Validates a parsed `Intent` against contract bounds and native policy invariants.
pub fn validate_intent(intent: &Intent) -> Result<()> {
    match intent {
        Intent::WriteNote {
            name, input, ..
        } => {
            validate_txt_leaf_name(name)?;
            if input.trim().is_empty() || input.len() > 12_000 {
                return Err(MedhaError::Validation(
                    "Note input must be non-blank and at most 12,000 bytes.".to_string(),
                ));
            }
        }
        Intent::OpenNote { reference } => {
            if reference.trim().is_empty() || reference.len() > 260 {
                return Err(MedhaError::Validation(
                    "File reference must be non-blank and at most 260 bytes.".to_string(),
                ));
            }
            if reference.chars().any(|c| c.is_control() || is_deceptive_unicode(c)) {
                return Err(MedhaError::Validation(
                    "File reference contains disallowed control characters.".to_string(),
                ));
            }
        }
        Intent::InspectScreen { question, .. } => {
            if question.trim().is_empty() || question.len() > 512 {
                return Err(MedhaError::Validation(
                    "Screen question must be non-blank and at most 512 bytes.".to_string(),
                ));
            }
        }
        Intent::InvokeControl { label } => {
            if label.trim().is_empty() || label.len() > 128 {
                return Err(MedhaError::Validation(
                    "Control label must be non-blank and at most 128 bytes.".to_string(),
                ));
            }
        }
        Intent::Clarify { question } => {
            if question.trim().is_empty() || question.len() > 512 {
                return Err(MedhaError::Validation(
                    "Clarification question must be non-blank and at most 512 bytes.".to_string(),
                ));
            }
        }
        Intent::Unsupported { reason } => {
            if reason.trim().is_empty() || reason.len() > 512 {
                return Err(MedhaError::Validation(
                    "Unsupported reason must be non-blank and at most 512 bytes.".to_string(),
                ));
            }
        }
        Intent::Cancel => {}
    }
    Ok(())
}

/// Checks native policy immediately prior to executing a plan.
pub fn check_plan_policy(plan: &ExecutionPlan, ctx: &PolicyContext) -> Result<()> {
    if plan.actions.is_empty() {
        return Err(MedhaError::PolicyDenied(
            "Execution plan must contain at least one action.".to_string(),
        ));
    }
    if plan.actions.len() > crate::lifecycle::MAX_ACTIONS_PER_TASK {
        return Err(MedhaError::PolicyDenied(
            "Execution plan exceeds maximum action bound.".to_string(),
        ));
    }

    if ctx.offline_mode && !ctx.allow_remote_volumes && ctx.destination_is_remote {
        return Err(MedhaError::PolicyDenied(
            "Remote/UNC destinations are refused in offline mode.".to_string(),
        ));
    }

    if ctx.destination_is_reparse {
        return Err(MedhaError::PolicyDenied(
            "Destination directory is an unsafe reparse point or junction.".to_string(),
        ));
    }

    match &plan.scope {
        PlanScope::FileWrite {
            dest_name,
            byte_len,
            ..
        } => {
            validate_txt_leaf_name(dest_name)?;
            if *byte_len > ctx.max_note_bytes {
                return Err(MedhaError::PolicyDenied(
                    "Note content exceeds configured size limit.".to_string(),
                ));
            }
        }
        PlanScope::FileRead { .. } | PlanScope::UserCancel => {}
    }

    Ok(())
}

/// Computes the next non-colliding `.txt` filename using Windows-style suffixing:
/// `Life.txt` -> `Life (2).txt`, `Life (2).txt` -> `Life (3).txt`.
pub fn next_collision_filename<F>(original_name: &str, mut exists: F) -> Result<String>
where
    F: FnMut(&str) -> bool,
{
    validate_txt_leaf_name(original_name)?;
    let stem = &original_name[..original_name.len() - 4];
    let ext = &original_name[original_name.len() - 4..];

    // Strip existing " (N)" suffix if present so repeated collisions increment cleanly.
    let base_stem = strip_numeric_suffix(stem);

    for n in 2..=10_000u32 {
        let candidate = format!("{base_stem} ({n}){ext}");
        if candidate.len() <= 128 && validate_txt_leaf_name(&candidate).is_ok() && !exists(&candidate)
        {
            return Ok(candidate);
        }
    }

    Err(MedhaError::Collision(
        "Exhausted safe filename collision suffixes.".to_string(),
    ))
}

fn strip_numeric_suffix(stem: &str) -> &str {
    if let Some(without_paren) = stem.strip_suffix(')') {
        if let Some(open_idx) = without_paren.rfind(" (") {
            let digits = &without_paren[open_idx + 2..];
            if !digits.is_empty() && digits.chars().all(|c| c.is_ascii_digit()) {
                return &stem[..open_idx];
            }
        }
    }
    stem
}
