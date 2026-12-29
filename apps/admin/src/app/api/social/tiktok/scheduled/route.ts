import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { serverEnv } from '@/app/config/env.server';
import { outcomeResponse, upstreamFailure } from '@/app/features/social/apiResult';
import { getTikTokConfig, missingTikTokEnv } from '@/app/features/social/config';
import { parsePostForm } from '@/app/features/social/postRequest';
import { publishVideo } from '@/app/features/social/publisher';
import { constantTimeEquals } from '@/app/features/social/secrets';
import { scheduledBodyError, scheduledStart, scheduledUpload } from '@/app/lib/native';

export async function POST(request: NextRequest): Promise<Response> {
  const expected = serverEnv.socialSchedulerKey;
  let config: ReturnType<typeof getTikTokConfig>;
  const start = scheduledStart(
    'tiktok',
    Boolean(expected),
    (header) => constantTimeEquals(expected!, request.headers.get(header) ?? ''),
    () => {
      config = getTikTokConfig();
      return Boolean(config);
    },
    missingTikTokEnv
  );
  if ('body' in start) return NextResponse.json(start.body, { status: start.status });

  let form: FormData;
  try {
    form = await request.formData();
  } catch {
    const { body, status } = scheduledBodyError();
    return NextResponse.json(body, { status });
  }

  const parsed = parsePostForm(form);
  if ('message' in parsed) {
    return NextResponse.json({ error: parsed.message }, { status: parsed.status });
  }

  try {
    const input = scheduledUpload(
      'tiktok',
      parsed,
      new Uint8Array(await parsed.video.arrayBuffer())
    );
    return outcomeResponse(await publishVideo(config!, start.actor, input));
  } catch (error) {
    return upstreamFailure(error);
  }
}
