import type { Metadata } from 'next';
import Link from 'next/link';
import { createElement } from 'react';
import supertokens from 'supertokens-node';
import TotpNode from 'supertokens-node/recipe/totp';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { requireSuperAdmin } from '@/app/config/backend';
import { serverEnv } from '@/app/config/env.server';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { AuditTimeline } from '@/app/features/audit/AuditTimeline';
import { getAuditEventsForActor } from '@/app/features/audit/store';
import { buildSystemInfo, maskCoreHost } from '@/app/features/settings/systemInfo';
import { loadSessions } from '@/app/features/users/sessions';
import {
  adminHolderIds,
  settingsAdminLabel,
  settingsBootstrapPlaceholder,
  settingsDeviceLabel,
  settingsPage,
} from '@/app/lib/native';
import { ThemeToggle } from '@/app/ui/components/ThemeToggle';

import { SessionsSection } from '../users/[id]/SessionsSection';
import { ChangeEmailForm } from './ChangeEmailForm';
import { ProfileForm } from './ProfileForm';
import { signOutEverywhereAction } from './actions';

export const metadata: Metadata = {
  title: 'Settings',
};

async function loadNames(userId: string): Promise<{ firstName: string; lastName: string }> {
  try {
    const { metadata } = await UserMetadataNode.getUserMetadata(userId);
    return {
      firstName: typeof metadata.firstName === 'string' ? metadata.firstName : '',
      lastName: typeof metadata.lastName === 'string' ? metadata.lastName : '',
    };
  } catch {
    return { firstName: '', lastName: '' };
  }
}

async function loadAdminCount(): Promise<number> {
  try {
    const result = await UserRolesNode.getUsersThatHaveRole(DEFAULT_TENANT_ID, SUPERADMIN_ROLE);
    return adminHolderIds(result).length;
  } catch {
    return 0;
  }
}

async function loadTotpLabel(userId: string): Promise<string> {
  let verified: number | null;
  try {
    const { devices } = await TotpNode.listDevices(userId);
    verified = devices.filter((device) => device.verified).length;
  } catch {
    verified = null;
  }
  return settingsDeviceLabel(verified);
}

export default async function SettingsPage() {
  const { userId } = await requireSuperAdmin('page');
  const user = await supertokens.getUser(userId);
  const email = user?.emails[0] ?? '';

  const [{ firstName, lastName }, sessions, adminCount, totpLabel, myActivity] = await Promise.all([
    loadNames(userId),
    loadSessions(userId),
    loadAdminCount(),
    loadTotpLabel(userId),
    getAuditEventsForActor(userId),
  ]);

  const systemRows = buildSystemInfo({
    nodeEnv: process.env.NODE_ENV,
    buildSha: process.env.NEXT_PUBLIC_BUILD_SHA ?? process.env.VERCEL_GIT_COMMIT_SHA,
    apiConfigured: Boolean(process.env.NEXT_PUBLIC_API_URL),
    coreHost: maskCoreHost(serverEnv.supertokensConnectionUri),
  });
  const bootstrapEmails = serverEnv.superadminBootstrapEmails;

  return settingsPage(createElement, Link, signOutEverywhereAction, systemRows, {
    email,
    profile: <ProfileForm firstName={firstName} lastName={lastName} />,
    changeEmail: <ChangeEmailForm currentEmail={email} />,
    theme: <ThemeToggle />,
    device: totpLabel,
    sessions: <SessionsSection sessions={sessions} userId={userId} showRevokeAll={false} />,
    count: adminCount,
    label: settingsAdminLabel(typeof adminCount === 'number' ? adminCount : Number.NaN),
    bootstrap: settingsBootstrapPlaceholder(bootstrapEmails.length) ?? bootstrapEmails.join(', '),
    timeline: (
      <AuditTimeline
        events={myActivity}
        showTarget
        emptyMessage="You haven't taken any recorded actions yet."
      />
    ),
  });
}
