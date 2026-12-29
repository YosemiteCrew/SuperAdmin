import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { outcomeResponse, upstreamFailure } from '@/app/features/social/apiResult';
import { getTikTokConfig, missingTikTokEnv } from '@/app/features/social/config';
import { isSameOrigin, withSuperAdmin } from '@/app/features/social/guard';
import { parsePostForm } from '@/app/features/social/postRequest';
import { publishVideo } from '@/app/features/social/publisher';
import { getUsableConnection } from '@/app/features/social/store';
import { fetchPublishStatus } from '@/app/features/social/tiktok';
import {
  manualConnection,
  manualOrigin,
  manualStart,
  manualValidation,
  scheduledBodyError,
  scheduledUpload,
} from '@/app/lib/native';

/** Posts a video chosen by a signed-in admin in the composer. */
export function POST(request: NextRequest): Promise<Response> {
  const refused = manualOrigin(isSameOrigin(request));
  if (refused) {
    return Promise.resolve(NextResponse.json(refused.body, { status: refused.status }));
  }

  return withSuperAdmin(request, async (actor) => {
    let config: ReturnType<typeof getTikTokConfig>;
    const denied = manualStart(
      'tiktok',
      () => {
        config = getTikTokConfig();
        return Boolean(config);
      },
      missingTikTokEnv
    );
    if (denied) return NextResponse.json(denied.body, { status: denied.status });

    let form: FormData;
    try {
      form = await request.formData();
    } catch {
      const { body, status } = scheduledBodyError();
      return NextResponse.json(body, { status });
    }

    const parsed = parsePostForm(form);
    if ('message' in parsed) {
      const { body, status } = manualValidation(parsed);
      return NextResponse.json(body, { status });
    }

    try {
      const outcome = await publishVideo(
        config!,
        { actorId: actor.userId },
        scheduledUpload('tiktok', parsed, new Uint8Array(await parsed.video.arrayBuffer()))
      );
      return outcomeResponse(outcome);
    } catch (error) {
      return upstreamFailure(error);
    }
  });
}

/** Polls a publish that is already in flight. */
export function GET(request: NextRequest): Promise<Response> {
  return withSuperAdmin(request, async () => {
    const publishId = request.nextUrl.searchParams.get('publishId');
    let config: ReturnType<typeof getTikTokConfig>;
    const denied = manualStart(
      publishId?.length ?? 0,
      () => {
        config = getTikTokConfig();
        return Boolean(config);
      },
      missingTikTokEnv
    );
    if (denied) return NextResponse.json(denied.body, { status: denied.status });

    const connection = await getUsableConnection(config!);
    const unavailable = manualConnection(Boolean(connection));
    if (unavailable) {
      return NextResponse.json(unavailable.body, { status: unavailable.status });
    }

    try {
      return NextResponse.json(await fetchPublishStatus(connection!.accessToken, publishId!));
    } catch (error) {
      return upstreamFailure(error);
    }
  });
}
