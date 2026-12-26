import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { composeScreen } from '@/app/lib/native';

import { ComposeForm } from './ComposeForm';

export const metadata: Metadata = { title: 'New campaign' };

export default async function ComposePage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');

  const nodes: React.ReactElement[] = [];
  const root = composeScreen((...args) => {
    if (args[0] === 'ComposeForm') return nodes.push(<ComposeForm />) - 1;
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
