import 'server-only';
import { timingSafeEqual } from 'node:crypto';
import { NextResponse, type NextRequest } from 'next/server';

import { logger } from '@/app/lib/logger';
import { clientIp } from '@/app/lib/clientIp';
import { intakeGate, intakeInvalidJson, intakeRetrySeconds } from '@/app/lib/native';
import { checkRateLimit } from '@/app/lib/rateLimit';

/**
 * The gate every public intake endpoint sits behind: per-IP rate limit, a
 * required shared secret compared in constant time, and a JSON body.
 *
 * Shared rather than copied per route. These are the only unauthenticated write
 * paths into the panel, and the checks are the whole of their security; two
 * copies means a fix to one silently leaves the other behind, which is exactly
 * how one endpoint ends up hardened and its twin does not.
 */

/** Constant-time shared-secret check; length mismatch short-circuits safely. */
function keyMatches(presented: string, expected: string): boolean {
  const a = Buffer.from(presented);
  const b = Buffer.from(expected);
  if (a.length !== b.length) return false;
  return timingSafeEqual(a, b);
}

export type IntakeGuard =
  { ok: true; body: Record<string, unknown> } | { ok: false; response: NextResponse };

export async function guardIntake(
  request: NextRequest,
  opts: {
    /** Rate-limit bucket prefix, e.g. 'consent'. */
    bucket: string;
    /** Header carrying the shared secret, e.g. 'x-consent-key'. */
    header: string;
    /** The configured secret; null/empty means the endpoint is unconfigured. */
    expectedKey: string | null;
    /** Name of the env var supplying the secret, e.g. 'CONSENT_INTAKE_KEY'. */
    envVar: string;
    /** 503 message when unconfigured, e.g. 'Consent intake is not configured'. */
    unconfiguredMessage: string;
  }
): Promise<IntakeGuard> {
  const { allowed, resetMs } = checkRateLimit(`${opts.bucket}:${clientIp(request)}`);
  const gate = intakeGate(
    Boolean(allowed),
    () => Boolean(opts.expectedKey),
    () => {
      const presentedKey = request.headers.get(opts.header);
      return Boolean(presentedKey && keyMatches(presentedKey, opts.expectedKey as string));
    }
  );

  switch (gate.action) {
    case 'limited':
      return {
        ok: false,
        response: NextResponse.json(
          { message: gate.message },
          {
            status: gate.status,
            headers: { 'Retry-After': String(intakeRetrySeconds(resetMs - Date.now())) },
          }
        ),
      };
    case 'unconfigured':
      logger.error('Intake refused: not configured', {
        intake: opts.bucket,
        envVar: opts.envVar,
      });
      return {
        ok: false,
        response: NextResponse.json({ message: opts.unconfiguredMessage }, { status: gate.status }),
      };
    case 'unauthorized':
      return {
        ok: false,
        response: NextResponse.json({ message: gate.message }, { status: gate.status }),
      };
    case 'read':
      try {
        return { ok: true, body: await request.json() };
      } catch {
        const { body, status } = intakeInvalidJson();
        return { ok: false, response: NextResponse.json(body, { status }) };
      }
    default:
      throw new Error('Unexpected intake decision');
  }
}
