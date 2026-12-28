import type { Metadata } from 'next';
import { createElement } from 'react';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { getInvites, INVITE_TTL_MS } from '@/app/features/invites/store';
import { InviteExpiry } from '@/app/features/invites/InviteExpiry';
import { inviteStatus, type InviteRecord } from '@/app/features/invites/types';
import { invitationEntry, invitationRegister } from '@/app/lib/native';

import { revokeInviteAction } from './actions';
import { InviteForm } from './InviteForm';

export const metadata: Metadata = {
  title: 'Invites',
};

const lifetimeHours = INVITE_TTL_MS / 3_600_000;

function InviteRow({ invite }: { readonly invite: InviteRecord }) {
  return invitationEntry(inviteStatus(invite), (tag, props, ...children) => {
    switch (tag) {
      case 'Email':
        return <span className="block truncate">{invite.email}</span>;
      case 'Creator':
        return <span className="block truncate">{invite.createdByEmail}</span>;
      case 'Expiry':
        return <InviteExpiry expiresAt={invite.expiresAt} />;
      case 'Recipient':
        return (
          <span className={props.className}>{invite.usedByEmail ?? invite.usedBy ?? '·'}</span>
        );
      case 'button':
        return createElement(tag, { type: props.type, ...props });
      case 'Revoke':
        return (
          <form action={revokeInviteAction}>
            <input type="hidden" name="inviteId" value={invite.id} />
            {children[0]}
          </form>
        );
      default:
        return createElement(tag, props, ...children);
    }
  });
}

export default async function InvitesPage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');
  const invites = await getInvites();

  return invitationRegister(
    <InviteForm lifetimeHours={lifetimeHours} />,
    invites.map((invite) => <InviteRow key={invite.id} invite={invite} />),
    createElement
  );
}
