import type { NextRequest } from 'next/server';
import { NextResponse } from 'next/server';

import { instagramFailure, instagramOutcomeResponse } from '@/app/features/social/apiResult';
import { publishReel } from '@/app/features/social/instagramPublisher';
import { withReelRequest } from '@/app/features/social/reelRequest';
import { parseReelForm } from '@/app/features/social/postRequest';
import {
  manualValidation,
  scheduledBodyError,
  scheduledReelUrl,
  scheduledUpload,
} from '@/app/lib/native';

/** Posts a Reel chosen by a signed-in admin in the composer. */
export function POST(request: NextRequest): Promise<Response> {
  return withReelRequest(request, async (actor, config) => {
    let form: FormData;
    try {
      form = await request.formData();
    } catch {
      const { body, status } = scheduledBodyError();
      return NextResponse.json(body, { status });
    }

    const parsed = parseReelForm(form);
    if ('message' in parsed) {
      const { body, status } = manualValidation(parsed);
      return NextResponse.json(body, { status });
    }

    try {
      const outcome = await publishReel(
        config,
        { actorId: actor.userId },
        scheduledReelUrl(parsed) ??
          scheduledUpload('instagram', parsed, new Uint8Array(await parsed.video!.arrayBuffer()))
      );
      return instagramOutcomeResponse(outcome);
    } catch (error) {
      return instagramFailure(error);
    }
  });
}
