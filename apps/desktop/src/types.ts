export type TaskPhase =
  | 'idle'
  | 'listening'
  | 'typing'
  | 'understanding'
  | 'clarifying'
  | 'preview'
  | 'approved'
  | 'running'
  | 'verifying'
  | 'completed'
  | 'failed'
  | 'cancelled'
  | 'partial';

export type PlanScope =
  | {
      kind: 'file_write';
      parent_dir_identity: string;
      parent_display_path: string;
      dest_name: string;
      content_sha256: string;
      byte_len: number;
      sync_warning: string | null;
    }
  | {
      kind: 'file_read';
      target_identity: string;
      target_display_path: string;
      expected_sha256: string | null;
    }
  | {
      kind: 'user_cancel';
    };

export interface ExecutionPlan {
  plan_id: string;
  task_id: string;
  actions: Array<{ action: string }>;
  scope: PlanScope;
  draft_text: string | null;
  preview_summary: string;
}

export interface ApprovalToken {
  token_id: string;
  task_id: string;
  plan_digest_sha256: string;
  issued_at_ms: number;
  expires_at_ms: number;
  consumed: boolean;
  invalidated: boolean;
}

export interface TaskOutcome {
  result_id: string | null;
  verified_path: string | null;
  verified_sha256: string | null;
  bytes_written: number | null;
  can_open: boolean;
  can_show_in_folder: boolean;
  summary: string;
  recovery_hint: string | null;
}

export interface TaskRecord {
  task_id: string;
  phase: TaskPhase;
  sequence: number;
  command_text: string;
  plan: ExecutionPlan | null;
  approval: ApprovalToken | null;
  outcome: TaskOutcome | null;
  error_code: string | null;
  short_message: string;
}

export interface TaskEvent {
  task_id: string;
  sequence: number;
  phase: TaskPhase;
  short_message: string;
  progress: number | null;
  result_id: string | null;
  error_code: string | null;
}

export interface SubmitResponse {
  task: TaskRecord;
  events: TaskEvent[];
}

export type ThemeMode = 'dark' | 'light' | 'high-contrast';

export interface AppPreferences {
  theme: ThemeMode;
  reduced_motion: boolean;
  launcher_shortcut: string;
  stop_shortcut: string;
  history_enabled: boolean;
  granted_folders: string[];
  voice_feedback_muted: boolean;
}

export interface ModelManifestEntry {
  id: string;
  display_name: string;
  kind: 'writing_llm' | 'speech_asr';
  source_repo: string;
  revision: string;
  license_id: string;
  byte_size: number;
  disk_requirement_bytes: number;
  expected_sha256: string | null;
  status: 'not_installed' | 'staged' | 'verified_active' | 'verification_failed';
}

export interface RedactedDiagnostics {
  schema_version: number;
  history_enabled: boolean;
  task_log_count: number;
  registered_models: Array<{
    id: string;
    revision: string;
    license_id: string;
    status: string;
  }>;
  recent_outcomes: Array<{
    id: string;
    time: number;
    intent_kind: string;
    duration_ms: number;
    result_code: string;
  }>;
}
