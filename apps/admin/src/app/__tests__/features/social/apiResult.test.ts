/**
 * @jest-environment node
 */
import {
  instagramOutcomeResponse,
  outcomeResponse,
  upstreamFailure,
} from '@/app/features/social/apiResult';
import { TikTokApiError } from '@/app/features/social/tiktok';

describe('outcomeResponse', () => {
  it('keeps the existing failure responses for unexpected scalar outcomes', async () => {
    for (const value of [false, 0, '']) {
      const post = outcomeResponse(value as unknown as Parameters<typeof outcomeResponse>[0]);
      const reel = instagramOutcomeResponse(
        value as unknown as Parameters<typeof instagramOutcomeResponse>[0]
      );
      expect(post.status).toBe(422);
      expect(await post.json()).toEqual({
        error: 'This account cannot post at that privacy level right now',
      });
      expect(reel.status).toBe(502);
      expect(await reel.json()).toEqual({ error: 'Instagram could not process the video' });
    }
  });

  it('checks for an already published reel before reporting progress', async () => {
    const states = ['processing', 'already_published'];
    const reel = instagramOutcomeResponse({
      ok: true,
      get state() {
        return states.shift();
      },
    } as unknown as Parameters<typeof instagramOutcomeResponse>[0]);
    expect(reel.status).toBe(200);
    expect(await reel.json()).toEqual({ state: 'published', alreadyPublished: true });
    expect(states).toEqual([]);
  });

  it('returns the publish id on success', async () => {
    const response = outcomeResponse({ ok: true, publishId: 'pid', mode: 'draft' });
    expect(response.status).toBe(200);
    expect(await response.json()).toEqual({ publishId: 'pid', mode: 'draft' });
  });

  it('maps a missing connection to 409', async () => {
    const response = outcomeResponse({ ok: false, reason: 'not_connected' });
    expect(response.status).toBe(409);
    expect(await response.json()).toEqual({ error: 'TikTok is not connected' });
  });

  it('maps a rejected privacy level to 422 and names what is allowed', async () => {
    const response = outcomeResponse({
      ok: false,
      reason: 'privacy_rejected',
      allowed: ['SELF_ONLY'],
    });
    expect(response.status).toBe(422);
    expect(await response.json()).toMatchObject({ allowed: ['SELF_ONLY'] });
  });
});

describe('upstreamFailure', () => {
  it('passes a TikTok error code through as a 502', async () => {
    const error = new TikTokApiError(
      'unaudited_client_can_only_post_to_private_accounts',
      'app not audited'
    );
    const response = upstreamFailure(error);
    expect(response.status).toBe(502);
    expect(await response.json()).toEqual({
      error: 'app not audited',
      code: 'unaudited_client_can_only_post_to_private_accounts',
    });
  });

  it('does not leak the message of an unexpected error', async () => {
    const response = upstreamFailure(new Error('connect ECONNREFUSED 10.0.0.5:443'));
    expect(response.status).toBe(500);
    expect(await response.json()).toEqual({ error: 'Publishing failed' });
  });

  it('handles a thrown non-Error', async () => {
    expect(upstreamFailure('oops').status).toBe(500);
  });
});
