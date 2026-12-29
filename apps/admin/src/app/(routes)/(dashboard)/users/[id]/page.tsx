import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import { notFound } from 'next/navigation';
import supertokens from 'supertokens-node';
import TotpNode from 'supertokens-node/recipe/totp';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { emailInitials } from '@/app/lib/emailInitials';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { AuditTimeline } from '@/app/features/audit/AuditTimeline';
import { getAuditEventsForTarget } from '@/app/features/audit/store';
import { hasVerifiedBootstrapEmail } from '@/app/features/users/bootstrap';
import { describeLoginMethods } from '@/app/features/users/filter';
import { loadSessions } from '@/app/features/users/sessions';
import { accountState, userAccountPage, userDetailDisplay } from '@/app/lib/native';
import { formatAccountTime } from '@/app/lib/serverTime';

import { DeleteUserButton } from '../DeleteUserButton';
import { DisableUserButton } from './DisableUserButton';
import { ExportAccountDataButton } from './ExportAccountDataButton';
import { ResetMfaButton } from './ResetMfaButton';
import { RoleButton } from './RoleButton';
import { SessionsSection } from './SessionsSection';
import { VerifyEmailButton } from './VerifyEmailButton';

export async function generateMetadata({
  params,
}: {
  params: Promise<{ id: string }>;
}): Promise<Metadata> {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');
  const { id } = await params;
  try {
    const user = await supertokens.getUser(id);
    return { title: user?.emails[0] ?? 'User detail' };
  } catch {
    return { title: 'User detail' };
  }
}

async function loadAccountMeta(
  userId: string
): Promise<{ lastSignInAt: number | null; disabledAt: number | null }> {
  try {
    const { metadata } = await UserMetadataNode.getUserMetadata(userId);
    return {
      lastSignInAt: typeof metadata.lastSignInAt === 'number' ? metadata.lastSignInAt : null,
      disabledAt:
        accountState('page', { disabledAt: metadata.disabledAt }, false) === 'blocked'
          ? metadata.disabledAt
          : null,
    };
  } catch {
    /* metadata blip shouldn't crash the user detail page */
    return { lastSignInAt: null, disabledAt: null };
  }
}

async function loadTotpDevices(userId: string): Promise<{ name: string; verified: boolean }[]> {
  try {
    const result = await TotpNode.listDevices(userId);
    return result.devices.map((device) => ({ name: device.name, verified: device.verified }));
  } catch {
    /* TOTP lookup is non-essential; the rest of the page still renders */
    return [];
  }
}

async function loadIsSuperAdmin(userId: string): Promise<boolean> {
  try {
    const { roles } = await UserRolesNode.getRolesForUser(DEFAULT_TENANT_ID, userId);
    return roles.includes(SUPERADMIN_ROLE);
  } catch {
    /* role lookup is non-essential; the rest of the page still renders */
    return false;
  }
}

function statusControl(userId: string, email: string, disabled: boolean, available: boolean) {
  return available ? <DisableUserButton userId={userId} email={email} disabled={disabled} /> : null;
}

export default async function UserDetailPage({
  params,
}: Readonly<{ params: Promise<{ id: string }> }>) {
  ensureSuperTokensInit();
  const { userId: callerId } = await requireSuperAdmin('page');

  const { id } = await params;
  const user = await supertokens.getUser(id);
  if (!user) notFound();

  const [sessions, accountMeta, totpDevices, isAdmin, auditEvents] = await Promise.all([
    loadSessions(id),
    loadAccountMeta(id),
    loadTotpDevices(id),
    loadIsSuperAdmin(id),
    getAuditEventsForTarget(id),
  ]);
  const { lastSignInAt, disabledAt } = accountMeta;

  const primaryEmail = user.emails[0] ?? '—';
  const methods = describeLoginMethods(user.loginMethods);
  const verifiedDeviceCount = totpDevices.filter((device) => device.verified).length;
  const isBootstrapAdmin = hasVerifiedBootstrapEmail(user);
  const isSelf = callerId === user.id;
  const isDisabled = disabledAt !== null;
  const emailMethods = user.loginMethods.filter((method) => Boolean(method.email));
  const { access, roleHint, canManage, emailVerified, hasDevice, totpStatusLabel } =
    userDetailDisplay({
      bootstrap: isBootstrapAdmin,
      own: isSelf,
      admin: isAdmin,
      verifiedDevices: verifiedDeviceCount,
      emailMethods: emailMethods.length,
      allVerified: emailMethods.length > 0 && emailMethods.every((method) => method.verified),
    });

  return userAccountPage(
    createElement,
    Link,
    {
      initials: emailInitials(primaryEmail),
      email: primaryEmail,
      id: user.id,
      exportData: <ExportAccountDataButton userId={user.id} />,
      emails: user.emails.length ? user.emails.join(', ') : '—',
      methods: methods.length ? methods.join(', ') : '—',
      tenants: user.tenantIds.join(', ') || 'public',
      joined: formatAccountTime(user.timeJoined),
      lastSeen: lastSignInAt ? formatAccountTime(lastSignInAt) : null,
      phones: user.phoneNumbers.length ? user.phoneNumbers.join(', ') : null,
      state: { access, disabled: isDisabled, emailVerified, primary: Boolean(user.isPrimaryUser) },
    },
    {
      roleHint,
      role: canManage ? (
        <RoleButton userId={user.id} email={primaryEmail} isAdmin={isAdmin} />
      ) : null,
      status: statusControl(user.id, primaryEmail, isDisabled, canManage),
      verification:
        emailVerified === null ? null : (
          <VerifyEmailButton userId={user.id} email={primaryEmail} verified={emailVerified} />
        ),
      sessions: <SessionsSection sessions={sessions} userId={user.id} />,
      factors: totpStatusLabel,
      reset: <ResetMfaButton userId={user.id} email={primaryEmail} hasDevice={hasDevice} />,
      activity: (
        <AuditTimeline
          events={auditEvents}
          emptyMessage="No super-admin actions recorded for this user yet."
        />
      ),
      delete: canManage ? (
        <DeleteUserButton userId={user.id} email={primaryEmail} variant="danger-zone" />
      ) : null,
    }
  );
}
