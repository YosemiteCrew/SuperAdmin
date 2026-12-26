import 'server-only';

import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';
import SuperTokens from 'supertokens-node';
import { withSession } from 'supertokens-node/nextjs';

import {
  ensureSuperTokensInit,
  isDisabledOrUnknown,
  isPanelSession,
  isSuperAdminUser,
} from '@/app/config/backend';
import { actionGuard, isMfaComplete, sameAppOrigin } from '@/app/lib/native';
import { publicEnv } from '@/app/config/env.public';

export interface AdminActor {
  userId: string;
  email: string;
}

/**
 * The same authentication and authorization checks `requireSuperAdmin()` applies
 * to a page, with disabled-account metadata failing closed here. Status codes
 * replace redirects because an API client cannot follow a sign-in page meaningfully.
 */
export function withSuperAdmin(
  request: NextRequest,
  handler: (actor: AdminActor) => Promise<Response>
): Promise<Response> {
  ensureSuperTokensInit();
  return withSession(request, async (error, session) => {
    const checks: Parameters<typeof actionGuard>[0] = [];
    type Stage = (typeof checks)[number][0];

    function check(stage: Stage, passed: boolean, expected: Stage | 'lookup') {
      checks.push([stage, passed]);
      const decision = actionGuard(checks);
      if (decision.kind === 'deny') {
        return NextResponse.json({ error: decision.error }, { status: decision.status });
      }
      if (!passed || decision.kind !== 'check' || decision.next !== expected) {
        throw new Error('Unexpected action guard decision');
      }
      return null;
    }

    const failure = check('session', !error, 'present');
    if (failure) return failure;
    const missing = check('present', Boolean(session), 'panel');
    if (missing) return missing;
    if (!session) throw new Error('Missing session');

    const payload = session.getAccessTokenPayload() as Record<string, unknown>;
    const panel = check('panel', (await isPanelSession(payload)) === true, 'mfa');
    if (panel) return panel;
    const factor = check('mfa', isMfaComplete(payload) === true, 'role');
    if (factor) return factor;

    const userId = session.getUserId();
    if (typeof userId !== 'string' || !userId) throw new Error('Missing session user');
    const role = check('role', (await isSuperAdminUser(userId)) === true, 'enabled');
    if (role) return role;
    const account = check('enabled', (await isDisabledOrUnknown(userId)) === false, 'lookup');
    if (account) return account;

    const user = await SuperTokens.getUser(userId);
    return handler({ userId, email: user?.emails[0] ?? userId });
  });
}

/**
 * Rejects a state-changing request whose Origin is not this host. SuperTokens'
 * SameSite cookie already blocks the classic cross-site form POST; this is the
 * second, explicit layer so the protection does not rest on cookie policy alone.
 */
export function isSameOrigin(request: NextRequest): boolean {
  return sameAppOrigin(
    request.headers.get('origin'),
    (origin) => new URL(origin).origin,
    () => new URL(publicEnv.appOrigin).origin
  );
}
