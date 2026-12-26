import type { TikTokConnectionSummary, TikTokCreatorInfo } from '@/app/features/social/types';
import { socialDisconnected, socialInstructions, tiktokPost } from '@/app/lib/native';

import { ConnectButton } from './ConnectButton';
import { CARD, formatDate } from './cardStyles';
import { DisconnectButton } from './DisconnectButton';
import { PostComposer } from './PostComposer';

export function TikTokConnected({
  connection,
  creator,
}: Readonly<{ connection: TikTokConnectionSummary; creator: TikTokCreatorInfo | null }>) {
  const card = tiktokPost(Boolean(connection.displayName), Boolean(creator));
  const label = card.fallback ?? `@${connection.displayName}`;
  return (
    <section className={CARD} aria-labelledby="tiktok-heading">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 id="tiktok-heading" className="text-lg font-medium text-ink">
            TikTok
          </h2>
          <p className="mt-1 text-sm text-ink-3">
            Connected as <span className="font-medium text-ink">{label}</span> by{' '}
            {connection.connectedByEmail} on {formatDate(connection.connectedAt)}.
          </p>
          <p className="mt-1 text-sm text-ink-3">
            {card.renewal} {formatDate(connection.refreshExpiresAt)}.
          </p>
        </div>
        <DisconnectButton accountLabel={label} platform="tiktok" />
      </div>

      {card.warning ? (
        <p className="mt-4 rounded-xl border border-warning-600 bg-warning-100 px-4 py-3 text-sm text-warning-800">
          {card.warning}
        </p>
      ) : null}

      <div className="mt-6 border-t border-line pt-6">
        <h3 className="text-sm font-medium text-ink">{card.title}</h3>
        <PostComposer
          privacyOptions={creator?.privacyOptions ?? card.audience}
          commentDisabled={creator?.commentDisabled ?? card.disabled}
          duetDisabled={creator?.duetDisabled ?? card.disabled}
          stitchDisabled={creator?.stitchDisabled ?? card.disabled}
        />
      </div>
    </section>
  );
}

export function TikTokDisconnected() {
  return (
    <section className={CARD} aria-labelledby="tiktok-heading">
      <h2 id="tiktok-heading" className="text-lg font-medium text-ink">
        TikTok
      </h2>
      <p className="mt-1 mb-4 text-sm text-ink-3">{socialDisconnected('tiktok')}</p>
      <ConnectButton endpoint="/api/social/tiktok/connect" network="TikTok" />
    </section>
  );
}

export function TikTokUnconfigured({ missing }: Readonly<{ missing: string[] }>) {
  const instructions = socialInstructions('tiktok');
  return (
    <section className={CARD} aria-labelledby="tiktok-heading">
      <h2 id="tiktok-heading" className="text-lg font-medium text-ink">
        TikTok
      </h2>
      <p className="mt-1 text-sm text-ink-3">{instructions.prompt}</p>
      <ul className="mt-3 flex flex-col gap-1">
        {missing.map((name) => (
          <li key={name} className="font-mono text-sm text-ink-2">
            {name}
          </li>
        ))}
      </ul>
      <p className="mt-3 text-xs text-ink-3">
        {instructions.before}
        <span className="font-mono">{instructions.emphasis}</span>
        {instructions.after}
      </p>
    </section>
  );
}
