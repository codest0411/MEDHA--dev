//! Windows native integration: Known Folders, sync detection, handle-based
//! exclusive staging, no-replace atomic commit, SHA-256 verification,
//! trusted plain-text viewer opening, and native file picker.

use medha_core::{
    check_plan_policy, next_collision_filename, sha256_hex, validate_txt_leaf_name,
    CancellationFlag, ExecutionPlan, MedhaError, PlanScope, PolicyContext, Result,
};
use serde::{Deserialize, Serialize};
use std::fs::{File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ResolvedFolder {
    pub path: PathBuf,
    pub display_path: String,
    pub folder_identity: String,
    pub is_remote: bool,
    pub is_reparse: bool,
    pub sync_warning: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VerifiedFileArtifact {
    pub id: String,
    pub path: PathBuf,
    pub display_path: String,
    pub file_name: String,
    pub file_identity: String,
    pub sha256: String,
    pub byte_len: usize,
}

/// Optional deterministic fault injection points for Stage 5 / F03 / F04 tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FaultInjection {
    #[default]
    None,
    CollisionBeforeCommit,
    SimulateDiskFull,
    SimulateFailureAfterRename,
}

/// Resolves the user's actual Windows Desktop via `SHGetKnownFolderPath(FOLDERID_Desktop)`,
/// unless `override_root` is explicitly granted (e.g. chosen non-synced folder or test root).
pub fn resolve_destination_folder(override_root: Option<&Path>) -> Result<ResolvedFolder> {
    let path = match override_root {
        Some(p) => p.to_path_buf(),
        None => resolve_known_desktop_path()?,
    };
    inspect_folder(&path)
}

/// Inspects an existing directory for identity, remote/UNC status, reparse points, and cloud sync.
pub fn inspect_folder(path: &Path) -> Result<ResolvedFolder> {
    let display_path = path.to_string_lossy().to_string();
    let is_remote = is_remote_or_unc_path(path);
    if !path.exists() {
        return Err(MedhaError::NotFound(format!(
            "Destination folder does not exist: {display_path}"
        )));
    }
    if !path.is_dir() {
        return Err(MedhaError::Validation(format!(
            "Destination path is not a directory: {display_path}"
        )));
    }

    let is_reparse = is_reparse_point(path)?;
    let folder_identity = get_path_identity(path)?;
    let sync_warning = detect_sync_warning(path);

    Ok(ResolvedFolder {
        path: path.to_path_buf(),
        display_path,
        folder_identity,
        is_remote,
        is_reparse,
        sync_warning,
    })
}

/// Detects whether a destination path is inside a known cloud-sync folder (e.g., OneDrive).
pub fn detect_sync_warning(path: &Path) -> Option<String> {
    let lower = path.to_string_lossy().to_ascii_lowercase();
    let synced_markers = [
        "onedrive",
        "dropbox",
        "google drive",
        "googledrive",
        "icloud",
        "nextcloud",
    ];
    if synced_markers.iter().any(|m| lower.contains(m)) {
        return Some(
            "Warning: This folder appears to be managed by OneDrive or another sync service, which can transmit saved files independently. Choose a local non-synced folder if strict offline storage is required.".to_string(),
        );
    }
    None
}

/// Checks if a leaf `.txt` filename already exists inside `folder` and suggests `Name (2).txt` if needed.
pub fn resolve_non_colliding_name(folder: &Path, requested_name: &str) -> Result<(String, bool)> {
    validate_txt_leaf_name(requested_name)?;
    let candidate = folder.join(requested_name);
    if !candidate.exists() {
        return Ok((requested_name.to_string(), false));
    }
    let next = next_collision_filename(requested_name, |name| folder.join(name).exists())?;
    Ok((next, true))
}

/// Performs safe exclusive staging in `folder`, flushes to disk, commits with no-replace rename,
/// and reopens to verify exact UTF-8 bytes and SHA-256 against the approved `plan`.
pub fn commit_approved_txt(
    folder: &ResolvedFolder,
    plan: &ExecutionPlan,
    approved_text: &str,
    cancel: &CancellationFlag,
    fault: FaultInjection,
) -> Result<VerifiedFileArtifact> {
    if cancel.is_cancelled() {
        return Err(MedhaError::Cancelled(
            "Task cancelled before file staging.".to_string(),
        ));
    }

    let (expected_parent_id, dest_name, expected_sha256) = match &plan.scope {
        PlanScope::FileWrite {
            parent_dir_identity,
            dest_name,
            content_sha256,
            ..
        } => (
            parent_dir_identity.as_str(),
            dest_name.as_str(),
            content_sha256.as_str(),
        ),
        _ => {
            return Err(MedhaError::Validation(
                "Execution plan is not a FileWrite scope.".to_string(),
            ))
        }
    };

    // Re-inspect parent directory right before write (prevent reparse/parent swap races).
    let live_folder = inspect_folder(&folder.path)?;
    if live_folder.folder_identity != expected_parent_id {
        return Err(MedhaError::StaleTarget(
            "Destination folder identity changed after approval.".to_string(),
        ));
    }

    let approved_bytes = approved_text.as_bytes();
    let actual_input_sha = sha256_hex(approved_bytes);
    if actual_input_sha != expected_sha256 {
        return Err(MedhaError::ApprovalInvalid(
            "Draft bytes do not match approved SHA-256 digest.".to_string(),
        ));
    }

    let ctx = PolicyContext {
        offline_mode: true,
        allow_remote_volumes: false,
        destination_is_remote: live_folder.is_remote,
        destination_is_reparse: live_folder.is_reparse,
        ..Default::default()
    };
    check_plan_policy(plan, &ctx)?;

    let dest_path = live_folder.path.join(dest_name);
    if dest_path.exists() {
        return Err(MedhaError::Collision(format!(
            "Destination '{dest_name}' already exists; approve a new filename before saving."
        )));
    }

    if fault == FaultInjection::SimulateDiskFull {
        return Err(MedhaError::Io(
            "Simulated disk full while staging note; zero bytes committed.".to_string(),
        ));
    }

    // Stage privately in the same approved directory with exclusive creation.
    let temp_name = format!(".medha-tmp-{}.txt", Uuid::new_v4());
    let temp_path = live_folder.path.join(&temp_name);

    {
        let mut temp_file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp_path)
            .map_err(|e| MedhaError::Io(format!("Unable to stage temporary file: {e}")))?;

        if let Err(e) = temp_file
            .write_all(approved_bytes)
            .and_then(|()| temp_file.sync_all())
        {
            drop(temp_file);
            let _ = std::fs::remove_file(&temp_path);
            return Err(MedhaError::Io(format!(
                "Failed writing or flushing staged file: {e}"
            )));
        }
    }

    // Check cancellation after staging, before commit: clean up ONLY our owned temp file.
    if cancel.is_cancelled() {
        let _ = std::fs::remove_file(&temp_path);
        return Err(MedhaError::Cancelled(
            "Task cancelled before commit; staged temp file removed.".to_string(),
        ));
    }

    if fault == FaultInjection::CollisionBeforeCommit {
        // Simulate external race creating the destination right before rename.
        let _ = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&dest_path)
            .and_then(|mut f| f.write_all(b"existing"));
    }

    // Commit with strict no-replace semantics.
    if let Err(e) = rename_no_replace(&temp_path, &dest_path) {
        let _ = std::fs::remove_file(&temp_path);
        if dest_path.exists() {
            return Err(MedhaError::Collision(format!(
                "Destination '{dest_name}' appeared before commit; existing file was left untouched."
            )));
        }
        return Err(e);
    }

    if fault == FaultInjection::SimulateFailureAfterRename {
        return Err(MedhaError::PartialCommit(format!(
            "File was moved to '{}', but post-commit verification was interrupted. Inspect the destination before retrying.",
            dest_path.display()
        )));
    }

    // Reopen and verify exact bytes and SHA-256 against approved payload.
    verify_committed_file(&dest_path, dest_name, approved_bytes, expected_sha256).map_err(|e| {
        MedhaError::PartialCommit(format!(
            "File committed to '{}' but byte verification failed: {e}",
            dest_path.display()
        ))
    })
}

