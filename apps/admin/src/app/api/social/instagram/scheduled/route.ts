import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { serverEnv } from '@/app/config/env.server';
import { instagramFailure, instagramOutcomeResponse } from '@/app/features/social/apiResult';
import { getInstagramConfig, missingInstagramEnv } from '@/app/features/social/config';
import { finishReel, publishReel } from '@/app/features/social/instagramPublisher';
import { parseReelForm } from '@/app/features/social/postRequest';
import { constantTimeEquals } from '@/app/features/social/secrets';
import {
  scheduledBodyError,
  scheduledContainer,
  scheduledReelUrl,
  scheduledStart,
  scheduledUpload,
} from '@/app/lib/native';

export async function POST(request: NextRequest): Promise<Response> {
  const expected = serverEnv.socialSchedulerKey;
  let config: ReturnType<typeof getInstagramConfig>;
  const start = scheduledStart(
    'instagram',
    Boolean(expected),
    (header) => constantTimeEquals(expected!, request.headers.get(header) ?? ''),
    () => {
      config = getInstagramConfig();
      return Boolean(config);
    },
    missingInstagramEnv
  );
  if ('body' in start) return NextResponse.json(start.body, { status: start.status });

  let form: FormData;
  try {
    form = await request.formData();
  } catch {
    const { body, status } = scheduledBodyError();
    return NextResponse.json(body, { status });
  }

  const container = scheduledContainer(form, (id) => id.trim());
  if (container !== null) {
    try {
      return instagramOutcomeResponse(await finishReel(config!, start.actor, container.trim()));
    } catch (error) {
      return instagramFailure(error);
    }
  }

  const parsed = parseReelForm(form);
  if ('message' in parsed) {
    return NextResponse.json({ error: parsed.message }, { status: parsed.status });
  }

  try {
    const input =
      scheduledReelUrl(parsed) ??
      scheduledUpload('instagram', parsed, new Uint8Array(await parsed.video!.arrayBuffer()));
    return instagramOutcomeResponse(await publishReel(config!, start.actor, input));
  } catch (error) {
    return instagramFailure(error);
  }
}
