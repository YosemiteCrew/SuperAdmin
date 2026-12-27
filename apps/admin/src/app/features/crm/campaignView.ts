import Link from 'next/link';
import { createElement, type ReactElement } from 'react';

import type { composeScreen, discordScreen } from '@/app/lib/native';

type Screen = typeof composeScreen | typeof discordScreen;
type Draw = Parameters<Screen>[0];

export function campaignView(screen: Screen, form: () => ReactElement): ReactElement {
  const nodes: ReactElement[] = [];
  const root = screen((...args: Parameters<Draw>) => {
    if (args[0] === 'ComposeForm' || args[0] === 'DiscordSettings') {
      return nodes.push(form()) - 1;
    }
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
