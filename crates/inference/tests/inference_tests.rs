use medha_core::{CancellationFlag, MedhaError};
use medha_inference::{
    read_framed_json, verify_model_file, write_framed_json, HelperRequest, SpeechRecognizer,
    TextGenerator, UnavailableInference, HELPER_PROTOCOL_VERSION,
};
use std::io::Cursor;

#[test]
fn missing_model_fails_cleanly_without_canned_fallback() {
    let backend = UnavailableInference;
    let cancel = CancellationFlag::new();
    assert!(!TextGenerator::is_ready(&backend));
    assert!(!SpeechRecognizer::is_ready(&backend));
    let err = backend
        .generate_paragraph("t1", "life", &cancel)
        .expect_err("must not return canned text");
    assert!(matches!(err, MedhaError::ModelUnavailable(_)));
    assert!(backend.transcribe_pcm16("t1", &[0i16; 160], &cancel).is_err());
}

#[test]
fn bad_hash_blocks_model_activation() {
    let dir = tempfile::tempdir().expect("tempdir");
    let model_path = dir.path().join("fake.gguf");
    std::fs::write(&model_path, b"corrupt model bytes").expect("write");

    let wrong_hash = "0".repeat(64);
    let err = verify_model_file(&model_path, &wrong_hash).expect_err("bad hash must fail");
    assert!(matches!(err, MedhaError::Validation(_)));
}

#[test]
fn pipe_framing_roundtrips_and_rejects_oversized_frames() {
    let req = HelperRequest {
        protocol_version: HELPER_PROTOCOL_VERSION,
        task_id: "task-1".to_string(),
        max_tokens: 256,
        timeout_ms: 15_000,
        prompt: "Write a paragraph about life.".to_string(),
    };

    let mut buf = Vec::new();
    write_framed_json(&mut buf, &req).expect("write frame");

    let mut cursor = Cursor::new(buf);
    let decoded: HelperRequest = read_framed_json(&mut cursor).expect("read frame");
    assert_eq!(decoded, req);

    // Oversized frame header
    let bad_len = (1024u32 * 1024u32).to_le_bytes();
    let mut bad_cursor = Cursor::new(bad_len.to_vec());
    assert!(read_framed_json::<_, HelperRequest>(&mut bad_cursor).is_err());
}
