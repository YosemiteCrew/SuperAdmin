'use server';

import { requireSuperAdmin } from '@/app/config/backend';
import { eventsToCsv } from '@/app/features/audit/csv';
import { parseAuditFilters, type AuditFilterFields } from '@/app/features/audit/filter';
import { getFilteredAuditEvents } from '@/app/features/audit/store';

export type AuditExportFilters = AuditFilterFields;

export async function exportAuditAction(filters: AuditExportFilters): Promise<string> {
  await requireSuperAdmin();
  const events = await getFilteredAuditEvents(parseAuditFilters(filters));
  return eventsToCsv(events);
}
