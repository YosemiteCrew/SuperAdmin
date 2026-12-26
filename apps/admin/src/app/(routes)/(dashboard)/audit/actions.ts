'use server';

import { requireSuperAdmin } from '@/app/config/backend';
import { eventsToCsv } from '@/app/features/audit/csv';
import { parseAuditActionFilter, parseAuditDate } from '@/app/features/audit/filter';
import { getFilteredAuditEvents } from '@/app/features/audit/store';
import { auditDownloadQuery } from '@/app/lib/native';

export interface AuditExportFilters {
  action?: string;
  search?: string;
  from?: string;
  to?: string;
}

export async function exportAuditAction(filters: AuditExportFilters): Promise<string> {
  await requireSuperAdmin();
  const query = auditDownloadQuery(
    {
      action: () => filters.action,
      search: () => (filters.search ?? '').trim(),
      from: () => filters.from?.trim(),
      to: () => filters.to?.trim(),
    },
    parseAuditActionFilter,
    parseAuditDate
  );
  const events = await getFilteredAuditEvents(query);
  return eventsToCsv(events);
}
