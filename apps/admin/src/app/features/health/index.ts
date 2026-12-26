import 'server-only';
import { prisma } from '@superadmin/database';
import supertokens from 'supertokens-node';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { serverEnv } from '@/app/config/env.server';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { formatUptime as nativeFormatUptime, runtimeStats, serviceCheck } from '@/app/lib/native';
import type { ContactIntakeHealth, HealthCheck, SystemHealth } from './types';

async function checkSupertokens(): Promise<{ check: HealthCheck; totalUsers: number }> {
  const start = Date.now();
  try {
    const totalUsers = await supertokens.getUserCount();
    return {
      check: serviceCheck(true, start, Date.now()),
      totalUsers,
    };
  } catch (err) {
    return {
      check: {
        ...serviceCheck(false, start, Date.now()),
        error: err instanceof Error ? err.message : 'Unknown error',
      },
      totalUsers: 0,
    };
  }
}

async function getAdminCount(): Promise<number> {
  try {
    const result = await UserRolesNode.getUsersThatHaveRole(DEFAULT_TENANT_ID, SUPERADMIN_ROLE);
    return result.status === 'OK' ? result.users.length : 0;
  } catch {
    return 0;
  }
}

function getRuntimeStats() {
  const mem = process.memoryUsage();
  return runtimeStats(mem.rss, mem.heapUsed, mem.heapTotal, process.uptime());
}

async function getContactIntakeHealth(): Promise<ContactIntakeHealth> {
  const keyConfigured = Boolean(serverEnv.contactIntakeKey);
  try {
    const newest = await prisma.contactRequest.aggregate({ _max: { createdAt: true } });
    return { keyConfigured, newestSubmissionAt: newest._max.createdAt };
  } catch {
    return { keyConfigured, newestSubmissionAt: 'unavailable' };
  }
}

export async function collectSystemHealth(): Promise<SystemHealth> {
  const [{ check: supertokensCheck, totalUsers }, adminCount, contactIntake] = await Promise.all([
    checkSupertokens(),
    getAdminCount(),
    getContactIntakeHealth(),
  ]);

  return {
    supertokens: supertokensCheck,
    contactIntake,
    consentIntake: { keyConfigured: Boolean(serverEnv.consentIntakeKey) },
    totalUsers,
    adminCount,
    ...getRuntimeStats(),
    nodeVersion: process.version,
    env: process.env.NODE_ENV ?? 'development',
    buildSha: process.env.NEXT_PUBLIC_BUILD_SHA ?? 'local',
  };
}

export function formatUptime(seconds: number): string {
  return nativeFormatUptime(seconds);
}
