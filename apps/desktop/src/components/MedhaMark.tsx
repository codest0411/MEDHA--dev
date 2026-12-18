import React from 'react';

export const MedhaMark: React.FC<{ size?: number }> = ({ size = 28 }) => (
  <svg
    width={size}
    height={size}
    viewBox="0 0 64 64"
    fill="none"
    aria-hidden="true"
    className="shrink-0"
  >
    <rect
      x="3"
      y="3"
      width="58"
      height="58"
      rx="14"
      fill="var(--bg-input)"
      stroke="var(--accent-mint)"
      strokeWidth="3"
    />
    <path
      d="M16 47V17H22.5L32 32.5L41.5 17H48V47H41.5V28L32 42.5L22.5 28V47H16Z"
      fill="var(--accent-mint)"
    />
    <circle cx="32" cy="13" r="3" fill="var(--text-primary)" />
  </svg>
);
