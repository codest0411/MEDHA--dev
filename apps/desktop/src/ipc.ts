import { invoke } from '@tauri-apps/api/core';
import { listen, type UnlistenFn } from '@tauri-apps/api/event';
import type {
  AppPreferences,
  ModelManifestEntry,
  RedactedDiagnostics,
  SubmitResponse,
  TaskEvent,
  TaskRecord,
} from './types';

export interface BrokerClient {
  submitText(command: string, overrideFolder?: string): Promise<SubmitResponse>;
  updateDraft(taskId: string, destName: string, draftText: string): Promise<SubmitResponse>;
  beginListening(): Promise<boolean>;
  endListening(): Promise<boolean>;
  selectScope(taskId: string, scopeKind: string, folderPath?: string): Promise<SubmitResponse>;
  approvePlan(taskId: string, tokenId: string): Promise<SubmitResponse>;
  cancelTask(taskId?: string): Promise<SubmitResponse | null>;
  getTask(taskId: string): Promise<TaskRecord | null>;
  openResult(resultId: string, action: 'open' | 'show_in_folder'): Promise<string>;
  clearHistory(): Promise<number>;
  getPreferences(): Promise<AppPreferences>;
  savePreferences(prefs: AppPreferences): Promise<AppPreferences>;
  listModelCatalog(): Promise<ModelManifestEntry[]>;
  exportRedactedDiagnostics(): Promise<RedactedDiagnostics>;
  subscribeEvents(handler: (ev: TaskEvent) => void): Promise<UnlistenFn>;
}

function isTauriRuntime(): boolean {
  return typeof window !== 'undefined' && '__TAURI_INTERNALS__' in window;
}

function ensureBroker(): void {
  if (!isTauriRuntime()) {
    throw new Error(
      'M.E.D.H.A. native Windows broker is not attached in a plain browser tab. Launch the desktop app via Tauri.',
    );
  }
}

export const tauriBrokerClient: BrokerClient = {
  async submitText(command, overrideFolder) {
    ensureBroker();
    return invoke<SubmitResponse>('submit_text', {
      command,
      overrideFolder: overrideFolder ?? null,
    });
  },
  async updateDraft(taskId, destName, draftText) {
    ensureBroker();
    return invoke<SubmitResponse>('update_draft', {
      taskId,
      destName,
      draftText,
    });
  },
  async beginListening() {
    ensureBroker();
    return invoke<boolean>('begin_listening');
  },
  async endListening() {
    ensureBroker();
    return invoke<boolean>('end_listening');
  },
  async selectScope(taskId, scopeKind, folderPath) {
    ensureBroker();
    return invoke<SubmitResponse>('select_scope', {
      taskId,
      scopeKind,
      folderPath: folderPath ?? null,
    });
  },
  async approvePlan(taskId, tokenId) {
    ensureBroker();
    return invoke<SubmitResponse>('approve_plan', { taskId, tokenId });
  },
  async cancelTask(taskId) {
    ensureBroker();
    return invoke<SubmitResponse | null>('cancel_task', {
      taskId: taskId ?? null,
    });
  },
  async getTask(taskId) {
    ensureBroker();
    return invoke<TaskRecord | null>('get_task', { taskId });
  },
  async openResult(resultId, action) {
    ensureBroker();
    return invoke<string>('open_result', { resultId, action });
  },
  async clearHistory() {
    ensureBroker();
    return invoke<number>('clear_history');
  },
  async getPreferences() {
    if (!isTauriRuntime()) {
      return {
        theme: 'dark',
        reduced_motion: false,
        launcher_shortcut: 'Ctrl+Space',
        stop_shortcut: 'Ctrl+Alt+Pause',
        history_enabled: false,
        granted_folders: [],
        voice_feedback_muted: true,
      };
    }
    return invoke<AppPreferences>('get_preferences');
  },
  async savePreferences(prefs) {
    ensureBroker();
    return invoke<AppPreferences>('save_preferences', { prefs });
  },
  async listModelCatalog() {
    if (!isTauriRuntime()) {
      return [];
    }
    return invoke<ModelManifestEntry[]>('list_model_catalog');
  },
  async exportRedactedDiagnostics() {
    ensureBroker();
    return invoke<RedactedDiagnostics>('export_redacted_diagnostics');
  },
  async subscribeEvents(handler) {
    if (!isTauriRuntime()) {
      return () => {};
    }
    return listen<TaskEvent>('medha://task-event', (event) => {
      handler(event.payload);
    });
  },
};
