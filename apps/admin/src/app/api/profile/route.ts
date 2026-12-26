import { NextRequest, NextResponse } from 'next/server';
import { withSession } from 'supertokens-node/nextjs';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';

import { ensureSuperTokensInit, isPanelSession } from '@/app/config/backend';
import { profileNames } from '@/app/lib/native';

ensureSuperTokensInit();

export async function POST(request: NextRequest) {
  let body: unknown;
  try {
    body = await request.json();
  } catch {
    return NextResponse.json({ error: 'Invalid JSON body' }, { status: 400 });
  }

  const input = body as { firstName?: unknown; lastName?: unknown } | null;
  const names = profileNames(input?.firstName, input?.lastName);
  if (names === null) {
    return NextResponse.json({ error: 'firstName is required' }, { status: 400 });
  }
  const [firstName, lastName] = names;

  return withSession(request, async (error, session) => {
    if (error) {
      return NextResponse.json({ error: 'Session error' }, { status: 500 });
    }
    if (!session || !(await isPanelSession(session.getAccessTokenPayload()))) {
      return NextResponse.json({ error: 'Unauthorized' }, { status: 401 });
    }

    const userId = session.getUserId();
    await UserMetadataNode.updateUserMetadata(userId, {
      firstName,
      lastName,
    });

    return NextResponse.json({ status: 'OK' });
  });
}
