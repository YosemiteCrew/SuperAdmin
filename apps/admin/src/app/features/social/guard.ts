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
import { isMfaComplete, sameAppOrigin } from '@/app/lib/native';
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
    if (error) return NextResponse.json({ error: 'Session error' }, { status: 500 });
    if (!session) return NextResponse.json({ error: 'Unauthorized' }, { status: 401 });

    const payload = session.getAccessTokenPayload() as Record<string, unknown>;
    if (!(await isPanelSession(payload))) {
      return NextResponse.json({ error: 'Unauthorized' }, { status: 401 });
    }
    if (!isMfaComplete(payload)) {
      return NextResponse.json({ error: 'Second factor required' }, { status: 403 });
    }

    const userId = session.getUserId();
    if (!(await isSuperAdminUser(userId))) {
      return NextResponse.json({ error: 'Forbidden' }, { status: 403 });
    }
    if (await isDisabledOrUnknown(userId)) {
      return NextResponse.json({ error: 'Account disabled' }, { status: 403 });
    }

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
