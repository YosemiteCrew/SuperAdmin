import { renderEntries } from './display';
import type { AuditEvent } from './types';

export function AuditTable({
  events,
  emptyMessage,
}: Readonly<{ events: AuditEvent[]; emptyMessage?: string }>) {
  return renderEntries(events, emptyMessage, 'table');
}
