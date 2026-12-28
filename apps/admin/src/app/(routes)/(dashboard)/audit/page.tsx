import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import { IoCalendarClearOutline, IoSearchOutline } from 'react-icons/io5';

import { requireSuperAdmin } from '@/app/config/backend';
import { AUDIT_SEVERITY_LABELS } from '@/app/features/audit/audit';
import { AuditIntegrityBanner } from '@/app/features/audit/AuditIntegrityBanner';
import { AuditTable } from '@/app/features/audit/AuditTable';
import { parseAuditFilters, parsePage } from '@/app/features/audit/filter';
import { getAuditEventPage, verifyAuditChain } from '@/app/features/audit/store';
import { auditHref as buildAuditHref, auditViewPage } from '@/app/lib/native';
import { scalarSearchParam, type SearchParam } from '@/app/lib/searchParams';

import { ExportAuditButton } from './ExportAuditButton';

export const metadata: Metadata = {
  title: 'Audit log',
};

type SearchParams = {
  action?: SearchParam;
  q?: SearchParam;
  from?: SearchParam;
  to?: SearchParam;
  page?: SearchParam;
};

export default async function AuditLogPage({
  searchParams,
}: Readonly<{ searchParams: Promise<SearchParams> }>) {
  await requireSuperAdmin('page');
  const { action, q, from, to, page } = await searchParams;
  const fromRaw = (scalarSearchParam(from) ?? '').trim();
  const toRaw = (scalarSearchParam(to) ?? '').trim();
  const filters = parseAuditFilters({
    action: scalarSearchParam(action),
    search: scalarSearchParam(q),
    from: fromRaw,
    to: toRaw,
  });
  const { action: activeAction, search: searchTerm } = filters;
  const hrefBase = { action: activeAction, search: searchTerm, from: fromRaw, to: toRaw };

  // verifyAuditChain reads the raw stored log (with chain fields); the public
  // reader returns projected events. Run both reads concurrently.
  const requestedPage = parsePage(scalarSearchParam(page));
  const [auditPage, integrity] = await Promise.all([
    getAuditEventPage(filters, requestedPage),
    verifyAuditChain(),
  ]);

  const { info, warning, danger } = AUDIT_SEVERITY_LABELS;
  return auditViewPage(
    {
      page: auditPage.page,
      totalPages: auditPage.totalPages,
      total: auditPage.total,
      requested: requestedPage,
      hasEvents: auditPage.hasEvents,
      unavailable: auditPage.unavailable ?? false,
      severities: [info, warning, danger],
    },
    createElement,
    {
      Search: IoSearchOutline,
      Calendar: IoCalendarClearOutline,
      Integrity: AuditIntegrityBanner,
      Export: ExportAuditButton,
      Table: AuditTable,
      Link,
    },
    {
      ...hrefBase,
      filters: hrefBase,
      integrity,
      get events() {
        return auditPage.items;
      },
    },
    (destination) => buildAuditHref({ ...hrefBase, page: destination })
  );
}