fn verify_committed_file(
    dest_path: &Path,
    dest_name: &str,
    expected_bytes: &[u8],
    expected_sha256: &str,
) -> Result<VerifiedFileArtifact> {
    if is_reparse_point(dest_path)? {
        return Err(MedhaError::VerificationFailed(
            "Committed path resolved to an unexpected reparse point.".to_string(),
        ));
    }
    let mut reopened = File::open(dest_path)
        .map_err(|e| MedhaError::VerificationFailed(format!("Cannot reopen committed file: {e}")))?;
    let mut actual_bytes = Vec::with_capacity(expected_bytes.len());
    reopened
        .read_to_end(&mut actual_bytes)
        .map_err(|e| MedhaError::VerificationFailed(format!("Cannot read committed bytes: {e}")))?;

    if actual_bytes != expected_bytes {
        return Err(MedhaError::VerificationFailed(
            "Reopened file bytes differ from approved draft.".to_string(),
        ));
    }

    let actual_sha = sha256_hex(&actual_bytes);
    if actual_sha != expected_sha256 {
        return Err(MedhaError::VerificationFailed(
            "Reopened file SHA-256 differs from approved hash.".to_string(),
        ));
    }

    let file_identity = get_path_identity(dest_path)?;
    Ok(VerifiedFileArtifact {
        id: Uuid::new_v4().to_string(),
        path: dest_path.to_path_buf(),
        display_path: dest_path.to_string_lossy().to_string(),
        file_name: dest_name.to_string(),
        file_identity,
        sha256: actual_sha,
        byte_len: actual_bytes.len(),
    })
}

