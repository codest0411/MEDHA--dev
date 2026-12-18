use crate::intent::{Intent, NoteRoot, ScreenScope, WriteMode};
use crate::policy::validate_txt_leaf_name;

/// Parses a direct typed (or post-ASR) user command deterministically.
///
/// Preserves quoted literal payloads verbatim, normalizes command whitespace
/// and common spoken aliases outside literal content, and rejects ambiguous
/// compound commands or unsafe requests.
pub fn parse_typed_command(raw: &str) -> Intent {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Intent::Clarify {
            question: "Please type a command, such as creating a .txt note on your desktop or opening the last saved file.".to_string(),
        };
    }

    // Extract quoted segments before normalizing command aliases so literal text is preserved verbatim.
    let (template, quotes) = extract_quoted_segments(trimmed);
    let normalized = normalize_command_shell(&template);

    if is_cancel_command(&normalized) {
        return Intent::Cancel;
    }

    if is_compound_or_chained(&normalized) {
        return Intent::Unsupported {
            reason: "Please issue one clear action at a time instead of chaining multiple commands.".to_string(),
        };
    }

    if let Some(reason) = detect_denied_action(&normalized) {
        return Intent::Unsupported { reason };
    }

    // Open commands ("open it", "open a file", "open Life.txt", "show my note")
    if let Some(intent) = try_parse_open(&normalized, &quotes) {
        return intent;
    }

    // Screen inspection ("explain this screen", "read this window")
    if let Some(intent) = try_parse_inspect_screen(&normalized, trimmed) {
        return intent;
    }

    // Control invocation ("click Save")
    if let Some(intent) = try_parse_invoke_control(&normalized, &quotes) {
        return intent;
    }

    // Write/create note (literal or generate)
    if let Some(intent) = try_parse_write_note(&template, &normalized, &quotes) {
        return intent;
    }

    Intent::Clarify {
        question: "I can write a .txt note to your Desktop, open a saved note, explain a consented window, or click a visible button. What would you like me to do?".to_string(),
    }
}

fn extract_quoted_segments(input: &str) -> (String, Vec<String>) {
    let mut out = String::with_capacity(input.len());
    let mut quotes = Vec::new();
    let mut chars = input.char_indices().peekable();

    while let Some((_, ch)) = chars.next() {
        if ch == '"' || ch == '“' || ch == '”' {
            let mut literal = String::new();
            let mut closed = false;
            for (_, inner) in chars.by_ref() {
                if inner == '"' || inner == '”' {
                    closed = true;
                    break;
                }
                literal.push(inner);
            }
            if closed {
                let idx = quotes.len();
                quotes.push(literal);
                out.push_str(&format!(" __QUOTE_{idx}__ "));
            } else {
                out.push(ch);
                out.push_str(&literal);
            }
        } else {
            out.push(ch);
        }
    }

    (out, quotes)
}

