import 'server-only';

import { prisma } from '@superadmin/database';

import {
  consentActivity,
  consentEventRow,
  consentFill,
  consentLayout,
  consentWrites,
  inboxCursor,
  inboxFallback,
  inboxTake,
  ledgerHistoryEntry,
  ledgerStates,
  ledgerSubject,
} from '@/app/lib/native';

import type { ConsentCategory, ConsentSource, ConsentSubmission } from './types';

const { categories } = consentLayout();

/**
 * Records a consent submission: upserts the subject and appends one immutable
 * event per decision. Events are never updated - the append-only log IS the
 * audit trail.
 *
 * Identity linkage (userId/email) is only ever filled when currently absent,
 * never overwritten: an anonymous subject that later authenticates gets
 * linked, but a subject already bound to an identity cannot be repointed to a
 * different one. This bounds the trust placed in the shared-key caller.
 *
 * TRUST BOUNDARY: the caller is a holder of the shared consent key (the
 * first-party mobile/web apps). The consentId, and the userId/email on the
 * FIRST submission for a new consentId, are caller-asserted - SuperAdmin
 * cannot cryptographically prove ownership from a shared-key POST. The durable
 * hardening (per-app-instance keys and signed identity assertions) is tracked
 * as a follow-up; today the control is key secrecy plus never-overwrite.
 */
export async function recordConsent(input: ConsentSubmission): Promise<void> {
  if (typeof input.consentId !== 'string') {
    throw new TypeError('consentId must be a string');
  }
  const consentId = input.consentId;
  const userId = typeof input.userId === 'string' && input.userId ? input.userId : undefined;
  const email = typeof input.email === 'string' && input.email ? input.email : undefined;

  const identity = { consentId, userId, email };
  let subject: { id: string };
  for (const step of consentWrites(Boolean(userId), Boolean(email))) {
    switch (step.kind) {
      case 'activity':
        subject = await prisma.consentSubject.upsert(
          consentActivity({ ...identity, updatedAt: new Date() })
        );
        break;
      case 'fill':
        await prisma.consentSubject.updateMany(consentFill(identity, step.userId, step.email));
        break;
      case 'append':
        await prisma.consentEvent.createMany({
          data: input.decisions.map((d) =>
            consentEventRow({
              get subjectId() {
                return subject.id;
              },
              get category() {
                return d.category;
              },
              get granted() {
                return d.granted;
              },
              get source() {
                return input.source;
              },
              get policyVersion() {
                return input.policyVersion;
              },
              get userAgent() {
                return input.userAgent;
              },
            })
          ),
        });
        break;
    }
  }
}

export type CategoryState = 'granted' | 'withdrawn' | 'unset';

export interface SubjectSummary {
  id: string;
  consentId: string;
  userId: string | null;
  email: string | null;
  updatedAt: Date;
  state: Record<ConsentCategory, CategoryState>;
}

/**
 * Projects a subject row plus its resolved category states into the shape the
 * pages render. Shared by the list and the detail view so the two cannot drift:
 * a column added here shows up in both, rather than in whichever mapping the
 * next change happens to touch.
 */
function toSubjectSummary(
  row: {
    id: string;
    consentId: string;
    userId: string | null;
    email: string | null;
    updatedAt: Date;
  },
  states: Map<string, Record<ConsentCategory, CategoryState>>
): SubjectSummary {
  return ledgerSubject(row, states, categories);
}

/**
 * Current consent state per category for a set of subjects, derived from the
 * highest-`seq` event in each (subject, category). Because `seq` is a unique,
 * monotonic sequence, each grouped max maps to exactly one event - the true
 * latest decision, with no timestamp-tie ambiguity. Two queries total.
 */
async function currentStateFor(
  subjectIds: string[]
): Promise<Map<string, Record<ConsentCategory, CategoryState>>> {
  const result = new Map<string, Record<ConsentCategory, CategoryState>>();
  if (subjectIds.length === 0) return result;

  const latest = await prisma.consentEvent.groupBy({
    by: ['subjectId', 'category'],
    where: { subjectId: { in: subjectIds } },
    _max: { seq: true },
  });

  const maxSeqs = latest
    .map((l) => l._max.seq)
    .filter((s): s is bigint => s !== null && s !== undefined);
  if (maxSeqs.length === 0) return result;

  const events = await prisma.consentEvent.findMany({ where: { seq: { in: maxSeqs } } });

  ledgerStates(events, result, categories);
  return result;
}

