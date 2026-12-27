import 'server-only';
import { prisma } from '@superadmin/database';
import supertokens from 'supertokens-node';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { serverEnv } from '@/app/config/env.server';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import {
  formatUptime as nativeFormatUptime,
  latestSubmissionQuery,
  recipientsRequireRoles as requireRoleList,
  runtimeStats,
  serviceCheck,
  systemReport,
} from '@/app/lib/native';
import type { SystemHealth } from './types';

async function checkSupertokens() {
  const start = Date.now();
  try {
    const totalUsers = await supertokens.getUserCount();
    return {
      check: serviceCheck(true, start, Date.now()),
      outcome: 'available' as const,
      totalUsers,
    };
  } catch (err) {
    const check = serviceCheck(false, start, Date.now());
    return err instanceof Error
      ? { check, outcome: 'failed' as const, message: err.message }
      : { check, outcome: 'unknown' as const };
  }
}

async function getAdminCount() {
  try {
    const result = await UserRolesNode.getUsersThatHaveRole(DEFAULT_TENANT_ID, SUPERADMIN_ROLE);
    requireRoleList(result.status);
    return { count: result.users.length };
  } catch {
    return null;
  }
}

function getRuntimeStats() {
  const mem = process.memoryUsage();
  return runtimeStats(mem.rss, mem.heapUsed, mem.heapTotal, process.uptime());
}

async function getContactIntakeHealth() {
  const keyConfigured = Boolean(serverEnv.contactIntakeKey);
  try {
    const newest = await prisma.contactRequest.aggregate(latestSubmissionQuery());
    return { keyConfigured, available: true, newest: newest._max.createdAt };
  } catch {
    return { keyConfigured, available: false };
  }
}

export async function collectSystemHealth(): Promise<SystemHealth> {
  const [users, roles, contact] = await Promise.all([
    checkSupertokens(),
    getAdminCount(),
    getContactIntakeHealth(),
  ]);

  return systemReport(users.outcome, roles !== null, contact.available, {
    ...users.check,
    message: users.outcome === 'failed' ? users.message : undefined,
    contactConfigured: contact.keyConfigured,
    newest: contact.newest,
    consentConfigured: Boolean(serverEnv.consentIntakeKey),
    totalUsers: users.outcome === 'available' ? users.totalUsers : undefined,
    adminCount: roles?.count,
    ...getRuntimeStats(),
    nodeVersion: process.version,
    env: process.env.NODE_ENV,
    buildSha: process.env.NEXT_PUBLIC_BUILD_SHA,
  });
}

export function formatUptime(seconds: number): string {
  return nativeFormatUptime(seconds);
}
