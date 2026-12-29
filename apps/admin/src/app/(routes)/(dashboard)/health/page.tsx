import type { Metadata } from 'next';
import { createElement } from 'react';
import { ensureSuperTokensInit, requireSuperAdmin } from '@/app/config/backend';
import { collectSystemHealth, formatUptime } from '@/app/features/health';
import type { SystemHealth } from '@/app/features/health/types';
import { healthPage, healthReport } from '@/app/lib/native';
import { getServerTimestamp } from '@/app/lib/serverTime';

export const metadata: Metadata = {
  title: 'System Health',
};

export const dynamic = 'force-dynamic';

function HealthReport({ h, now }: { readonly h: SystemHealth; readonly now: number }) {
  return healthReport(h, now, createElement, formatUptime);
}

export default async function HealthPage() {
  ensureSuperTokensInit();
  await requireSuperAdmin('page');
  const health = await collectSystemHealth();
  const now = getServerTimestamp();

  return healthPage(health, <HealthReport h={health} now={now} />, createElement);
}
