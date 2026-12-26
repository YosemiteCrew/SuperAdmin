import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { getDiscordConfig } from '@/app/features/crm/discord/store';
import { discordScreen } from '@/app/lib/native';

import { DiscordSettings } from './DiscordSettings';

export const metadata: Metadata = { title: 'Discord integration' };

export default async function DiscordPage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const config = await getDiscordConfig();

  const nodes: React.ReactElement[] = [];
  const root = discordScreen((...args) => {
    if (args[0] === 'DiscordSettings') return nodes.push(<DiscordSettings config={config} />) - 1;
    if (args[0] === 'Link') {
      const { href, className, children } = args[1];
      return nodes.push(createElement(Link, { href, className }, children)) - 1;
    }
    const [tag, { className, children }, ...ids] = args;
    const content = children === undefined ? ids.map((i) => nodes[i]) : [children];
    return nodes.push(createElement(tag, { className }, ...content)) - 1;
  });
  return nodes[root];
}