/// Re-verifies an in-memory `VerifiedFileArtifact` before opening ("Open it").
pub fn reverify_artifact(artifact: &VerifiedFileArtifact) -> Result<()> {
    if !artifact.path.exists() {
        return Err(MedhaError::NotFound(format!(
            "Verified file no longer exists: {}",
            artifact.display_path
        )));
    }
    if is_reparse_point(&artifact.path)? {
        return Err(MedhaError::PolicyDenied(
            "Refusing to open a reparse point / symlink.".to_string(),
        ));
    }
    let live_identity = get_path_identity(&artifact.path)?;
    if live_identity != artifact.file_identity {
        return Err(MedhaError::StaleTarget(
            "File identity changed since verification; refusing automatic open.".to_string(),
        ));
    }
    let bytes = std::fs::read(&artifact.path)
        .map_err(|e| MedhaError::Io(format!("Unable to re-read verified file: {e}")))?;
    if sha256_hex(&bytes) != artifact.sha256 {
        return Err(MedhaError::StaleTarget(
            "File contents changed since verification.".to_string(),
        ));
    }
    Ok(())
}

/// Opens a verified `.txt` file in a trusted plain-text viewer (`notepad.exe` on Windows)
/// without shell interpretation.
pub fn open_txt_in_trusted_viewer(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(MedhaError::NotFound(format!(
            "File not found: {}",
            path.display()
        )));
    }
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase();
    if ext != "txt" {
        return Err(MedhaError::PolicyDenied(
            "Only plain-text .txt files can be opened in v1.".to_string(),
        ));
    }

    #[cfg(windows)]
    {
        let viewer = PathBuf::from(r"C:\Windows\System32\notepad.exe");
        std::process::Command::new(viewer)
            .arg(path)
            .spawn()
            .map_err(|e| MedhaError::Io(format!("Saved, but could not open in Notepad: {e}")))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = path;
        Err(MedhaError::Io(
            "Trusted Windows text viewer is unavailable on non-Windows hosts.".to_string(),
        ))
    }
}

/// Opens Explorer highlighting the verified file (`/select,<path>`).
pub fn show_in_folder(path: &Path) -> Result<()> {
    if !path.exists() {
        return Err(MedhaError::NotFound(format!(
            "File not found: {}",
            path.display()
        )));
    }

    #[cfg(windows)]
    {
        let explorer = PathBuf::from(r"C:\Windows\explorer.exe");
        std::process::Command::new(explorer)
            .arg(format!("/select,{}", path.display()))
            .spawn()
            .map_err(|e| MedhaError::Io(format!("Could not open folder in Explorer: {e}")))?;
        Ok(())
    }

    #[cfg(not(windows))]
    {
        let _ = path;
        Err(MedhaError::Io(
            "Windows Explorer is unavailable on non-Windows hosts.".to_string(),
        ))
    }
}

/// Searches within explicitly granted folders (single directory level or bounded depth 3, never whole disk)
/// for `.txt` files matching `query`.
pub fn find_txt_notes_in_roots(roots: &[PathBuf], query: &str) -> Result<Vec<PathBuf>> {
    let needle = query.trim().to_ascii_lowercase();
    let mut matches = Vec::new();
    for root in roots {
        if !root.is_dir() {
            continue;
        }
        collect_txt_bounded(root, 0, 3, &needle, &mut matches);
    }
    matches.sort();
    Ok(matches)
}

