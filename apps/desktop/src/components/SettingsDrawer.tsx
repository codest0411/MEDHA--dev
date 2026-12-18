import React, { useState } from 'react';
import type {
  AppPreferences,
  ModelManifestEntry,
  RedactedDiagnostics,
  ThemeMode,
} from '../types';

interface SettingsDrawerProps {
  prefs: AppPreferences;
  models: ModelManifestEntry[];
  onSavePrefs: (next: AppPreferences) => Promise<void>;
  onClearHistory: () => Promise<void>;
  onExportDiagnostics: () => Promise<RedactedDiagnostics>;
  onClose: () => void;
}

function formatBytes(bytes: number): string {
  if (bytes >= 1_000_000_000) {
    return `${(bytes / 1_000_000_000).toFixed(2)} GB`;
  }
  return `${Math.round(bytes / 1_000_000)} MB`;
}

export const SettingsDrawer: React.FC<SettingsDrawerProps> = ({
  prefs,
  models,
  onSavePrefs,
  onClearHistory,
  onExportDiagnostics,
  onClose,
}) => {
  const [diagText, setDiagText] = useState<string | null>(null);
  const [notice, setNotice] = useState<string | null>(null);

  const updateTheme = (theme: ThemeMode) => {
    void onSavePrefs({ ...prefs, theme });
  };

  return (
    <section
      aria-label="M.E.D.H.A. Settings"
      className="rounded-xl border p-4 space-y-4"
      style={{
        backgroundColor: 'var(--bg-elevated)',
        borderColor: 'var(--border-subtle)',
      }}
    >
      <div className="flex items-center justify-between">
        <h2 className="text-base font-semibold">Settings &amp; Local Models</h2>
        <button
          type="button"
          onClick={onClose}
          className="px-3 py-1.5 rounded-lg border text-sm font-medium cursor-pointer"
          style={{ borderColor: 'var(--border-subtle)', color: 'var(--text-primary)' }}
        >
          Back to palette
        </button>
      </div>

      {notice && (
        <p
          role="status"
          className="text-xs px-3 py-2 rounded border"
          style={{
            borderColor: 'var(--accent-mint)',
            backgroundColor: 'var(--bg-input)',
          }}
        >
          {notice}
        </p>
      )}

      {/* Appearance & Accessibility */}
      <div className="space-y-2">
        <h3 className="text-sm font-semibold">Appearance &amp; Accessibility</h3>
        <div className="flex flex-wrap gap-2">
          {(['dark', 'light', 'high-contrast'] as ThemeMode[]).map((mode) => (
            <button
              key={mode}
              type="button"
              aria-pressed={prefs.theme === mode}
              onClick={() => updateTheme(mode)}
              className="px-3 py-1.5 rounded-lg border text-xs font-medium capitalize cursor-pointer"
              style={{
                borderColor: prefs.theme === mode ? 'var(--accent-mint)' : 'var(--border-subtle)',
                backgroundColor: prefs.theme === mode ? 'var(--accent-mint)' : 'transparent',
                color: prefs.theme === mode ? 'var(--accent-mint-ink)' : 'var(--text-primary)',
              }}
            >
              {mode.replace('-', ' ')}
            </button>
          ))}
          <label className="inline-flex items-center gap-2 text-xs ml-2 cursor-pointer">
            <input
              type="checkbox"
              checked={prefs.reduced_motion}
              onChange={(e) => void onSavePrefs({ ...prefs, reduced_motion: e.target.checked })}
            />
            Reduced motion
          </label>
        </div>
      </div>

      {/* Shortcuts */}
      <div className="space-y-1 text-xs" style={{ color: 'var(--text-secondary)' }}>
        <h3 className="text-sm font-semibold" style={{ color: 'var(--text-primary)' }}>
          Shortcuts &amp; Emergency Stop
        </h3>
        <p>
          Global Launcher: <code>{prefs.launcher_shortcut}</code> • Emergency Stop:{' '}
          <code>{prefs.stop_shortcut}</code> (tray menu fallback always active).
        </p>
      </div>

      {/* Local Models */}
      <div className="space-y-2">
        <h3 className="text-sm font-semibold">Local Model Inventory (Optional)</h3>
        <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>
          Text-only typed commands and literal file saves work offline with zero downloads. Models
          are verified by SHA-256 checksum before activation.
        </p>
        {models.length === 0 ? (
          <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>
            Model catalog unavailable outside desktop broker.
          </p>
        ) : (
          <ul className="space-y-2">
            {models.map((m) => (
              <li
                key={m.id}
                className="rounded-lg border p-2.5 text-xs space-y-1"
                style={{
                  borderColor: 'var(--border-subtle)',
                  backgroundColor: 'var(--bg-input)',
                }}
              >
                <div className="flex items-center justify-between gap-2">
                  <strong>{m.display_name}</strong>
                  <span
                    className="px-2 py-0.5 rounded font-mono"
                    style={{
                      border: '1px solid var(--border-subtle)',
                      color: 'var(--accent-mint)',
                    }}
                  >
                    {m.status}
                  </span>
                </div>
                <div style={{ color: 'var(--text-secondary)' }}>
                  License: {m.license_id} • Size: {formatBytes(m.byte_size)} • Disk req:{' '}
                  {formatBytes(m.disk_requirement_bytes)} • Rev: {m.revision}
                </div>
                <div style={{ color: 'var(--text-secondary)' }}>
                  Checksum: {m.expected_sha256 ?? 'Pending reviewed release pin'}
                </div>
              </li>
            ))}
          </ul>
        )}
      </div>

      {/* Privacy & History */}
      <div className="space-y-2">
        <h3 className="text-sm font-semibold">Privacy &amp; Diagnostics</h3>
        <label className="flex items-center gap-2 text-xs cursor-pointer">
          <input
            type="checkbox"
            checked={prefs.history_enabled}
            onChange={(e) => void onSavePrefs({ ...prefs, history_enabled: e.target.checked })}
          />
          Keep redacted task log (7-day retention; off by default; never stores text, audio,
          screenshots, or full paths)
        </label>
        <div className="flex flex-wrap gap-2">
          <button
            type="button"
            onClick={async () => {
              await onClearHistory();
              setNotice('Redacted task history cleared.');
            }}
            className="px-3 py-1.5 rounded-lg border text-xs font-medium cursor-pointer"
            style={{ borderColor: 'var(--border-subtle)' }}
          >
            Clear history now
          </button>
          <button
            type="button"
            onClick={async () => {
              const diag = await onExportDiagnostics();
              setDiagText(JSON.stringify(diag, null, 2));
            }}
            className="px-3 py-1.5 rounded-lg border text-xs font-medium cursor-pointer"
            style={{ borderColor: 'var(--border-subtle)' }}
          >
            View redacted diagnostics
          </button>
        </div>
        {diagText && (
          <pre
            className="text-xs p-2.5 rounded border overflow-x-auto max-h-40"
            style={{
              backgroundColor: 'var(--bg-input)',
              borderColor: 'var(--border-subtle)',
            }}
          >
            {diagText}
          </pre>
        )}
      </div>

      <p className="text-xs" style={{ color: 'var(--text-secondary)' }}>
        M.E.D.H.A. — Multimodal Enhanced Digital Help Assistant • Apache-2.0 • Local-first Windows
        assistant.
      </p>
    </section>
  );
};
