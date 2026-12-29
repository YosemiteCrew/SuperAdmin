import 'server-only';

import { prisma } from '@superadmin/database';

import {
  contactStatusApplied,
  contactStatusWrite,
  inboxCounts,
  inboxCursor,
  inboxEmail,
  inboxFallback,
  inboxGroups,
  inboxPage,
  inboxPlan,
  inboxQuery,
} from '@/app/lib/native';

export type RequestStatus = 'new' | 'in_progress' | 'closed' | 'spam';

export const REQUEST_STATUSES: RequestStatus[] = ['new', 'in_progress', 'closed', 'spam'];

export function isRequestStatus(value: unknown): value is RequestStatus {
  return typeof value === 'string' && (REQUEST_STATUSES as string[]).includes(value);
}

export interface ContactRequestView {
  id: string;
  email: string;
  name: string | null;
  company: string | null;
  phone: string | null;
  subject: string | null;
  message: string;
  sourceUrl: string | null;
  status: RequestStatus;
  newsletterConsent: boolean;
  consentAt: Date | null;
  createdAt: Date;
}

/**
 * Narrows an untrusted `cursor` search param to something Prisma will accept.
 *
 * Next parses a repeated query param into an array, so `?cursor=a&cursor=b`
 * yields `['a','b']`. Prisma rejects a non-string cursor with a
 * PrismaClientValidationError rather than ignoring it, and nothing on the read
 * path catches that, so the whole route falls to the error boundary - which in
 * production shows only a digest. Anything that is not a non-empty string
 * means "no cursor", i.e. the first page.
 */
export function normalizeCursor(value: unknown): string | undefined {
  return inboxCursor(value);
}

export async function listContactRequests(params: {
  status?: RequestStatus;
  cursor?: string;
}): Promise<{ requests: ContactRequestView[]; nextCursor: string | null }> {
  // The bookmark still identifies the same instant after a status change.
  const { filter, bookmark } = inboxPlan(params);
  const cursorRow = bookmark ? await prisma.contactRequest.findUnique(bookmark) : null;
  const query = inboxQuery(filter, cursorRow, params);
  let rows = await prisma.contactRequest.findMany(query);

  // An unresolved bookmark already reads the first page.
  if (inboxFallback(rows.length, Boolean(cursorRow))) {
    rows = await prisma.contactRequest.findMany({ ...query, where: filter });
  }

  return inboxPage(rows, REQUEST_STATUSES);
}

/**
 * The sender's email for one contact request, for the data-request marker's
 * link. The marker passes the request's own id rather than the address, so the
 * address never travels in a URL, where it would be written into the operator's
 * browser history and the deployment's access logs, neither of which has an
 * erasure path. Returns null when the id matches nothing.
 */
export async function getContactRequestEmail(id: string): Promise<string | null> {
  if (!id) return null;
  const row = await prisma.contactRequest.findUnique(inboxEmail(id));
  return row?.lead.email ?? null;
}

export async function countRequestsByStatus(): Promise<Record<RequestStatus, number>> {
  const grouped = await prisma.contactRequest.groupBy(inboxGroups());
  return inboxCounts(grouped, REQUEST_STATUSES);
}

export type SetStatusResult = { ok: true } | { ok: false; currentStatus: RequestStatus | null };

/**
 * Applies a status change only when the row's persisted status still matches
 * `expectedStatus` - the value the operator's page showed before they picked a
 * new one. Both conditions live in the same `updateMany` WHERE clause, so the
 * check and the write are one statement: a second admin's change landing
 * between page-load and submit makes this a no-op instead of a silent
 * overwrite.
 */
export async function setRequestStatus(params: {
  requestId: string;
  status: RequestStatus;
  expectedStatus: RequestStatus;
  actorId: string;
}): Promise<SetStatusResult> {
  const { count } = await prisma.contactRequest.updateMany(contactStatusWrite(params));
  if (contactStatusApplied(count)) return { ok: true };

  const current = await prisma.contactRequest.findUnique({ where: { id: params.requestId } });
  const currentStatus = current && isRequestStatus(current.status) ? current.status : null;
  return { ok: false, currentStatus };
}
