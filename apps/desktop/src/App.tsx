import React, { useCallback, useEffect, useRef, useState } from 'react';
import { tauriBrokerClient, type BrokerClient } from './ipc';
import { MedhaMark } from './components/MedhaMark';
import { WaveformMeter } from './components/WaveformMeter';
import { SettingsDrawer } from './components/SettingsDrawer';
import type {
  AppPreferences,
  ModelManifestEntry,
  TaskEvent,
  TaskRecord,
} from './types';

interface AppProps {
  broker?: BrokerClient;
}

const EXAMPLE_COMMANDS = [
  'Write "Morning reminder: check lab notes." to Note.txt on desktop',
  'Open it.',
  'Open a file',
];

const DEFAULT_PREFS: AppPreferences = {
  theme: 'dark',
  reduced_motion: false,
  launcher_shortcut: 'Ctrl+Space',
  stop_shortcut: 'Ctrl+Alt+Pause',
  history_enabled: false,
  granted_folders: [],
  voice_feedback_muted: true,
};

export const App: React.FC<AppProps> = ({ broker = tauriBrokerClient }) => {
  const [command, setCommand] = useState('');
  const [task, setTask] = useState<TaskRecord | null>(null);
  const [draftName, setDraftName] = useState('');
  const [draftText, setDraftText] = useState('');
  const [dirtyDraft, setDirtyDraft] = useState(false);
  const [listening, setListening] = useState(false);
  const [audioLevel] = useState(0);
  const [statusMessage, setStatusMessage] = useState('Type a command to begin offline.');
  const [errorBanner, setErrorBanner] = useState<string | null>(null);
  const [showSettings, setShowSettings] = useState(false);
  const [prefs, setPrefs] = useState<AppPreferences>(DEFAULT_PREFS);
  const [models, setModels] = useState<ModelManifestEntry[]>([]);
  const [lastSequence, setLastSequence] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);

  useEffect(() => {
    document.documentElement.setAttribute('data-theme', prefs.theme);
    document.documentElement.setAttribute(
      'data-reduced-motion',
      prefs.reduced_motion ? 'true' : 'false',
    );
  }, [prefs.theme, prefs.reduced_motion]);

  useEffect(() => {
    let active = true;
    void (async () => {
      try {
        const [loadedPrefs, catalog] = await Promise.all([
          broker.getPreferences(),
          broker.listModelCatalog(),
        ]);
        if (!active) return;
        setPrefs(loadedPrefs);
        setModels(catalog);
      } catch {
        // Keep safe defaults if running standalone
      }
    })();
    return () => {
      active = false;
    };
  }, [broker]);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    void broker
      .subscribeEvents((ev: TaskEvent) => {
        setLastSequence((prev) => {
          // Ignore duplicate or out-of-order events for the same task
          if (task?.task_id === ev.task_id && ev.sequence <= prev) {
            return prev;
          }
          setStatusMessage(ev.short_message);
          return ev.sequence;
        });
      })
      .then((fn) => {
        unlisten = fn;
      });
    return () => {
      if (unlisten) unlisten();
    };
  }, [broker, task?.task_id]);

  const syncTaskFromResponse = useCallback((nextTask: TaskRecord) => {
    setTask(nextTask);
    setLastSequence(nextTask.sequence);
    setStatusMessage(nextTask.short_message);
    if (nextTask.plan?.scope.kind === 'file_write') {
      setDraftName(nextTask.plan.scope.dest_name);
      setDraftText(nextTask.plan.draft_text ?? '');
      setDirtyDraft(false);
    }
  }, []);

  const handleSubmit = async (e?: React.FormEvent) => {
    if (e) e.preventDefault();
    setErrorBanner(null);
    try {
      const resp = await broker.submitText(command);
      syncTaskFromResponse(resp.task);
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : String(err));
    }
  };

  const handleApplyDraftEdit = async () => {
    if (!task) return;
    setErrorBanner(null);
    try {
      const resp = await broker.updateDraft(task.task_id, draftName, draftText);
      syncTaskFromResponse(resp.task);
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : String(err));
    }
  };

  const handleApprove = async () => {
    if (!task || !task.approval) return;
    setErrorBanner(null);
    try {
      let currentTask = task;
      if (dirtyDraft && task.plan?.scope.kind === 'file_write') {
        const edited = await broker.updateDraft(task.task_id, draftName, draftText);
        currentTask = edited.task;
        syncTaskFromResponse(currentTask);
        // Require explicit review/re-click after edit per approval binding invariant
        setStatusMessage('Draft edited and approval token refreshed. Click Save again to confirm.');
        return;
      }
      if (!currentTask.approval) return;
      const resp = await broker.approvePlan(currentTask.task_id, currentTask.approval.token_id);
      syncTaskFromResponse(resp.task);
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : String(err));
    }
  };

  const handleCancel = useCallback(async () => {
    setErrorBanner(null);
    try {
      const resp = await broker.cancelTask(task?.task_id);
      if (resp) {
        syncTaskFromResponse(resp.task);
      } else {
        setStatusMessage('Cancelled.');
      }
      inputRef.current?.focus();
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : String(err));
    }
  }, [broker, syncTaskFromResponse, task?.task_id]);

  // Escape cancels a pending preview
  useEffect(() => {
    const onKeyDown = (ev: KeyboardEvent) => {
      if (ev.key === 'Escape' && task?.phase === 'preview') {
        ev.preventDefault();
        void handleCancel();
      }
    };
    window.addEventListener('keydown', onKeyDown);
    return () => window.removeEventListener('keydown', onKeyDown);
  }, [task?.phase, handleCancel]);

  const handleVoiceToggle = async () => {
    setErrorBanner(null);
    try {
      if (listening) {
        await broker.endListening();
        setListening(false);
      } else {
        const started = await broker.beginListening();
        setListening(started);
      }
    } catch (err) {
      setListening(false);
      setErrorBanner(err instanceof Error ? err.message : String(err));
    }
  };

  const handleOpenResult = async (action: 'open' | 'show_in_folder') => {
    const resultId = task?.outcome?.result_id;
    if (!resultId) return;
    setErrorBanner(null);
    try {
      const msg = await broker.openResult(resultId, action);
      setStatusMessage(msg);
    } catch (err) {
      setErrorBanner(err instanceof Error ? err.message : String(err));
    }
  };

  const isTaskActive =
    task !== null &&
    !['idle', 'completed', 'failed', 'cancelled', 'partial'].includes(task.phase);

  return (
    <main
      className="min-h-screen p-4 sm:p-6 max-w-3xl mx-auto flex flex-col gap-4"
      aria-label="M.E.D.H.A. Command Palette"
    >
      {/* Header */}
      <header className="flex items-center justify-between gap-3">
        <div className="flex items-center gap-3">
          <MedhaMark size={34} />
          <div>
            <h1 className="text-lg font-bold tracking-tight">M.E.D.H.A.</h1>
            <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>
              Multimodal Enhanced Digital Help Assistant • Text-only offline ready
            </p>
          </div>
        </div>
        <div className="flex items-center gap-2">
          <WaveformMeter listening={listening} level={audioLevel} />
          {isTaskActive && (
            <button
              type="button"
              onClick={() => void handleCancel()}
              className="px-3 py-1.5 rounded-lg text-xs font-semibold border cursor-pointer"
              style={{
                borderColor: 'var(--warning-amber)',
                backgroundColor: 'var(--warning-surface)',
                color: 'var(--warning-amber)',
              }}
            >
              Stop
            </button>
          )}
          <button
            type="button"
            onClick={() => setShowSettings((s) => !s)}
            className="px-3 py-1.5 rounded-lg text-xs font-medium border cursor-pointer"
            style={{
              borderColor: 'var(--border-subtle)',
              backgroundColor: 'var(--bg-elevated)',
            }}
          >
            {showSettings ? 'Palette' : 'Settings'}
          </button>
        </div>
      </header>

      {showSettings ? (
        <SettingsDrawer
          prefs={prefs}
          models={models}
          onSavePrefs={async (next) => {
            try {
              const saved = await broker.savePreferences(next);
              setPrefs(saved);
            } catch {
              setPrefs(next);
            }
          }}
          onClearHistory={async () => {
            await broker.clearHistory();
          }}
          onExportDiagnostics={() => broker.exportRedactedDiagnostics()}
          onClose={() => setShowSettings(false)}
        />
      ) : (
        <>
          {/* Command Input Card */}
          <form
            onSubmit={(e) => void handleSubmit(e)}
            className="rounded-xl border p-4 space-y-3"
            style={{
              backgroundColor: 'var(--bg-elevated)',
              borderColor: 'var(--border-subtle)',
            }}
          >
            <div className="flex items-center justify-between text-xs" style={{ color: 'var(--text-secondary)' }}>
              <span>Scope: Desktop (.txt) • No cloud fallback</span>
              <span>
                {prefs.launcher_shortcut} • Esc cancels preview • {prefs.stop_shortcut} Stop
              </span>
            </div>

            <div className="flex gap-2">
              <label htmlFor="medha-command-input" className="sr-only">
                Type a command
              </label>
              <input
                id="medha-command-input"
                ref={inputRef}
                type="text"
                value={command}
                onChange={(e) => setCommand(e.target.value)}
                placeholder="Type a command"
                className="flex-1 rounded-lg border px-3.5 py-2.5 text-sm"
                style={{
                  backgroundColor: 'var(--bg-input)',
                  borderColor: 'var(--border-subtle)',
                  color: 'var(--text-primary)',
                }}
              />
              <button
                type="button"
                onClick={() => void handleVoiceToggle()}
                aria-pressed={listening}
                className="px-3 py-2 rounded-lg border text-xs font-medium cursor-pointer"
                style={{
                  borderColor: listening ? 'var(--accent-mint)' : 'var(--border-subtle)',
                  backgroundColor: listening ? 'var(--accent-mint)' : 'transparent',
                  color: listening ? 'var(--accent-mint-ink)' : 'var(--text-primary)',
                }}
              >
                {listening ? 'Stop mic' : 'Hold / Toggle mic'}
              </button>
              <button
                type="submit"
                className="px-4 py-2 rounded-lg text-sm font-semibold cursor-pointer"
                style={{
                  backgroundColor: 'var(--accent-mint)',
                  color: 'var(--accent-mint-ink)',
                }}
              >
                Review
              </button>
            </div>

            {/* Example chips */}
            <div className="flex flex-wrap gap-2" aria-label="Example commands">
              {EXAMPLE_COMMANDS.map((example) => (
                <button
                  key={example}
                  type="button"
                  onClick={() => {
                    setCommand(example);
                    inputRef.current?.focus();
                  }}
                  className="text-xs px-2.5 py-1 rounded-md border cursor-pointer"
                  style={{
                    borderColor: 'var(--border-subtle)',
                    backgroundColor: 'var(--bg-input)',
                    color: 'var(--text-secondary)',
                  }}
                >
                  {example}
                </button>
              ))}
            </div>
          </form>

          {/* Live Status Announcement */}
          <div
            role="status"
            aria-live="polite"
            data-seq={lastSequence}
            className="text-xs px-3 py-2 rounded-lg border flex items-center justify-between"
            style={{
              backgroundColor: 'var(--bg-elevated)',
              borderColor: 'var(--border-subtle)',
              color: 'var(--text-secondary)',
            }}
          >
            <span>{statusMessage}</span>
            {task && <span className="font-mono uppercase">{task.phase}</span>}
          </div>

          {errorBanner && (
            <div
              role="alert"
              className="text-xs px-3.5 py-2.5 rounded-lg border"
              style={{
                backgroundColor: 'var(--danger-surface)',
                borderColor: 'var(--danger-rose)',
                color: 'var(--danger-rose)',
              }}
            >
              {errorBanner}
            </div>
          )}

          {/* Preview Panel */}
          {task?.phase === 'preview' && task.plan && (
            <section
              aria-label="Action preview"
              className="rounded-xl border p-4 space-y-3"
              style={{
                backgroundColor: 'var(--bg-elevated)',
                borderColor: 'var(--accent-mint)',
              }}
            >
              <div className="flex items-center justify-between gap-2">
                <h2 className="text-sm font-semibold">Review before execution</h2>
                <span className="text-xs font-mono" style={{ color: 'var(--accent-mint)' }}>
                  1-use approval bound
                </span>
              </div>

              <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                {task.plan.preview_summary}
              </p>

              {task.plan.scope.kind === 'file_write' && (
                <>
                  {task.plan.scope.sync_warning && (
                    <div
                      role="note"
                      className="text-xs px-3 py-2 rounded-lg border"
                      style={{
                        backgroundColor: 'var(--warning-surface)',
                        borderColor: 'var(--warning-amber)',
                        color: 'var(--warning-amber)',
                      }}
                    >
                      {task.plan.scope.sync_warning}
                    </div>
                  )}

                  <div className="grid gap-2 sm:grid-cols-2 text-xs">
                    <div>
                      <label htmlFor="draft-folder" className="block mb-1 font-medium">
                        Resolved destination
                      </label>
                      <input
                        id="draft-folder"
                        type="text"
                        readOnly
                        value={task.plan.scope.parent_display_path}
                        className="w-full rounded border px-2.5 py-1.5"
                        style={{
                          backgroundColor: 'var(--bg-input)',
                          borderColor: 'var(--border-subtle)',
                          color: 'var(--text-secondary)',
                        }}
                      />
                    </div>
                    <div>
                      <label htmlFor="draft-filename" className="block mb-1 font-medium">
                        Filename (.txt only)
                      </label>
                      <input
                        id="draft-filename"
                        type="text"
                        value={draftName}
                        onChange={(e) => {
                          setDraftName(e.target.value);
                          setDirtyDraft(true);
                        }}
                        className="w-full rounded border px-2.5 py-1.5"
                        style={{
                          backgroundColor: 'var(--bg-input)',
                          borderColor: 'var(--border-subtle)',
                          color: 'var(--text-primary)',
                        }}
                      />
                    </div>
                  </div>

                  <div>
                    <label htmlFor="draft-body" className="block text-xs font-medium mb-1">
                      Exact UTF-8 text to save
                    </label>
                    <textarea
                      id="draft-body"
                      rows={4}
                      value={draftText}
                      onChange={(e) => {
                        setDraftText(e.target.value);
                        setDirtyDraft(true);
                      }}
                      className="w-full rounded-lg border p-2.5 text-sm"
                      style={{
                        backgroundColor: 'var(--bg-input)',
                        borderColor: 'var(--border-subtle)',
                        color: 'var(--text-primary)',
                      }}
                    />
                  </div>
                </>
              )}

              <div className="flex flex-wrap items-center justify-end gap-2">
                {dirtyDraft && task.plan.scope.kind === 'file_write' && (
                  <button
                    type="button"
                    onClick={() => void handleApplyDraftEdit()}
                    className="px-3 py-1.5 rounded-lg border text-xs font-medium cursor-pointer"
                    style={{
                      borderColor: 'var(--warning-amber)',
                      color: 'var(--warning-amber)',
                    }}
                  >
                    Recalculate approval
                  </button>
                )}
                <button
                  type="button"
                  onClick={() => void handleCancel()}
                  className="px-3.5 py-2 rounded-lg border text-xs font-medium cursor-pointer"
                  style={{ borderColor: 'var(--border-subtle)' }}
                >
                  Cancel
                </button>
                <button
                  type="button"
                  onClick={() => void handleApprove()}
                  className="px-4 py-2 rounded-lg text-xs font-semibold cursor-pointer"
                  style={{
                    backgroundColor: 'var(--accent-mint)',
                    color: 'var(--accent-mint-ink)',
                  }}
                >
                  {task.plan.scope.kind === 'file_read' ? 'Open' : 'Save'}
                </button>
              </div>
            </section>
          )}

          {/* Result Panel */}
          {task && task.outcome && ['completed', 'failed', 'partial'].includes(task.phase) && (
            <section
              aria-label="Task result"
              className="rounded-xl border p-4 space-y-2.5"
              style={{
                backgroundColor: 'var(--bg-elevated)',
                borderColor:
                  task.phase === 'completed' ? 'var(--accent-mint)' : 'var(--warning-amber)',
              }}
            >
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-semibold">
                  {task.phase === 'completed' ? 'Verified Result' : 'Attention Required'}
                </h2>
                {task.outcome.bytes_written !== null && (
                  <span className="text-xs font-mono" style={{ color: 'var(--accent-mint)' }}>
                    {task.outcome.bytes_written} bytes verified
                  </span>
                )}
              </div>
              <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>
                {task.outcome.summary}
              </p>
              {task.outcome.verified_path && (
                <p className="text-xs font-mono break-all">{task.outcome.verified_path}</p>
              )}
              {task.outcome.recovery_hint && (
                <p className="text-xs" style={{ color: 'var(--warning-amber)' }}>
                  {task.outcome.recovery_hint}
                </p>
              )}
              {task.outcome.result_id && (
                <div className="flex gap-2 pt-1">
                  {task.outcome.can_open && (
                    <button
                      type="button"
                      onClick={() => void handleOpenResult('open')}
                      className="px-3.5 py-1.5 rounded-lg text-xs font-semibold cursor-pointer"
                      style={{
                        backgroundColor: 'var(--accent-mint)',
                        color: 'var(--accent-mint-ink)',
                      }}
                    >
                      Open
                    </button>
                  )}
                  {task.outcome.can_show_in_folder && (
                    <button
                      type="button"
                      onClick={() => void handleOpenResult('show_in_folder')}
                      className="px-3.5 py-1.5 rounded-lg border text-xs font-medium cursor-pointer"
                      style={{ borderColor: 'var(--border-subtle)' }}
                    >
                      Show in folder
                    </button>
                  )}
                </div>
              )}
            </section>
          )}
        </>
      )}
    </main>
  );
};

export default App;
