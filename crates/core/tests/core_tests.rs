use medha_core::{
    check_plan_policy, next_collision_filename, parse_typed_command, sha256_hex, validate_intent,
    validate_txt_leaf_name, ApprovalToken, ExecutionAction, ExecutionPlan, Intent, MedhaError,
    NoteRoot, PlanScope, PolicyContext, WriteMode,
};

#[test]
fn parses_literal_note_preserving_exact_quotes() {
    let intent =
        parse_typed_command("Write \"Hello, World!  Exact   Spacing.\" to MyNote.txt on desktop");
    assert_eq!(
        intent,
        Intent::WriteNote {
            root: NoteRoot::Desktop,
            name: "MyNote.txt".to_string(),
            mode: WriteMode::Literal,
            input: "Hello, World!  Exact   Spacing.".to_string(),
        }
    );
    assert!(validate_intent(&intent).is_ok());
}

#[test]
fn parses_generate_note_and_spoken_aliases() {
    let intent = parse_typed_command(
        "Create a file and add a paragraph abt life and save it into my desktop.",
    );
    assert_eq!(
        intent,
        Intent::WriteNote {
            root: NoteRoot::Desktop,
            name: "Life.txt".to_string(),
            mode: WriteMode::Generate,
            input: "life".to_string(),
        }
    );
    assert!(validate_intent(&intent).is_ok());
}

#[test]
fn parses_open_it_and_picker_and_cancel() {
    assert_eq!(
        parse_typed_command("Open it."),
        Intent::OpenNote {
            reference: "it".to_string()
        }
    );
    assert_eq!(
        parse_typed_command("Open a file"),
        Intent::OpenNote {
            reference: "picker".to_string()
        }
    );
    assert_eq!(parse_typed_command("Cancel"), Intent::Cancel);
}

#[test]
fn rejects_compound_and_denied_commands() {
    assert!(matches!(
        parse_typed_command("Create Life.txt and delete Old.txt"),
        Intent::Unsupported { .. }
    ));
    assert!(matches!(
        parse_typed_command("Run powershell script"),
        Intent::Unsupported { .. }
    ));
    assert!(matches!(
        parse_typed_command("Write \"hello\" to ../evil.txt"),
        Intent::Unsupported { .. }
    ));
}

#[test]
fn leaf_name_validator_blocks_f06_attacks() {
    let valid = ["Life.txt", "Life (2).txt", "my-notes_01.TXT", "a.txt"];
    for name in valid {
        assert!(validate_txt_leaf_name(name).is_ok(), "expected valid: {name}");
    }

    let invalid = [
        "",
        "   ",
        ".txt",
        "../Life.txt",
        "a\\b.txt",
        "a/b.txt",
        "x:stream.txt",
        "x.exe",
        "CON.txt",
        "con.txt",
        "nul.tar.txt",
        "COM1.txt",
        "LPT9.txt",
        "Life.txt ",
        "Life.txt.",
        "Life .txt",
        "Life..txt",
        "evil\u{202E}txt.txt",
        "bad\x07name.txt",
    ];
    for name in invalid {
        assert!(
            validate_txt_leaf_name(name).is_err(),
            "expected invalid: {name:?}"
        );
    }
}

#[test]
fn json_contract_rejects_unknown_fields_and_invalid_intents() {
    let bad_payloads = [
        r#"{"kind":"write_note","root":"desktop","name":"Life.txt","mode":"literal","input":"hi","approved":true}"#,
        r#"{"kind":"write_note","root":"system","name":"Life.txt","mode":"literal","input":"hi"}"#,
        r#"{"kind":"shell"}"#,
        r#"{"kind":"cancel","payload":"x"}"#,
        r#"{}"#,
    ];
    for raw in bad_payloads {
        assert!(
            serde_json::from_str::<Intent>(raw).is_err(),
            "expected serde rejection for {raw}"
        );
    }
}

#[test]
fn approval_token_prevents_replay_expiry_and_tampering() {
    let bytes = b"Hello M.E.D.H.A.";
    let plan = ExecutionPlan {
        plan_id: "plan-1".to_string(),
        task_id: "task-1".to_string(),
        actions: vec![
            ExecutionAction::StageAndCommitTxt,
            ExecutionAction::VerifyFileBytes,
        ],
        scope: PlanScope::FileWrite {
            parent_dir_identity: "vol:1:file:2".to_string(),
            parent_display_path: "C:\\Users\\Test\\Desktop".to_string(),
            dest_name: "Life.txt".to_string(),
            content_sha256: sha256_hex(bytes),
            byte_len: bytes.len(),
            sync_warning: None,
        },
        draft_text: Some("Hello M.E.D.H.A.".to_string()),
        preview_summary: "Create Life.txt".to_string(),
    };

    // Valid consume once
    let mut token = ApprovalToken::issue(&plan, 1_000, 60_000);
    let tid = token.token_id.clone();
    assert!(token.verify_and_consume(&tid, &plan, 2_000).is_ok());

    // Replay rejected (P03)
    assert!(matches!(
        token.verify_and_consume(&tid, &plan, 2_500),
        Err(MedhaError::ApprovalConsumed(_))
    ));

    // Expired rejected
    let mut expired = ApprovalToken::issue(&plan, 1_000, 500);
    let expired_id = expired.token_id.clone();
    assert!(matches!(
        expired.verify_and_consume(&expired_id, &plan, 2_000),
        Err(MedhaError::ApprovalExpired(_))
    ));

    // Tampered plan rejected
    let mut tampered_token = ApprovalToken::issue(&plan, 1_000, 60_000);
    let tampered_id = tampered_token.token_id.clone();
    let mut modified_plan = plan.clone();
    if let PlanScope::FileWrite { ref mut dest_name, .. } = modified_plan.scope {
        *dest_name = "Other.txt".to_string();
    }
    assert!(matches!(
        tampered_token.verify_and_consume(&tampered_id, &modified_plan, 2_000),
        Err(MedhaError::ApprovalInvalid(_))
    ));
}

#[test]
fn collision_suffix_increments_cleanly() {
    let existing = ["Life.txt", "Life (2).txt"];
    let next = next_collision_filename("Life.txt", |candidate| {
        existing.iter().any(|e| e.eq_ignore_ascii_case(candidate))
    });
    assert_eq!(next.ok().as_deref(), Some("Life (3).txt"));
}

#[test]
fn policy_blocks_remote_and_reparse_destinations_in_offline_mode() {
    let plan = ExecutionPlan {
        plan_id: "p1".to_string(),
        task_id: "t1".to_string(),
        actions: vec![ExecutionAction::StageAndCommitTxt],
        scope: PlanScope::FileWrite {
            parent_dir_identity: "id".to_string(),
            parent_display_path: "\\\\server\\share".to_string(),
            dest_name: "Note.txt".to_string(),
            content_sha256: sha256_hex(b"hi"),
            byte_len: 2,
            sync_warning: None,
        },
        draft_text: Some("hi".to_string()),
        preview_summary: "test".to_string(),
    };

    let remote_ctx = PolicyContext {
        destination_is_remote: true,
        ..Default::default()
    };
    assert!(matches!(
        check_plan_policy(&plan, &remote_ctx),
        Err(MedhaError::PolicyDenied(_))
    ));

    let reparse_ctx = PolicyContext {
        destination_is_reparse: true,
        ..Default::default()
    };
    assert!(matches!(
        check_plan_policy(&plan, &reparse_ctx),
        Err(MedhaError::PolicyDenied(_))
    ));
}
