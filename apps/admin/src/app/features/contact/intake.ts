import 'server-only';

import { prisma } from '@superadmin/database';

import {
  contactLimits,
  intakeNext,
  intakePrepare,
  intakeSourced,
  intakeStart,
  parseContact,
} from '@/app/lib/native';

export { isHoneypotTripped } from '@/app/lib/native';

export interface ContactSubmission {
  email: string;
  name?: string;
  company?: string;
  phone?: string;
  subject?: string;
  message: string;
  newsletterConsent: boolean;
  sourceUrl?: string;
  sourceRequestId?: string;
  submittedAt?: Date;
}

export const LIMITS = contactLimits();

/**
 * How far ahead of our clock a caller's `submittedAt` may sit before we treat
 * it as wrong rather than skewed. The backfill replays historical rows, so the
 * past is unbounded; only the future is capped.
 */
export const MAX_SUBMITTED_AT_SKEW_MS = 5 * 60 * 1000;

/**
 * `undefined` when absent, a Date when valid, `null` when present but unusable.
 * The three cases are distinct on purpose: a bad timestamp must fail the whole
 * submission rather than silently fall back to now(), which would stamp a
 * replayed historical request with the time of its import.
 */
function optionalDate(value: unknown, now: number): Date | null | undefined {
  if (value === undefined || value === null) return undefined;
  if (typeof value !== 'string') return null;
  const parsed = new Date(value);
  const time = parsed.getTime();
  if (Number.isNaN(time)) return null;
  if (time > now + MAX_SUBMITTED_AT_SKEW_MS) return null;
  return parsed;
}

/**
 * Parses and validates an untrusted intake payload from the public endpoint.
 * Returns null on anything invalid; the caller responds 400 without echoing
 * the reason back to an anonymous client.
 *
 * Accepts two shapes so the marketing-site backend can forward the contact-us
 * form body VERBATIM (no field mapping on its side): the panel's own shape
 * (`name`/`subject`) and the site's shape (`fullName`/`type`/`phone`). When
 * both are present the explicit `name`/`subject` win.
 */
export function parseSubmission(body: Record<string, unknown>): ContactSubmission | null {
  const fields = parseContact(body);
  if (!fields) return null;
  const submittedAt = optionalDate(body.submittedAt, Date.now());
  return submittedAt === null ? null : { ...fields, submittedAt };
}

/**
 * A sourceRequestId already recorded against DIFFERENT content. The caller
 * answers 409: acknowledging this as stored would silently drop the corrected
 * content the redelivery was carrying.
 */
export class ContactIntakeConflictError extends Error {
  constructor(public readonly sourceRequestId: string) {
    super('sourceRequestId already recorded with different content');
    this.name = 'ContactIntakeConflictError';
  }
}

async function drain(
  context: object,
  db: object,
  completed?: ReturnType<typeof intakeStart>
): Promise<void> {
  const next = (work: ReturnType<typeof intakeStart>, result: unknown) =>
    intakeNext(context, db, work, result, ContactIntakeConflictError);
  let work = completed ? next(completed, undefined) : intakeStart(context, db, Date);
  while (work) {
    work = next(work, await work.pending);
  }
}

async function persist(input: ContactSubmission, sourced: boolean): Promise<void> {
  const context = intakePrepare(input, sourced, Date);
  if (sourced) {
    await prisma.$transaction((tx) => drain(context, tx));
  } else {
    const upsert = intakeStart(context, prisma, Date);
    await upsert.pending;
    await drain(context, prisma, upsert);
  }
}

export async function recordContactSubmission(input: ContactSubmission): Promise<void> {
  const { email, name, company, phone } = input;
  await persist(input, intakeSourced(input, email, name, company, phone));
}
