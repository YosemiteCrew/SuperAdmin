import { auditPage } from '@/app/lib/native';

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

export { filterAuditEvents } from '@/app/lib/native';

const MS_PER_DAY = 24 * 60 * 60 * 1000;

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
  const ms = Date.parse(value);
  if (Number.isNaN(ms)) return undefined;
  return boundary === 'end' ? ms + MS_PER_DAY - 1 : ms;
}

export const AUDIT_PAGE_SIZE = 25;

/** Coerces an untrusted page query value into a positive integer (defaults to 1). */
export function parsePage(value: string | undefined): number {
  const n = Number(value);
  return Number.isInteger(n) && n >= 1 ? n : 1;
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
