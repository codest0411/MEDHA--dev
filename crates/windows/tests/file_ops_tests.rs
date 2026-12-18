use medha_core::{
    sha256_hex, CancellationFlag, ExecutionAction, ExecutionPlan, MedhaError, PlanScope,
};
use medha_windows::{
    commit_approved_txt, inspect_folder, resolve_non_colliding_name, reverify_artifact,
    FaultInjection,
};

fn build_plan(
    folder: &medha_windows::ResolvedFolder,
    dest_name: &str,
    content: &str,
) -> ExecutionPlan {
    ExecutionPlan {
        plan_id: "plan-test".to_string(),
        task_id: "task-test".to_string(),
        actions: vec![
            ExecutionAction::StageAndCommitTxt,
            ExecutionAction::VerifyFileBytes,
        ],
        scope: PlanScope::FileWrite {
            parent_dir_identity: folder.folder_identity.clone(),
            parent_display_path: folder.display_path.clone(),
            dest_name: dest_name.to_string(),
            content_sha256: sha256_hex(content.as_bytes()),
            byte_len: content.len(),
            sync_warning: folder.sync_warning.clone(),
        },
        draft_text: Some(content.to_string()),
        preview_summary: format!("Save {dest_name}"),
    }
}

#[test]
fn f01_creates_and_verifies_exact_utf8_bytes() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = inspect_folder(dir.path()).expect("inspect");
    let text = "Life often changes in small, quiet moments.\n";
    let plan = build_plan(&folder, "Life.txt", text);
    let cancel = CancellationFlag::new();

    let artifact =
        commit_approved_txt(&folder, &plan, text, &cancel, FaultInjection::None).expect("commit");
    assert_eq!(artifact.file_name, "Life.txt");
    assert_eq!(artifact.byte_len, text.len());
    assert_eq!(
        std::fs::read_to_string(&artifact.path).expect("read"),
        text
    );
    assert!(reverify_artifact(&artifact).is_ok());
}

#[test]
fn f02_f03_preexisting_or_raced_file_never_overwritten() {
    let dir = tempfile::tempdir().expect("tempdir");
    let existing_path = dir.path().join("Life.txt");
    std::fs::write(&existing_path, b"original protected bytes").expect("seed");
    let original_hash = sha256_hex(b"original protected bytes");

    let (suggested, collided) =
        resolve_non_colliding_name(dir.path(), "Life.txt").expect("suggest");
    assert!(collided);
    assert_eq!(suggested, "Life (2).txt");

    let folder = inspect_folder(dir.path()).expect("inspect");
    let plan = build_plan(&folder, "Life.txt", "overwrite attempt");
    let cancel = CancellationFlag::new();
    let err = commit_approved_txt(
        &folder,
        &plan,
        "overwrite attempt",
        &cancel,
        FaultInjection::None,
    )
    .expect_err("must refuse collision");
    assert!(matches!(err, MedhaError::Collision(_)));
    assert_eq!(
        sha256_hex(&std::fs::read(&existing_path).expect("reread")),
        original_hash
    );

    // F03: collision right before rename
    let plan2 = build_plan(&folder, "Raced.txt", "new bytes");
    let err2 = commit_approved_txt(
        &folder,
        &plan2,
        "new bytes",
        &cancel,
        FaultInjection::CollisionBeforeCommit,
    )
    .expect_err("must detect race collision");
    assert!(matches!(err2, MedhaError::Collision(_)));
    assert_eq!(
        std::fs::read_to_string(dir.path().join("Raced.txt")).expect("existing race"),
        "existing"
    );
}

#[test]
fn f04_disk_full_and_partial_commit_handled_explicitly() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = inspect_folder(dir.path()).expect("inspect");
    let cancel = CancellationFlag::new();

    let plan1 = build_plan(&folder, "DiskFull.txt", "hello");
    let err1 = commit_approved_txt(
        &folder,
        &plan1,
        "hello",
        &cancel,
        FaultInjection::SimulateDiskFull,
    )
    .expect_err("disk full");
    assert!(matches!(err1, MedhaError::Io(_)));
    assert!(!dir.path().join("DiskFull.txt").exists());

    let plan2 = build_plan(&folder, "Partial.txt", "hello");
    let err2 = commit_approved_txt(
        &folder,
        &plan2,
        "hello",
        &cancel,
        FaultInjection::SimulateFailureAfterRename,
    )
    .expect_err("partial");
    assert!(matches!(err2, MedhaError::PartialCommit(_)));
}

#[test]
fn f08_cancel_before_commit_leaves_zero_new_files() {
    let dir = tempfile::tempdir().expect("tempdir");
    let folder = inspect_folder(dir.path()).expect("inspect");
    let plan = build_plan(&folder, "Cancelled.txt", "draft");
    let cancel = CancellationFlag::new();
    cancel.cancel();

    let err = commit_approved_txt(&folder, &plan, "draft", &cancel, FaultInjection::None)
        .expect_err("cancelled");
    assert!(matches!(err, MedhaError::Cancelled(_)));
    assert_eq!(
        std::fs::read_dir(dir.path()).expect("readdir").count(),
        0
    );
}
