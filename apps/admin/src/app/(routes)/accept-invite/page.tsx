import type { Metadata } from 'next';
import { redirect } from 'next/navigation';
import { createElement } from 'react';

import { ensureSuperTokensInit } from '@/app/config/backend';
import { getInviteByToken } from '@/app/features/invites/store';
import { InviteExpiry } from '@/app/features/invites/InviteExpiry';
import { inviteStatus } from '@/app/features/invites/types';
import { invitationLetter } from '@/app/lib/native';

import { AcceptButton } from './AcceptButton';

export const metadata: Metadata = {
  title: 'Accept invitation',
};

export default async function AcceptInvitePage({
  searchParams,
}: Readonly<{
  searchParams: Promise<{ token?: string | string[] }>;
}>) {
  ensureSuperTokensInit();

  const { token } = await searchParams;

  if (typeof token !== 'string' || !token.trim()) {
    redirect('/dashboard');
  }

  const invite = await getInviteByToken(token);

  if (!invite) return invitationLetter(null, createElement);

  return invitationLetter(inviteStatus(invite), (tag, props, ...children) => {
    switch (tag) {
      case 'Creator':
        return <strong className={props.className}>{invite.createdByEmail}</strong>;
      case 'Email':
        return <strong className={props.className}>{invite.email}</strong>;
      case 'Text':
        return props.children;
      case 'Expiry':
        return <InviteExpiry expiresAt={invite.expiresAt} />;
      case 'Accept':
        return <AcceptButton token={token} />;
      default:
        return createElement(tag, props, ...children);
    }
  });
}
