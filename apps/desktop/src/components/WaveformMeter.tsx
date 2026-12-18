import React from 'react';

interface WaveformMeterProps {
  listening: boolean;
  level: number; // 0.0 to 1.0 real microphone RMS
}

const BAR_WEIGHTS = [0.35, 0.65, 0.95, 0.75, 0.45];

export const WaveformMeter: React.FC<WaveformMeterProps> = ({ listening, level }) => {
  const clamped = Math.max(0, Math.min(1, level));
  return (
    <div
      className="flex items-center gap-1 h-6 px-2 rounded border"
      style={{
        borderColor: listening ? 'var(--accent-mint)' : 'var(--border-subtle)',
        backgroundColor: 'var(--bg-input)',
      }}
      role="status"
      aria-label={listening ? 'Listening audio level meter' : 'Microphone idle'}
    >
      {BAR_WEIGHTS.map((weight, idx) => {
        const heightPct = listening ? Math.max(18, Math.round(clamped * weight * 100)) : 18;
        return (
          <span
            key={idx}
            className="w-1 rounded-full transition-all duration-100"
            style={{
              height: `${heightPct}%`,
              backgroundColor: listening ? 'var(--accent-mint)' : 'var(--border-subtle)',
            }}
          />
        );
      })}
      <span className="ml-1.5 text-xs font-medium" style={{ color: 'var(--text-secondary)' }}>
        {listening ? 'Listening' : 'Typed'}
      </span>
    </div>
  );
};
