import { NextResponse, type NextRequest } from 'next/server';

import { serverEnv } from '@/app/config/env.server';
import {
  ContactIntakeConflictError,
  isHoneypotTripped,
  parseSubmission,
  recordContactSubmission,
} from '@/app/features/contact/intake';
import { guardIntake } from '@/app/lib/intakeGuard';
import { contactPlan, intakeFinish } from '@/app/lib/native';

/**
 * Public contact-us intake. The marketing site's backend forwards each
 * contact-us submission here with the shared intake key — the form body can be
 * sent verbatim (parseSubmission accepts the site's `fullName`/`type`/`phone`
 * shape as well as the panel's own). Persists the lead + request so the team
 * can track it; the site's existing storage/handling of the submission is
 * unchanged. Hardened against abuse: required shared secret, per-IP rate
 * limit, honeypot, and strict validation.
 */
export async function POST(request: NextRequest): Promise<NextResponse> {
  const guard = await guardIntake(request, {
    bucket: 'contact',
    header: 'x-contact-key',
    expectedKey: serverEnv.contactIntakeKey,
    envVar: 'CONTACT_INTAKE_KEY',
    unconfiguredMessage: 'Contact intake is not configured',
  });
  if (!guard.ok) return guard.response;

  const trapped = isHoneypotTripped(guard.body);
  const submission = trapped ? null : parseSubmission(guard.body);
  const plan = contactPlan(trapped, Boolean(submission));
  if (plan.action === 'respond') {
    return NextResponse.json(plan.reply.body, { status: plan.reply.status });
  }
  if (plan.action !== 'record' || !submission) throw new Error('Unexpected contact decision');

  try {
    await recordContactSubmission(submission);
  } catch (error) {
    if (!(error instanceof ContactIntakeConflictError)) throw error;
    const conflict = intakeFinish(true);
    return NextResponse.json(conflict.body, { status: conflict.status });
  }
  const { body, status } = intakeFinish(false);
  return NextResponse.json(body, { status });
}
