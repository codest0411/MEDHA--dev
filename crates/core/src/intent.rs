use serde::{de, Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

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
/// Unknown keys are strictly rejected across every variant, including `cancel`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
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

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
enum IntentWire {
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

impl From<IntentWire> for Intent {
    fn from(wire: IntentWire) -> Self {
        match wire {
            IntentWire::WriteNote {
                root,
                name,
                mode,
                input,
            } => Self::WriteNote {
                root,
                name,
                mode,
                input,
            },
            IntentWire::OpenNote { reference } => Self::OpenNote { reference },
            IntentWire::InspectScreen { scope, question } => {
                Self::InspectScreen { scope, question }
            }
            IntentWire::InvokeControl { label } => Self::InvokeControl { label },
            IntentWire::Clarify { question } => Self::Clarify { question },
            IntentWire::Unsupported { reason } => Self::Unsupported { reason },
            IntentWire::Cancel => Self::Cancel,
        }
    }
}

impl<'de> Deserialize<'de> for Intent {
    fn deserialize<D>(deserializer: D) -> std::result::Result<Self, D::Error>
    where
        D: Deserializer<'de>,
    {
        let obj: Map<String, Value> = Map::deserialize(deserializer)?;
        let kind = obj
            .get("kind")
            .and_then(Value::as_str)
            .ok_or_else(|| de::Error::missing_field("kind"))?;

        let allowed: &[&str] = match kind {
            "write_note" => &["kind", "root", "name", "mode", "input"],
            "open_note" => &["kind", "reference"],
            "inspect_screen" => &["kind", "scope", "question"],
            "invoke_control" => &["kind", "label"],
            "clarify" => &["kind", "question"],
            "unsupported" => &["kind", "reason"],
            "cancel" => &["kind"],
            other => {
                return Err(de::Error::unknown_variant(
                    other,
                    &[
                        "write_note",
                        "open_note",
                        "inspect_screen",
                        "invoke_control",
                        "clarify",
                        "unsupported",
                        "cancel",
                    ],
                ))
            }
        };

        for key in obj.keys() {
            if !allowed.contains(&key.as_str()) {
                return Err(de::Error::custom(format!(
                    "unknown field `{key}` for intent kind `{kind}`"
                )));
            }
        }

        let wire: IntentWire =
            serde_json::from_value(Value::Object(obj)).map_err(de::Error::custom)?;
        Ok(wire.into())
    }
}
