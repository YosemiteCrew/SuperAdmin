import type { AuditSeverity } from './audit';

export const SEVERITY_BADGE: Partial<Record<AuditSeverity, string>> = {
  warning: 'border-[color:var(--warn-border)] bg-[var(--warn-bg)] text-[color:var(--warn-text)]',
  danger:
    'border-[color:var(--danger-border)] bg-[var(--danger-bg)] text-[color:var(--danger-text)]',
};

export function formatTimestamp(ms: number): string {
  return new Date(ms).toLocaleString('en-US', {
    year: 'numeric',
    month: 'short',
    day: 'numeric',
    hour: 'numeric',
    minute: '2-digit',
  });
}

export function renderEmpty(className: string, fallback: string, message = fallback) {
  return <div className={className}>{message}</div>;
}
