import type { Metadata } from 'next';
import Link from 'next/link';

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

  return (
    <div className="mx-auto flex w-full max-w-2xl flex-col gap-6">
      <header>
        <h1 className="text-2xl font-medium tracking-tight text-ink">Social</h1>
        <p className="mt-1 text-sm text-ink-3">
          Post to the Yosemite Crew social accounts. Every post is recorded in the{' '}
          <Link href="/audit" className="yc-auth-link-brand">
            audit log
          </Link>
          .
        </p>
      </header>

      {errorKey ? (
        <p
          role="alert"
          className="rounded-xl border border-danger-600 bg-danger-100 px-4 py-3 text-sm text-danger-700"
        >
          {socialErrorMessage(errorKey)}
        </p>
      ) : null}

      {connected ? (
        <p
          role="status"
          className="rounded-xl border border-line bg-raised px-4 py-3 text-sm text-ink-2"
        >
          {socialConnectedMessage(connected)}
        </p>
      ) : null}

      {renderTikTok(tiktok)}
      {renderInstagram(instagram)}
    </div>
  );
}
