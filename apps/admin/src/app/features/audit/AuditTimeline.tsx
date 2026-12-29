import { renderEntries } from './display';
import type { AuditEvent } from './types';

export function AuditTimeline({
  events,
  emptyMessage,
  showTarget = false,
}: Readonly<{ events: AuditEvent[]; emptyMessage?: string; showTarget?: boolean }>) {
  return renderEntries(events, emptyMessage, 'timeline', showTarget);
}