fn collect_txt_bounded(
    dir: &Path,
    depth: usize,
    max_depth: usize,
    needle: &str,
    out: &mut Vec<PathBuf>,
) {
    if depth > max_depth || out.len() >= 25 {
        return;
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if is_reparse_point(&path).unwrap_or(true) {
            continue;
        }
        if path.is_dir() {
            collect_txt_bounded(&path, depth + 1, max_depth, needle, out);
        } else if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
            let lower = name.to_ascii_lowercase();
            if lower.ends_with(".txt") && (needle.is_empty() || lower.contains(needle)) {
                out.push(path);
                if out.len() >= 25 {
                    return;
                }
            }
        }
    }
}

/// Shows the native Windows Open File dialog filtered to `.txt` files (`IFileOpenDialog`).
#[cfg(windows)]
pub fn pick_txt_file_native() -> Result<Option<PathBuf>> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::HWND;
    use windows::Win32::System::Com::{
        CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
        COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC;
    use windows::Win32::UI::Shell::{
        FileOpenDialog, IFileOpenDialog, FOS_FILEMUSTEXIST, FOS_FORCEFILESYSTEM, FOS_NOCHANGEDIR,
        SIGDN_FILESYSPATH,
    };

    unsafe {
        let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let should_uninit = hr.is_ok();

        let result = (|| -> Result<Option<PathBuf>> {
            let dialog: IFileOpenDialog =
                CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL).map_err(|e| {
                    MedhaError::Io(format!("Failed to initialize native file picker: {e}"))
                })?;

            let options = dialog
                .GetOptions()
                .map_err(|e| MedhaError::Io(format!("GetOptions failed: {e}")))?;
            dialog
                .SetOptions(options | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_NOCHANGEDIR)
                .map_err(|e| MedhaError::Io(format!("SetOptions failed: {e}")))?;

            let label: Vec<u16> = "Text files (*.txt)\0".encode_utf16().collect();
            let pattern: Vec<u16> = "*.txt\0".encode_utf16().collect();
            let filter = [COMDLG_FILTERSPEC {
                pszName: PCWSTR(label.as_ptr()),
                pszSpec: PCWSTR(pattern.as_ptr()),
            }];
            dialog
                .SetFileTypes(&filter)
                .map_err(|e| MedhaError::Io(format!("SetFileTypes failed: {e}")))?;

            if dialog.Show(HWND::default()).is_err() {
                return Ok(None);
            }

            let item = dialog
                .GetResult()
                .map_err(|e| MedhaError::Io(format!("Picker GetResult failed: {e}")))?;
            let pwstr = item
                .GetDisplayName(SIGDN_FILESYSPATH)
                .map_err(|e| MedhaError::Io(format!("GetDisplayName failed: {e}")))?;
            let path_str = pwstr.to_string().map_err(|e| {
                CoTaskMemFree(Some(pwstr.0 as *const _));
                MedhaError::Io(format!("Invalid UTF-16 path from picker: {e}"))
            })?;
            CoTaskMemFree(Some(pwstr.0 as *const _));
            Ok(Some(PathBuf::from(path_str)))
        })();

        if should_uninit {
            CoUninitialize();
        }
        result
    }
}

#[cfg(not(windows))]
pub fn pick_txt_file_native() -> Result<Option<PathBuf>> {
    Err(MedhaError::Io(
        "Native Windows file picker is unavailable on non-Windows hosts.".to_string(),
    ))
}

#[cfg(windows)]
fn resolve_known_desktop_path() -> Result<PathBuf> {
    if let Ok(test_dir) = std::env::var("MEDHA_TEST_DESKTOP_DIR") {
        if !test_dir.trim().is_empty() {
            return Ok(PathBuf::from(test_dir));
        }
    }

    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Desktop, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath};

    unsafe {
        let pwstr = SHGetKnownFolderPath(&FOLDERID_Desktop, KNOWN_FOLDER_FLAG(0), None)
            .map_err(|e| MedhaError::Io(format!("Failed to resolve Windows Desktop folder: {e}")))?;
        let path_str = pwstr.to_string().map_err(|e| {
            CoTaskMemFree(Some(pwstr.0 as *const _));
            MedhaError::Io(format!("Desktop path is not valid UTF-16: {e}"))
        })?;
        CoTaskMemFree(Some(pwstr.0 as *const _));
        Ok(PathBuf::from(path_str))
    }
}

