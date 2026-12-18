use serde::{Deserialize, Serialize};

/// Root directory identifier permitted in v1 write_note intents.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NoteRoot {
    Desktop,
}

/// Text creation mode for `write_note`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WriteMode {
    Literal,
    Generate,
}

/// Screen inspection scope for `inspect_screen`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenScope {
    Window,
    Display,
}

/// Closed tagged union matching `contracts/intent.schema.json`.
/// `deny_unknown_fields` mirrors `"additionalProperties": false`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum Intent {
    WriteNote {
        root: NoteRoot,
        name: String,
        mode: WriteMode,
        input: String,
    },
    OpenNote {
        reference: String,
    },
    InspectScreen {
        scope: ScreenScope,
        question: String,
    },
    InvokeControl {
        label: String,
    },
    Clarify {
        question: String,
    },
    Unsupported {
        reason: String,
    },
    Cancel,
}
