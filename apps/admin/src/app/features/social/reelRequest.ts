import 'server-only';

import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { manualOrigin, manualStart } from '@/app/lib/native';
import { getInstagramConfig, missingInstagramEnv, type InstagramConfig } from './config';
import { isSameOrigin, withSuperAdmin, type AdminActor } from './guard';

export function withReelRequest(
  request: NextRequest,
  handle: (actor: AdminActor, config: InstagramConfig) => Promise<Response>
): Promise<Response> {
  const refused = manualOrigin(isSameOrigin(request));
  if (refused) {
    return Promise.resolve(NextResponse.json(refused.body, { status: refused.status }));
  }

  return withSuperAdmin(request, async (actor) => {
    let config: ReturnType<typeof getInstagramConfig>;
    const denied = manualStart(
      'instagram',
      () => {
        config = getInstagramConfig();
        return Boolean(config);
      },
      missingInstagramEnv
    );
    if (denied) return NextResponse.json(denied.body, { status: denied.status });

    return handle(actor, config!);
  });
}