#[cfg(not(windows))]
fn resolve_known_desktop_path() -> Result<PathBuf> {
    if let Ok(test_dir) = std::env::var("MEDHA_TEST_DESKTOP_DIR") {
        if !test_dir.trim().is_empty() {
            return Ok(PathBuf::from(test_dir));
        }
    }
    Err(MedhaError::NotFound(
        "Windows Known Folders require Windows or MEDHA_TEST_DESKTOP_DIR.".to_string(),
    ))
}

fn is_remote_or_unc_path(path: &Path) -> bool {
    let s = path.to_string_lossy();
    if s.starts_with(r"\\") || s.starts_with("//") {
        return true;
    }

    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::GetDriveTypeW;

        if let Some(std::path::Component::Prefix(prefix)) = path.components().next() {
            let mut root: Vec<u16> = prefix.as_os_str().encode_wide().collect();
            root.push(b'\\' as u16);
            root.push(0);
            // DRIVE_REMOTE == 4
            let drive_type = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
            return drive_type == 4;
        }
    }

    false
}

fn is_reparse_point(path: &Path) -> Result<bool> {
    let meta = std::fs::symlink_metadata(path)
        .map_err(|e| MedhaError::Io(format!("Failed reading metadata: {e}")))?;
    if meta.file_type().is_symlink() {
        return Ok(true);
    }

    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const FILE_ATTRIBUTE_REPARSE_POINT: u32 = 0x0400;
        if (meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT) != 0 {
            return Ok(true);
        }
    }

    Ok(false)
}

#[cfg(windows)]
fn get_path_identity(path: &Path) -> Result<String> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::Storage::FileSystem::{
        CreateFileW, GetFileInformationByHandle, BY_HANDLE_FILE_INFORMATION,
        FILE_FLAG_BACKUP_SEMANTICS, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_EXISTING,
    };

    let wide: Vec<u16> = path.as_os_str().encode_wide().chain(Some(0)).collect();
    unsafe {
        let handle = CreateFileW(
            PCWSTR(wide.as_ptr()),
            0, // metadata-only handle
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            None,
        )
        .map_err(|e| MedhaError::Io(format!("Unable to open handle for identity check: {e}")))?;

        let mut info = BY_HANDLE_FILE_INFORMATION::default();
        let res = GetFileInformationByHandle(handle, &mut info);
        let _ = CloseHandle(handle);

        res.map_err(|e| MedhaError::Io(format!("GetFileInformationByHandle failed: {e}")))?;
        Ok(format!(
            "win:{:08x}:{:08x}:{:08x}",
            info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
        ))
    }
}

#[cfg(not(windows))]
fn get_path_identity(path: &Path) -> Result<String> {
    let canon = std::fs::canonicalize(path)
        .map_err(|e| MedhaError::Io(format!("Failed canonicalizing path: {e}")))?;
    Ok(format!("path:{}", canon.to_string_lossy()))
}

#[cfg(windows)]
fn rename_no_replace(src: &Path, dst: &Path) -> Result<()> {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{MoveFileExW, MOVEFILE_WRITE_THROUGH};

    let src_w: Vec<u16> = src.as_os_str().encode_wide().chain(Some(0)).collect();
    let dst_w: Vec<u16> = dst.as_os_str().encode_wide().chain(Some(0)).collect();

    // Omit MOVEFILE_REPLACE_EXISTING so Windows atomically refuses to overwrite an existing destination.
    unsafe {
        MoveFileExW(
            PCWSTR(src_w.as_ptr()),
            PCWSTR(dst_w.as_ptr()),
            MOVEFILE_WRITE_THROUGH,
        )
        .map_err(|e| MedhaError::Io(format!("Atomic no-replace rename failed: {e}")))?;
    }
    Ok(())
}

#[cfg(not(windows))]
fn rename_no_replace(src: &Path, dst: &Path) -> Result<()> {
    if dst.exists() {
        return Err(MedhaError::Collision(
            "Destination already exists.".to_string(),
        ));
    }
    std::fs::rename(src, dst)
        .map_err(|e| MedhaError::Io(format!("Rename failed: {e}")))?;
    Ok(())
}
