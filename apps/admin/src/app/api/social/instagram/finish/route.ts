import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { instagramFailure, instagramOutcomeResponse } from '@/app/features/social/apiResult';
import { finishReel } from '@/app/features/social/instagramPublisher';
import { withReelRequest } from '@/app/features/social/reelRequest';
import { manualFinish } from '@/app/lib/native';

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
  return withReelRequest(request, async (actor, config) => {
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
        await finishReel(config, { actorId: actor.userId }, containerId!)
      );
    } catch (error) {
      return instagramFailure(error);
    }
  });
}
