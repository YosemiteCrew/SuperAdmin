import 'server-only';

import SuperTokens from 'supertokens-node';
import SessionNode from 'supertokens-node/recipe/session';
import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { DEFAULT_TENANT_ID } from '@/app/constants';
import { section } from '@/app/lib/exportSection';
import {
  accountReport,
  firstLoginMethods,
  projectAccountAudit,
  reduceActorsToRole,
} from '@/app/lib/native';
import { readAuditEventsInvolving } from '@/app/features/audit/store';

/**
 * An audit entry as disclosed to the data subject. Third-party identifiers are
 * redacted per GDPR Art. 15(4): events ON the subject name no admin (reduced
 * to a role), and events BY the subject name no other user (target identity
 * stripped, keeping only the action and target kind). The account metadata
 * follows the same rule: see `reduceActorsToRole`.
 */
export interface SubjectAuditEntry {
  id: string;
  action: string;
  at: string;
  targetType: string;
  /** Only on asTarget entries — the subject's own label at record time. */
  subjectLabel?: string;
  /** Only on asTarget entries — always the role, never an identity. */
  performedBy?: 'super-admin';
}

/**
 * Everything the platform durably holds about one account, assembled for a
 * GDPR subject-access request. Each section degrades independently: a failed
 * read reports an error string for that section rather than sinking the export.
 */
export interface AccountDataExport {
  exportedAt: string;
  account: {
    id: string;
    emails: string[];
    timeJoined: string;
    loginMethods: string[];
    tenantIds: string[];
  };
  metadata: Record<string, unknown> | { error: string };
  roles: string[] | { error: string };
  activeSessionCount: number | { error: string };
  auditTrail:
    | {
        asTarget: SubjectAuditEntry[];
        asActor: SubjectAuditEntry[];
      }
    | { error: string };
}

function loginMethods(methods: string[]): string[] {
  const labels = new Map<string, number>();
  const values = Array.from(methods);
  const keys = values.map((method) => {
    const label = labels.get(method) ?? labels.size;
    labels.set(method, label);
    return label;
  });
  return firstLoginMethods(keys).map((index) => values[index]);
}

function spreadMetadata(source: object): object {
  return Array.isArray(source) ? [...source] : { ...source };
}

export async function collectAccountData(userId: string): Promise<AccountDataExport | null> {
  const user = await SuperTokens.getUser(userId);
  const plan = accountReport(Boolean(user));
  if (!user || !plan) return null;

  const readers = {
    metadata: async () => {
      const { metadata: m } = await UserMetadataNode.getUserMetadata(userId);
      return reduceActorsToRole(m, spreadMetadata) as Record<string, unknown>;
    },
    roles: async () => {
      const { roles: r } = await UserRolesNode.getRolesForUser(DEFAULT_TENANT_ID, userId);
      return r;
    },
    activeSessionCount: async () => {
      const handles = await SessionNode.getAllSessionHandlesForUser(userId);
      return handles.length;
    },
    auditTrail: async () => {
      const { asTarget, asActor } = await readAuditEventsInvolving(userId, plan.auditLimit);
      const project = {
        asTarget: () => asTarget.map((event) => projectAccountAudit(true, event)),
        asActor: () => asActor.map((event) => projectAccountAudit(false, event)),
      };
      const [target, actor] = plan.auditOrder;
      return { [target]: project[target](), [actor]: project[actor]() };
    },
  };
  const [metadata, roles, sessions, audit] = plan.sections;
  const [profile, assigned, count, trail] = await Promise.all([
    section(readers[metadata]),
    section(readers[roles]),
    section(readers[sessions]),
    section(readers[audit]),
  ]);

  return {
    exportedAt: new Date().toISOString(),
    account: {
      id: user.id,
      emails: user.emails,
      timeJoined: new Date(user.timeJoined).toISOString(),
      loginMethods: loginMethods(user.loginMethods.map((m) => m.recipeId)),
      tenantIds: user.tenantIds,
    },
    [metadata]: profile,
    [roles]: assigned,
    [sessions]: count,
    [audit]: trail,
  };
}
