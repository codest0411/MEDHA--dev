import { render, screen, fireEvent, waitFor } from '@testing-library/react';
import { describe, it, expect, vi } from 'vitest';
import App from './App';
import type { BrokerClient } from './ipc';
import type { SubmitResponse } from './types';

function createMockBroker(): BrokerClient {
  const previewResp: SubmitResponse = {
    task: {
      task_id: 'task-1',
      phase: 'preview',
      sequence: 2,
      command_text: 'Write "Hello M.E.D.H.A." to Life.txt on desktop',
      plan: {
        plan_id: 'plan-1',
        task_id: 'task-1',
        actions: [{ action: 'stage_and_commit_txt' }, { action: 'verify_file_bytes' }],
        scope: {
          kind: 'file_write',
          parent_dir_identity: 'win:1:2:3',
          parent_display_path: 'C:\\Users\\Student\\OneDrive\\Desktop',
          dest_name: 'Life.txt',
          content_sha256: 'abc',
          byte_len: 18,
          sync_warning:
            'Warning: This folder appears to be managed by OneDrive or another sync service.',
        },
        draft_text: 'Hello M.E.D.H.A.',
        preview_summary: "Create 'Life.txt' in C:\\Users\\Student\\OneDrive\\Desktop",
      },
      approval: {
        token_id: 'tok-1',
        task_id: 'task-1',
        plan_digest_sha256: 'digest-1',
        issued_at_ms: 100,
        expires_at_ms: 999999,
        consumed: false,
        invalidated: false,
      },
      outcome: null,
      error_code: null,
      short_message: "Create 'Life.txt'",
    },
    events: [],
  };

  const completedResp: SubmitResponse = {
    task: {
      ...previewResp.task,
      phase: 'completed',
      sequence: 5,
      short_message: 'Saved and verified',
      outcome: {
        result_id: 'res-1',
        verified_path: 'C:\\Users\\Student\\OneDrive\\Desktop\\Life.txt',
        verified_sha256: 'abc',
        bytes_written: 18,
        can_open: true,
        can_show_in_folder: true,
        summary: 'Saved and verified Life.txt (18 bytes).',
        recovery_hint: null,
      },
    },
    events: [],
  };

  return {
    submitText: vi.fn().mockResolvedValue(previewResp),
    updateDraft: vi.fn().mockResolvedValue(previewResp),
    beginListening: vi.fn().mockRejectedValue(new Error('MODEL_UNAVAILABLE')),
    endListening: vi.fn().mockResolvedValue(false),
    selectScope: vi.fn().mockResolvedValue(previewResp),
    approvePlan: vi.fn().mockResolvedValue(completedResp),
    cancelTask: vi.fn().mockResolvedValue({
      task: { ...previewResp.task, phase: 'cancelled', sequence: 3, short_message: 'Cancelled.' },
      events: [],
    }),
    getTask: vi.fn().mockResolvedValue(null),
    openResult: vi.fn().mockResolvedValue('Opened Life.txt'),
    clearHistory: vi.fn().mockResolvedValue(0),
    getPreferences: vi.fn().mockResolvedValue({
      theme: 'dark',
      reduced_motion: false,
      launcher_shortcut: 'Ctrl+Space',
      stop_shortcut: 'Ctrl+Alt+Pause',
      history_enabled: false,
      granted_folders: [],
      voice_feedback_muted: true,
    }),
    savePreferences: vi.fn().mockImplementation(async (p) => p),
    listModelCatalog: vi.fn().mockResolvedValue([]),
    exportRedactedDiagnostics: vi.fn().mockResolvedValue({
      schema_version: 1,
      history_enabled: false,
      task_log_count: 0,
      registered_models: [],
      recent_outcomes: [],
    }),
    subscribeEvents: vi.fn().mockResolvedValue(() => {}),
  };
}

describe('M.E.D.H.A. Command Palette', () => {
  it('renders Type a command immediately and completes literal preview -> save -> open flow', async () => {
    const broker = createMockBroker();
    render(<App broker={broker} />);

    const input = screen.getByPlaceholderText('Type a command');
    fireEvent.change(input, {
      target: { value: 'Write "Hello M.E.D.H.A." to Life.txt on desktop' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Review' }));

    await waitFor(() => {
      expect(screen.getByText('Review before execution')).toBeInTheDocument();
    });
    expect(screen.getByRole('note')).toHaveTextContent(/OneDrive/);

    fireEvent.click(screen.getByRole('button', { name: 'Save' }));
    await waitFor(() => {
      expect(screen.getByText('Verified Result')).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Open' }));
    await waitFor(() => {
      expect(broker.openResult).toHaveBeenCalledWith('res-1', 'open');
    });
  });

  it('opens settings and toggles high-contrast and clears history', async () => {
    const broker = createMockBroker();
    render(<App broker={broker} />);

    fireEvent.click(screen.getByRole('button', { name: 'Settings' }));
    await waitFor(() => {
      expect(screen.getByText(/Settings & Local Models/)).toBeInTheDocument();
    });

    fireEvent.click(screen.getByRole('button', { name: 'high contrast' }));
    await waitFor(() => {
      expect(broker.savePreferences).toHaveBeenCalled();
    });

    fireEvent.click(screen.getByRole('button', { name: 'Clear history now' }));
    await waitFor(() => {
      expect(broker.clearHistory).toHaveBeenCalled();
    });
  });

  it('cancels pending preview when Escape is pressed', async () => {
    const broker = createMockBroker();
    render(<App broker={broker} />);

    fireEvent.change(screen.getByPlaceholderText('Type a command'), {
      target: { value: 'Write "hi" to Note.txt on desktop' },
    });
    fireEvent.click(screen.getByRole('button', { name: 'Review' }));

    await waitFor(() => {
      expect(screen.getByText('Review before execution')).toBeInTheDocument();
    });

    fireEvent.keyDown(window, { key: 'Escape' });
    await waitFor(() => {
      expect(broker.cancelTask).toHaveBeenCalledWith('task-1');
    });
  });
});
