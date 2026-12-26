import type { InstagramConnectionSummary } from '@/app/features/social/types';
import {
  instagramLapsed,
  instagramReel,
  socialDisconnected,
  socialInstructions,
} from '@/app/lib/native';

import { ConnectButton } from './ConnectButton';
import { CARD, formatDate } from './cardStyles';
import { DisconnectButton } from './DisconnectButton';
import { InstagramComposer } from './InstagramComposer';

export function InstagramConnected({
  connection,
  limit,
}: Readonly<{
  connection: InstagramConnectionSummary;
  limit: { used: number; cap: number } | null;
}>) {
  const card = instagramReel(Boolean(connection.username), Boolean(limit));
  const label = card.fallback ?? `@${connection.username}`;
  return (
    <section className={CARD} aria-labelledby="instagram-heading">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div>
          <h2 id="instagram-heading" className="text-lg font-medium text-ink">
            Instagram
          </h2>
          <p className="mt-1 text-sm text-ink-3">
            Connected as <span className="font-medium text-ink">{label}</span> by{' '}
            {connection.connectedByEmail} on {formatDate(connection.connectedAt)}.
          </p>
          <p className="mt-1 text-sm text-ink-3">
            {card.renewal}
            {formatDate(connection.expiresAt)} {card.lapse}
          </p>
          {card.quota ? (
            <p className="mt-1 text-sm text-ink-3">
              {limit?.used} of {limit?.cap}
              {card.quota}
            </p>
          ) : null}
        </div>
        <DisconnectButton accountLabel={label} platform="instagram" />
      </div>

      <div className="mt-6 border-t border-line pt-6">
        <h3 className="text-sm font-medium text-ink">{card.title}</h3>
        <InstagramComposer />
      </div>
    </section>
  );
}

export function InstagramDisconnected() {
  return (
    <section className={CARD} aria-labelledby="instagram-heading">
      <h2 id="instagram-heading" className="text-lg font-medium text-ink">
        Instagram
      </h2>
      <p className="mt-1 mb-4 text-sm text-ink-3">{socialDisconnected('instagram')}</p>
      <ConnectButton endpoint="/api/social/instagram/connect" network="Instagram" />
    </section>
  );
}

export function InstagramLapsed({
  connection,
}: Readonly<{ connection: InstagramConnectionSummary }>) {
  const card = instagramLapsed(Boolean(connection.username));
  const label = card.fallback ?? `@${connection.username}`;
  return (
    <section className={CARD} aria-labelledby="instagram-heading">
      <h2 id="instagram-heading" className="text-lg font-medium text-ink">
        Instagram
      </h2>
      <p className="mt-1 mb-4 text-sm text-ink-3">
        The connection to <span className="font-medium text-ink">{label}</span> lapsed on{' '}
        {formatDate(connection.expiresAt)}
        {card.notice}
      </p>
      <div className="flex flex-wrap items-center gap-3">
        <ConnectButton endpoint="/api/social/instagram/connect" network="Instagram" />
        <DisconnectButton accountLabel={label} platform="instagram" />
      </div>
    </section>
  );
}

export function InstagramUnconfigured({ missing }: Readonly<{ missing: string[] }>) {
  const instructions = socialInstructions('instagram');
  return (
    <section className={CARD} aria-labelledby="instagram-heading">
      <h2 id="instagram-heading" className="text-lg font-medium text-ink">
        Instagram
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
        {instructions.before} <span className="font-mono">{instructions.emphasis}</span>
        {instructions.after}
      </p>
    </section>
  );
}