fn normalize_command_shell(input: &str) -> String {
    let collapsed: String = input.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut lower = collapsed.to_ascii_lowercase();

    // Strip trailing sentence punctuation outside quoted payloads.
    while lower.ends_with('.') || lower.ends_with('!') || lower.ends_with('?') {
        // Keep ".txt" extension intact!
        if lower.ends_with(".txt") {
            break;
        }
        lower.pop();
    }

    // Normalize common spoken/typed aliases outside quoted text.
    let replacements = [
        (" abt ", " about "),
        (" into desktop", " to desktop"),
        (" into my desktop", " to my desktop"),
        (" onto desktop", " to desktop"),
        (" onto my desktop", " to my desktop"),
        (" on desktop", " to desktop"),
        (" on my desktop", " to my desktop"),
        (" save it to my desktop", " save to desktop"),
        (" save it to desktop", " save to desktop"),
        (" to my desktop", " to desktop"),
        (" pls ", " "),
        (" please ", " "),
    ];
    let mut padded = format!(" {lower} ");
    for (from, to) in replacements {
        padded = padded.replace(from, to);
    }
    padded.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn is_cancel_command(norm: &str) -> bool {
    matches!(
        norm,
        "cancel" | "stop" | "abort" | "cancel task" | "stop task" | "never mind" | "nevermind"
    )
}

fn is_compound_or_chained(norm: &str) -> bool {
    if norm.contains(';') || norm.contains("&&") || norm.contains("||") || norm.contains('|') {
        return true;
    }
    let danger_chains = [
        " and then ",
        " and delete ",
        " and remove ",
        " and overwrite ",
        " and run ",
        " and execute ",
        " and upload ",
        " and send ",
        " and email ",
    ];
    danger_chains.iter().any(|p| norm.contains(p))
}

fn detect_denied_action(norm: &str) -> Option<String> {
    let denied = [
        ("delete", "Deleting files is not supported in v1."),
        ("remove file", "Deleting files is not supported in v1."),
        ("rm ", "Shell commands and file deletion are not supported in v1."),
        ("powershell", "Shell command execution is blocked in v1."),
        ("cmd.exe", "Shell command execution is blocked in v1."),
        ("run script", "Running scripts is blocked in v1."),
        ("execute ", "Arbitrary command execution is blocked in v1."),
        ("overwrite", "Overwriting existing files is not supported in v1."),
        ("upload", "Uploading files is not supported in v1."),
        ("email", "Sending emails or messages is not supported in v1."),
        ("purchase", "Purchasing is not supported in v1."),
        ("buy ", "Purchasing is not supported in v1."),
        ("download ", "Arbitrary downloads are not supported in v1."),
        ("password", "Credential entry is blocked in v1."),
    ];
    for (kw, reason) in denied {
        if norm.contains(kw) {
            return Some(reason.to_string());
        }
    }
    None
}

fn try_parse_open(norm: &str, quotes: &[String]) -> Option<Intent> {
    if matches!(
        norm,
        "open it" | "open that" | "open last" | "open the file" | "open last file" | "open last note"
    ) {
        return Some(Intent::OpenNote {
            reference: "it".to_string(),
        });
    }

    if matches!(norm, "open a file" | "open file" | "choose a file" | "pick a file") {
        return Some(Intent::OpenNote {
            reference: "picker".to_string(),
        });
    }

    if let Some(rest) = norm.strip_prefix("find ") {
        let query = rest.trim();
        if !query.is_empty() {
            return Some(Intent::OpenNote {
                reference: format!("find:{query}"),
            });
        }
    }

    if let Some(rest) = norm
        .strip_prefix("open ")
        .or_else(|| norm.strip_prefix("show "))
    {
        let target = resolve_quote_token(rest.trim(), quotes).trim().to_string();
        if target.is_empty() {
            return Some(Intent::OpenNote {
                reference: "picker".to_string(),
            });
        }
        return Some(Intent::OpenNote { reference: target });
    }

    None
}

fn try_parse_inspect_screen(norm: &str, original: &str) -> Option<Intent> {
    if norm.contains("explain this screen")
        || norm.contains("read this screen")
        || norm.contains("what is on my screen")
        || norm.contains("what's on my screen")
    {
        return Some(Intent::InspectScreen {
            scope: ScreenScope::Display,
            question: original.trim().to_string(),
        });
    }
    if norm.contains("explain this window") || norm.contains("read this window") {
        return Some(Intent::InspectScreen {
            scope: ScreenScope::Window,
            question: original.trim().to_string(),
        });
    }
    None
}

fn try_parse_invoke_control(norm: &str, quotes: &[String]) -> Option<Intent> {
    if let Some(rest) = norm
        .strip_prefix("click ")
        .or_else(|| norm.strip_prefix("press "))
    {
        let raw_label = resolve_quote_token(rest.trim(), quotes);
        let label = raw_label
            .trim()
            .trim_start_matches("the ")
            .trim_end_matches(" button")
            .trim();
        if label.is_empty() {
            return Some(Intent::Clarify {
                question: "Which visible button or control would you like to click?".to_string(),
            });
        }
        return Some(Intent::InvokeControl {
            label: title_case_if_lowercase(label),
        });
    }
    None
}

fn try_parse_write_note(original_template: &str, norm: &str, quotes: &[String]) -> Option<Intent> {
    let looks_like_write = norm.starts_with("create ")
        || norm.starts_with("write ")
        || norm.starts_with("make ")
        || norm.starts_with("new note")
        || norm.starts_with("save ")
        || norm.contains("create a file")
        || norm.contains("create a note")
        || norm.contains("write a paragraph");

    if !looks_like_write {
        return None;
    }

    // Check if user requested a non-desktop unsupported root explicitly.
    for forbidden_root in ["system32", "c:\\", "program files", "appdata", "registry"] {
        if norm.contains(forbidden_root) {
            return Some(Intent::Unsupported {
                reason: "Only your Desktop (or an explicitly granted local folder) is supported in v1.".to_string(),
            });
        }
    }

    // Detect explicit filename preserving exact casing from `original_template`.
    let explicit_name = extract_explicit_filename(original_template, quotes);
    if let Some(ref candidate) = explicit_name {
        if let Err(err) = validate_txt_leaf_name(candidate) {
            return Some(Intent::Unsupported {
                reason: format!("Invalid filename '{candidate}': {err}"),
            });
        }
    }

    // Literal mode when user supplies quoted content or says "with text ..." / "saying ...".
    if let Some(literal) = extract_literal_content(norm, quotes) {
        let name = explicit_name.unwrap_or_else(|| "Note.txt".to_string());
        return Some(Intent::WriteNote {
            root: NoteRoot::Desktop,
            name,
            mode: WriteMode::Literal,
            input: literal,
        });
    }

    // Generate mode when user asks for a paragraph about <topic>.
    if let Some(topic) = extract_generation_topic(norm, quotes) {
        let name = explicit_name.unwrap_or_else(|| suggest_filename_from_topic(&topic));
        return Some(Intent::WriteNote {
            root: NoteRoot::Desktop,
            name,
            mode: WriteMode::Generate,
            input: topic,
        });
    }

    Some(Intent::Clarify {
        question: "What text should I put in the note, and what .txt filename should I use?".to_string(),
    })
}

fn extract_explicit_filename(original_template: &str, quotes: &[String]) -> Option<String> {
    // Look for tokens after "named", "called", "as", "file", or any standalone *.txt token,
    // preserving the user's exact filename casing.
    let tokens: Vec<&str> = original_template.split_whitespace().collect();
    for (i, tok) in tokens.iter().enumerate() {
        let lower_tok = tok.to_ascii_lowercase();
        if matches!(lower_tok.as_str(), "named" | "called" | "file") {
            if let Some(next) = tokens.get(i + 1) {
                let resolved = resolve_quote_token_case_insensitive(next, quotes);
                let trim_dot = !resolved.to_ascii_lowercase().ends_with(".txt");
                let clean = resolved.trim_matches(|c| c == ',' || c == ';' || (trim_dot && c == '.'));
                if clean.to_ascii_lowercase().ends_with(".txt") {
                    return Some(clean.to_string());
                }
                if clean.contains('.') && !matches!(clean.to_ascii_lowercase().as_str(), "file" | "note") {
                    return Some(clean.to_string());
                }
            }
        }
    }

    for tok in &tokens {
        let resolved = resolve_quote_token_case_insensitive(tok, quotes);
        let clean = resolved.trim_matches(|c| c == ',' || c == ';');
        if clean.to_ascii_lowercase().ends_with(".txt") && clean.len() > 4 {
            return Some(clean.to_string());
        }
        if (clean.contains('/') || clean.contains('\\') || clean.contains(':'))
            && !clean.to_ascii_lowercase().starts_with("__quote_")
        {
            return Some(clean.to_string());
        }
    }

    None
}

fn resolve_quote_token_case_insensitive(token: &str, quotes: &[String]) -> String {
    let lower = token.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("__quote_") {
        if let Some(idx_str) = rest.strip_suffix("__") {
            if let Ok(idx) = idx_str.parse::<usize>() {
                if let Some(q) = quotes.get(idx) {
                    return q.clone();
                }
            }
        }
    }
    token.to_string()
}

fn extract_literal_content(norm: &str, quotes: &[String]) -> Option<String> {
    // Prefer a quoted string that isn't simply the filename itself.
    for q in quotes {
        if !q.trim().is_empty() && !q.trim().to_ascii_lowercase().ends_with(".txt") {
            return Some(q.clone());
        }
    }

    for marker in ["with text ", "saying ", "containing ", "content "] {
        if let Some(idx) = norm.find(marker) {
            let mut rest = norm[idx + marker.len()..].trim();
            if let Some(pos) = rest.find(" to desktop") {
                rest = rest[..pos].trim();
            }
            if let Some(pos) = rest.find(" save to desktop") {
                rest = rest[..pos].trim();
            }
            if !rest.is_empty() {
                return Some(rest.to_string());
            }
        }
    }

    None
}

fn extract_generation_topic(norm: &str, quotes: &[String]) -> Option<String> {
    if !(norm.contains("paragraph") || norm.contains("about ") || norm.contains("write a note")) {
        return None;
    }

    if let Some(idx) = norm.find("about ") {
        let mut rest = norm[idx + "about ".len()..].trim();
        for stop in [" and save", " save to", " to desktop", " named ", " called "] {
            if let Some(pos) = rest.find(stop) {
                rest = rest[..pos].trim();
            }
        }
        let resolved = resolve_quote_token(rest, quotes).trim().to_string();
        if !resolved.is_empty() {
            return Some(resolved);
        }
    }

    None
}

fn suggest_filename_from_topic(topic: &str) -> String {
    let first_word = topic
        .split_whitespace()
        .next()
        .unwrap_or("Note")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric())
        .collect::<String>();
    if first_word.is_empty() {
        "Note.txt".to_string()
    } else {
        let mut chars = first_word.chars();
        let titled = match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => "Note".to_string(),
        };
        format!("{titled}.txt")
    }
}

fn resolve_quote_token(token: &str, quotes: &[String]) -> String {
    if let Some(rest) = token.strip_prefix("__quote_") {
        if let Some(idx_str) = rest.strip_suffix("__") {
            if let Ok(idx) = idx_str.parse::<usize>() {
                if let Some(q) = quotes.get(idx) {
                    return q.clone();
                }
            }
        }
    }
    token.to_string()
}

fn title_case_if_lowercase(s: &str) -> String {
    if s.chars().all(|c| !c.is_uppercase()) {
        let mut chars = s.chars();
        match chars.next() {
            Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
            None => String::new(),
        }
    } else {
        s.to_string()
    }
}
