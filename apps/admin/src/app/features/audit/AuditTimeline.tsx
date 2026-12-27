import { auditViewEmpty, auditViewRow } from '@/app/lib/native';
import { AUDIT_META, AUDIT_SEVERITY_LABELS, describeAuditEvent, type AuditSeverity } from './audit';
import { formatTimestamp, renderEmpty, SEVERITY_BADGE } from './display';
import type { AuditEvent } from './types';

// The dot is decoration. Severity is carried by the screen-reader word below
// it and, for warning and danger, by a visible badge beside the action.
const SEVERITY_DOT: Record<AuditSeverity, string> = {
  info: 'bg-[var(--ink-faint)]',
  warning: 'bg-[var(--warn)]',
  danger: 'bg-[var(--danger)]',
};

export function AuditTimeline({
  events,
  emptyMessage,
  showTarget = false,
}: Readonly<{ events: AuditEvent[]; emptyMessage?: string; showTarget?: boolean }>) {
  const size = events.length;
  const empty = auditViewEmpty(true, typeof size === 'number' ? size : Number.NaN);
  if (empty !== undefined) {
    return renderEmpty('p-5 text-[13.5px] text-[color:var(--ink-faint)]', empty, emptyMessage);
  }

  return (
    <ul className="flex flex-col">
      {events.map((event) => {
        const level = AUDIT_META[event.action]?.severity;
        const row = auditViewRow(level, true, Boolean(showTarget));
        const severity = row.severity ?? level;
        return (
          <li
            key={event.id}
            className="flex items-start gap-3 border-b border-[var(--hairline)] px-5 py-3 last:border-b-0"
          >
            <span
              aria-hidden
              className={`mt-1.5 inline-block h-2 w-2 flex-none rounded-full ${SEVERITY_DOT[severity]}`}
            />
            <div className="flex flex-col gap-0.5">
              <span className="text-[13.5px] text-[color:var(--ink)]">
                <span className="sr-only">{AUDIT_SEVERITY_LABELS[severity]}: </span>
                {row.describe
                  ? describeAuditEvent(event)
                  : (AUDIT_META[event.action]?.label ?? event.action)}
                {row.badge ? (
                  <span
                    aria-hidden
                    className={`ml-2 inline-flex items-center rounded-full border px-[7px] py-[1.5px] text-[9.5px] font-bold uppercase tracking-[0.06em] ${SEVERITY_BADGE[severity]}`}
                  >
                    {AUDIT_SEVERITY_LABELS[severity]}
                  </span>
                ) : null}
              </span>
              <span className="text-[11.5px] text-[color:var(--ink-faint)]">
                by {event.actorEmail} ·{' '}
                <time dateTime={new Date(event.at).toISOString()}>{formatTimestamp(event.at)}</time>
              </span>
            </div>
          </li>
        );
      })}
    </ul>
  );
}
