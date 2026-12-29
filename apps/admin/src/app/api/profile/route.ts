import { NextRequest, NextResponse } from 'next/server';
import { withSession } from 'supertokens-node/nextjs';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import { ensureSuperTokensInit, isPanelSession } from '@/app/config/backend';
import { profileInput, profileNames, profileSession } from '@/app/lib/native';

ensureSuperTokensInit();

export async function POST(request: NextRequest) {
  let body: unknown;
  let parsed = true;
  try {
    body = await request.json();
  } catch {
    parsed = false;
  }

  const input = body as { firstName?: unknown; lastName?: unknown } | null;
  const names = parsed ? profileNames(input?.firstName, input?.lastName) : null;
  const plan = profileInput(parsed, names !== null);
  if (plan.action === 'reject') {
    return NextResponse.json(plan.body, { status: plan.status });
  }
  if (plan.action !== 'session' || !Array.isArray(names) || names.length !== 2) {
    throw new Error('Invalid profile input decision');
  }
  const [firstName, lastName] = names;
  if (typeof firstName !== 'string' || !firstName || typeof lastName !== 'string') {
    throw new Error('Invalid profile names');
  }

  return withSession(request, async (error, session) => {
    const panel = !error && !!session && !!(await isPanelSession(session.getAccessTokenPayload()));
    const decision = profileSession(!!error, !!session, panel);
    if (decision.action === 'reject') {
      return NextResponse.json(decision.body, { status: decision.status });
    }
    if (!panel || !session || decision.action !== 'update' || decision.body?.status !== 'OK') {
      throw new Error('Invalid profile session decision');
    }

    const userId = session.getUserId();
    await UserMetadataNode.updateUserMetadata(userId, {
      firstName,
      lastName,
    });

    return NextResponse.json(decision.body);
  });
}
