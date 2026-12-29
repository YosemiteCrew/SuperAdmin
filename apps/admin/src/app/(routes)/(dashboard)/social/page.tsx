import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';

import { requireSuperAdmin } from '@/app/config/backend';
import {
  getInstagramConfig,
  getTikTokConfig,
  missingInstagramEnv,
  missingTikTokEnv,
} from '@/app/features/social/config';
import { fetchPublishingLimit } from '@/app/features/social/instagram';
import {
  readConnection,
  readInstagramConnection,
  toInstagramSummary,
  toSummary,
} from '@/app/features/social/store';
import { fetchCreatorInfo } from '@/app/features/social/tiktok';
import {
  instagramCard,
  socialConnectedMessage,
  socialErrorMessage,
  socialLoadStep,
  socialPage,
  socialQuery,
} from '@/app/lib/native';
import { getServerTimestamp } from '@/app/lib/serverTime';

import {
  InstagramConnected,
  InstagramDisconnected,
  InstagramLapsed,
  InstagramUnconfigured,
} from './InstagramCard';
import { TikTokConnected, TikTokDisconnected, TikTokUnconfigured } from './TikTokCard';

export const metadata: Metadata = {
  title: 'Social',
};

async function loadTikTok() {
  const config = getTikTokConfig();
  const step = socialLoadStep('config', Boolean(config));
  if (step === 'unconfigured') return { kind: step, missing: missingTikTokEnv() } as const;

  const stored = await readConnection(config!);
  const kind = socialLoadStep('connection', Boolean(stored));
  if (kind === 'disconnected') return { kind } as const;

  const connection = stored!;
  const creator = await fetchCreatorInfo(connection.accessToken).catch(() => null);
  return { kind, connection: toSummary(connection), creator } as const;
}

async function loadInstagram() {
  const config = getInstagramConfig();
  const step = socialLoadStep('config', Boolean(config));
  if (step === 'unconfigured') return { kind: step, missing: missingInstagramEnv() } as const;

  const stored = await readInstagramConnection(config!);
  const state = socialLoadStep('connection', Boolean(stored));
  if (state === 'disconnected') return { kind: state } as const;

  const connection = stored!;
  const kind = instagramCard(connection.expiresAt, getServerTimestamp());
  if (kind === 'lapsed') return { kind, connection: toInstagramSummary(connection) } as const;

  const limit = await fetchPublishingLimit({
    accessToken: connection.accessToken,
    igUserId: connection.userId,
  }).catch(() => null);
  return { kind, connection: toInstagramSummary(connection), limit } as const;
}

function renderTikTok(state: Awaited<ReturnType<typeof loadTikTok>>) {
  if (state.kind === 'unconfigured') return <TikTokUnconfigured missing={state.missing} />;
  if (state.kind === 'disconnected') return <TikTokDisconnected />;
  return <TikTokConnected connection={state.connection} creator={state.creator} />;
}

function renderInstagram(state: Awaited<ReturnType<typeof loadInstagram>>) {
  if (state.kind === 'unconfigured') return <InstagramUnconfigured missing={state.missing} />;
  if (state.kind === 'disconnected') return <InstagramDisconnected />;
  if (state.kind === 'lapsed') return <InstagramLapsed connection={state.connection} />;
  return <InstagramConnected connection={state.connection} limit={state.limit} />;
}

export default async function SocialPage({
  searchParams,
}: Readonly<{ searchParams: Promise<Record<string, string | string[] | undefined>> }>) {
  await requireSuperAdmin('page');
  const { error: errorKey, connected } = socialQuery(await searchParams);

  // Both networks load independently so one being down cannot blank the other.
  const [tiktok, instagram] = await Promise.all([loadTikTok(), loadInstagram()]);

  return socialPage(
    createElement,
    Link,
    errorKey ? socialErrorMessage(errorKey) : null,
    connected ? socialConnectedMessage(connected) : null,
    renderTikTok(tiktok),
    renderInstagram(instagram)
  );
}
