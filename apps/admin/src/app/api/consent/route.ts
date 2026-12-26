import { NextResponse, type NextRequest } from 'next/server';

import { serverEnv } from '@/app/config/env.server';
import { parseConsentSubmission } from '@/app/features/consent/intake';
import { recordConsent } from '@/app/features/consent/store';
import { guardIntake } from '@/app/lib/intakeGuard';
import { consentPlan, intakeFinish } from '@/app/lib/native';

/**
 * Consent intake. The mobile/web apps report each banner/preference decision
 * here with the shared consent key. Append-only: every call adds immutable
 * events to the ledger (the GDPR audit trail). Hardened as a public endpoint:
 * required shared secret, per-IP rate limit, strict validation.
 */
export async function POST(request: NextRequest): Promise<NextResponse> {
  const guard = await guardIntake(request, {
    bucket: 'consent',
    header: 'x-consent-key',
    expectedKey: serverEnv.consentIntakeKey,
    envVar: 'CONSENT_INTAKE_KEY',
    unconfiguredMessage: 'Consent intake is not configured',
  });
  if (!guard.ok) return guard.response;

  const submission = parseConsentSubmission(
    guard.body,
    request.headers.get('user-agent') ?? undefined
  );
  const plan = consentPlan(Boolean(submission));
  if (plan.action === 'respond') {
    return NextResponse.json(plan.reply.body, { status: plan.reply.status });
  }
  if (plan.action !== 'append' || !submission) throw new Error('Unexpected consent decision');

  await recordConsent(submission);
  const { body, status } = intakeFinish(false);
  return NextResponse.json(body, { status });
}
