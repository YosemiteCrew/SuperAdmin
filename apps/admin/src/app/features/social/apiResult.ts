import 'server-only';

import { NextResponse } from 'next/server';

import { logger } from '@/app/lib/logger';
import { instagramPublishOutcome, publishFailure, publishOutcome } from '@/app/lib/native';

import { InstagramApiError } from './instagram';
import type { InstagramPublishOutcome } from './instagramPublisher';
import type { PublishOutcome } from './publisher';
import { TikTokApiError } from './tiktok';

export function outcomeResponse(outcome: PublishOutcome): NextResponse {
  const { body, status } = publishOutcome(outcome, !!outcome.ok);
  return NextResponse.json(body, { status });
}

export function upstreamFailure(error: unknown): NextResponse {
  logger.error('TikTok publish failed', {
    error: error instanceof Error ? error.message : String(error),
  });
  const { body, status } = publishFailure(error instanceof TikTokApiError ? error : null);
  return NextResponse.json(body, { status });
}

export function instagramOutcomeResponse(outcome: InstagramPublishOutcome): NextResponse {
  const { body, status } = instagramPublishOutcome(outcome, !!outcome.ok);
  return NextResponse.json(body, { status });
}

export function instagramFailure(error: unknown): NextResponse {
  logger.error('Instagram publish failed', {
    error: error instanceof Error ? error.message : String(error),
  });
  const { body, status } = publishFailure(error instanceof InstagramApiError ? error : null);
  return NextResponse.json(body, { status });
}
