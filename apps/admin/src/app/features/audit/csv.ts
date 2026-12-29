import { auditCsv, auditDownloadRow } from '@/app/lib/native';

import { AUDIT_META } from './audit';
import type { AuditEvent } from './types';

/** Serialises events to a CSV string with a header row (newest first). */
export function eventsToCsv(events: AuditEvent[]): string {
  return auditCsv(
    events.map((event) =>
      auditDownloadRow(
        (key) => event[key],
        () => new Date(event.at).toISOString(),
        () => AUDIT_META[event.action]?.label
      )
    )
  );
}
