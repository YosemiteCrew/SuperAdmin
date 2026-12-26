import { auditCsv } from '@superadmin/native';

import { AUDIT_META } from './audit';
import type { AuditEvent } from './types';

/** Serialises events to a CSV string with a header row (newest first). */
export function eventsToCsv(events: AuditEvent[]): string {
  return auditCsv(
    events.map((event) => [
      new Date(event.at).toISOString(),
      AUDIT_META[event.action]?.label ?? event.action,
      event.actorEmail,
      event.targetType,
      event.targetLabel ?? '',
      event.targetId,
    ])
  );
}
