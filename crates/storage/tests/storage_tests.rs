use medha_storage::{ModelRecord, Storage, TaskLogEntry, HISTORY_RETENTION_SECS};

#[test]
fn history_is_off_by_default_and_prunes_after_seven_days() {
    let db = Storage::open_in_memory().expect("in-memory storage");
    assert!(!db.is_history_enabled().expect("history flag"));

    let entry = TaskLogEntry {
        id: "t1".to_string(),
        time: 1_000_000,
        intent_kind: "write_note".to_string(),
        duration_ms: 42,
        result_code: "COMPLETED".to_string(),
    };
    assert!(!db.record_task_if_opted_in(&entry).expect("record off"));
    assert!(db.list_task_log().expect("list").is_empty());

    db.set_history_enabled(true).expect("enable history");
    assert!(db.record_task_if_opted_in(&entry).expect("record old"));
    let fresh = TaskLogEntry {
        id: "t2".to_string(),
        time: 1_000_000 + HISTORY_RETENTION_SECS + 100,
        intent_kind: "open_note".to_string(),
        duration_ms: 12,
        result_code: "COMPLETED".to_string(),
    };
    assert!(db.record_task_if_opted_in(&fresh).expect("record fresh"));

    let entries = db.list_task_log().expect("list after prune");
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].id, "t2");

    db.clear_history().expect("clear");
    assert!(db.list_task_log().expect("empty after clear").is_empty());
}

#[test]
fn redacted_diagnostics_omits_local_paths() {
    let db = Storage::open_in_memory().expect("in-memory storage");
    db.upsert_model(&ModelRecord {
        id: "qwen3-4b-q4km".to_string(),
        revision: "rev-1".to_string(),
        sha256: "abc123".to_string(),
        license_id: "Apache-2.0".to_string(),
        local_path: "C:\\Users\\Private\\models\\qwen.gguf".to_string(),
        status: "not_installed".to_string(),
    })
    .expect("upsert model");

    let diag = db.export_redacted_diagnostics().expect("diagnostics");
    let json = serde_json::to_string(&diag).expect("serialize");
    assert!(!json.contains("Private"));
    assert!(!json.contains("qwen.gguf"));
}