interface ConsentCursor {
  updatedAt: Date;
  id: string;
}

function encodeConsentCursor(subject: Pick<SubjectSummary, 'updatedAt' | 'id'>): string {
  return Buffer.from(
    JSON.stringify({ updatedAt: subject.updatedAt.getTime(), id: subject.id })
  ).toString('base64url');
}

function parseConsentCursor(value: string | undefined): ConsentCursor | undefined {
  if (!value) return undefined;

  try {
    const parsed: unknown = JSON.parse(Buffer.from(value, 'base64url').toString('utf8'));
    if (
      typeof parsed !== 'object' ||
      parsed === null ||
      !('updatedAt' in parsed) ||
      !('id' in parsed) ||
      typeof parsed.updatedAt !== 'number' ||
      !Number.isFinite(parsed.updatedAt)
    ) {
      return undefined;
    }

    const id = inboxCursor(parsed.id);
    if (id === undefined) return undefined;
    const updatedAt = new Date(parsed.updatedAt);
    return Number.isNaN(updatedAt.getTime()) ? undefined : { updatedAt, id };
  } catch {
    return undefined;
  }
}

export async function listConsentSubjects(params: {
  search?: string;
  cursor?: string;
}): Promise<{ subjects: SubjectSummary[]; nextCursor: string | null }> {
  const search = params.search?.trim();
  const searchFilter = search
    ? {
        OR: [
          { email: { contains: search, mode: 'insensitive' as const } },
          { consentId: { contains: search } },
        ],
      }
    : {};
  const cursor = parseConsentCursor(params.cursor);
  const cursorFilter = cursor
    ? {
        OR: [
          { updatedAt: { lt: cursor.updatedAt } },
          { updatedAt: cursor.updatedAt, id: { lt: cursor.id } },
        ],
      }
    : {};
  const take = inboxTake();
  const query = {
    where: { AND: [searchFilter, cursorFilter] },
    orderBy: [{ updatedAt: 'desc' as const }, { id: 'desc' as const }],
    take,
  };

  let rows = await prisma.consentSubject.findMany(query);

  // A well-formed cursor can still be stale or point beyond the remaining
  // result set. Falling back keeps a shared/bookmarked URL from claiming the
  // ledger is empty. An invalid cursor already executes this same first-page
  // query once because parseConsentCursor deliberately ignores it.
  if (inboxFallback(rows.length, Boolean(cursor))) {
    rows = await prisma.consentSubject.findMany({
      ...query,
      where: searchFilter,
    });
  }

  const hasMore = rows.length >= take;
  const page = hasMore ? rows.slice(0, take - 1) : rows;
  const states = await currentStateFor(page.map((r) => r.id));

  return {
    subjects: page.map((r) => toSubjectSummary(r, states)),
    nextCursor: hasMore ? encodeConsentCursor(page[page.length - 1]) : null,
  };
}

export interface ConsentHistoryEntry {
  id: string;
  category: ConsentCategory;
  granted: boolean;
  source: ConsentSource;
  policyVersion: string | null;
  createdAt: Date;
}

export interface SubjectDetail {
  subject: SubjectSummary;
  history: ConsentHistoryEntry[];
}

const HISTORY_LIMIT = 500;

export async function getSubjectDetail(subjectId: string): Promise<SubjectDetail | null> {
  const row = await prisma.consentSubject.findUnique({ where: { id: subjectId } });
  if (!row) return null;

  const [states, events] = await Promise.all([
    currentStateFor([row.id]),
    prisma.consentEvent.findMany({
      where: { subjectId: row.id },
      // seq desc is true reverse-chronological even within a millisecond.
      orderBy: { seq: 'desc' },
      take: HISTORY_LIMIT,
    }),
  ]);

  return {
    subject: toSubjectSummary(row, states),
    history: events.map(ledgerHistoryEntry),
  };
}
