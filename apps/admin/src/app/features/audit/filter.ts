import { auditDayBound, auditDownloadQuery, auditPage, auditRequestedPage } from '@/app/lib/native';

import { AUDIT_META } from './audit';
import type { AuditAction } from './types';

export type AuditActionFilter = AuditAction | 'all';

const KNOWN_ACTIONS: ReadonlySet<string> = new Set(Object.keys(AUDIT_META));

/** Coerces an untrusted query-param value into a known action filter. */
export function parseAuditActionFilter(value: string | undefined): AuditActionFilter {
  return value && KNOWN_ACTIONS.has(value) ? (value as AuditAction) : 'all';
}

export interface AuditFilterOptions {
  action?: AuditActionFilter;
  search?: string;
  from?: number;
  to?: number;
}

export interface AuditFilterFields {
  action?: string;
  search?: string;
  from?: string;
  to?: string;
}

export { filterAuditEvents } from '@/app/lib/native';

/**
 * Parses a `YYYY-MM-DD` query value into an epoch-ms bound. `end` extends to the
 * last millisecond of that day so the range is inclusive. Returns undefined for
 * empty/invalid input.
 */
export function parseAuditDate(
  value: string | undefined,
  boundary: 'start' | 'end'
): number | undefined {
  if (!value) return undefined;
  return auditDayBound(Date.parse(value), boundary === 'end');
}

/** Use the same inclusive date range for the displayed history and its download. */
export function parseAuditFilters(fields: AuditFilterFields) {
  const { action, search, from, to } = auditDownloadQuery(
    {
      action: () => fields.action,
      search: () => (fields.search ?? '').trim(),
      from: () => fields.from?.trim(),
      to: () => fields.to?.trim(),
    },
    parseAuditActionFilter,
    parseAuditDate
  );
  if (action === undefined || search === undefined) {
    throw new Error('Incomplete audit filters');
  }
  return { action, search, from, to };
}

export const AUDIT_PAGE_SIZE = 25;

/** Coerces an untrusted page query value into a positive integer (defaults to 1). */
export function parsePage(value: string | undefined): number {
  return auditRequestedPage(Number(value));
}

export interface Paginated<T> {
  items: T[];
  page: number;
  totalPages: number;
  total: number;
}

/** Clamps `page` into range and returns that slice plus paging metadata. */
export function paginate<T>(items: T[], page: number, pageSize = AUDIT_PAGE_SIZE): Paginated<T> {
  const total = items.length;
  const { page: safePage, totalPages, start, end } = auditPage(total, page, pageSize);
  return { items: items.slice(start, end), page: safePage, totalPages, total };
}
