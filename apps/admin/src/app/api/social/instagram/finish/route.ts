import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { instagramFailure, instagramOutcomeResponse } from '@/app/features/social/apiResult';
import { getInstagramConfig, missingInstagramEnv } from '@/app/features/social/config';
import { isSameOrigin, withSuperAdmin } from '@/app/features/social/guard';
import { finishReel } from '@/app/features/social/instagramPublisher';
import { manualFinish, manualOrigin, manualStart } from '@/app/lib/native';

/**
 * Publishes a container whose transcoding outran the POST that created it.
 *
 * This is a POST, not a GET, and it lives on its own path: finishing a Reel
 * PUBLISHES it, so it is a state-changing action and must not be reachable by
 * anything that follows links - a prefetch, a crawler or a cross-site image tag
 * pointed at a GET would otherwise post to the company account. Same-origin is
 * checked for the same reason.
 */
export function POST(request: NextRequest): Promise<Response> {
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

    let containerId: string | undefined;
    try {
      const body: unknown = await request.json();
      const value = (body as { containerId?: unknown })?.containerId;
      containerId = typeof value === 'string' ? value.trim() : '';
    } catch {
      containerId = undefined;
    }
    const invalid = manualFinish(containerId?.length ?? null);
    if (invalid) return NextResponse.json(invalid.body, { status: invalid.status });

    try {
      return instagramOutcomeResponse(
        await finishReel(config!, { actorId: actor.userId }, containerId!)
      );
    } catch (error) {
      return instagramFailure(error);
    }
  });
}
