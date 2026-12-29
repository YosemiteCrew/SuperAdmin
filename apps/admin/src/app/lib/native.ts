import 'server-only';

import type { IconType } from 'react-icons';

import type { Avatar } from '@/app/ui/components/TableAvatar';

import type { SignInView } from '@/app/auth/[[...path]]/SignIn';
import type { DirectoryHit } from '@/app/ui/overlays/CommandPalette/searchAction';
import type { DataRequest } from '@superadmin/database';
import type { RequestRow } from '@/app/(routes)/(dashboard)/privacy/requests/RequestList';
import type { AdminRow } from '@/app/(routes)/(dashboard)/admins/AdminsTable';
import type { ApiEnvironment } from '@/app/config/apiEnvironment';
import type { MFAStats } from '@/app/features/analytics';
import type { APTokenClaims, APTokenTier } from '@/app/features/ap/types';
import type { OrgNote } from '@/app/features/organizations/notesShared';
import type { InviteRecord, InviteStatus } from '@/app/features/invites/types';
import type { AuditActionFilter, AuditFilterOptions } from '@/app/features/audit/filter';
import type { AuditWhere } from '@/app/features/audit/store';
import type {
  AuditAction,
  AuditChainStatus,
  AuditEvent,
  StoredAuditEvent,
} from '@/app/features/audit/types';
import type {
  CategoryState,
  ConsentHistoryEntry,
  SubjectSummary,
} from '@/app/features/consent/store';
import type { ConsentCategory, ConsentSubmission } from '@/app/features/consent/types';
import type { ContactRequestView, RequestStatus } from '@/app/features/contact/store';
import type { ContactSubmission } from '@/app/features/contact/intake';
import type { DataRequestSignal } from '@/app/features/contact/dataRequestSignal';
import type { CampaignRecord } from '@/app/features/crm/campaigns/store';
import type {
  SubjectConsentRecord,
  SubjectDataExport,
  SubjectDataRequest,
  SubjectLead,
} from '@/app/features/dataRequests/subjectData';
import type { SubjectErasureReport } from '@/app/features/dataRequests/subjectErasure';
import type { DataRequestLink, DataRequestPrefill } from '@/app/features/dataRequests/prefill';
import type {
  CreateDataRequestInput,
  DataRequestStats,
  UpdateStatusInput,
} from '@/app/features/dataRequests/store';
import type {
  DataRequestStatus,
  RequestDeadline,
  RequestType,
} from '@/app/features/dataRequests/types';
import type { HealthCheck, SystemHealth } from '@/app/features/health/types';
import type {
  CorroborationCheck,
  CorroborationLevel,
} from '@/app/features/organizations/corroboration';
import type { OrgFilter } from '@/app/features/organizations/filter';
import type {
  OrganizationStatusPatch,
  SuperAdminOrganization,
  SuperAdminOrganizationDetail,
  SuperAdminOrganizationMember,
} from '@/app/features/organizations/types';
import type {
  PlausibilityLevel,
  PlausibilityState,
} from '@/app/features/organizations/typesafe-client';
import type { VerificationState } from '@/app/features/organizations/verification';
import type {
  ParseFailure,
  ParsedPost,
  ParsedReel,
  UploadedVideo,
} from '@/app/features/social/postRequest';
import type { PublishStatus, UploadTarget } from '@/app/features/social/tiktok';
import type { TikTokCreatorInfo, TikTokPrivacyLevel } from '@/app/features/social/types';
import type { SubjectAuditEntry } from '@/app/features/users/dataExport';
import type { UserTypeFilter } from '@/app/features/users/filter';
import type { UserCsvRow } from '@/app/features/users/usersCsv';
import type { CloudUsersStats } from '@/app/lib/cloudUsers';

type Business = Pick<SuperAdminOrganization, 'name' | 'isActive' | 'isVerified'>;

type CrmConnection = { label: string; connected: boolean; connectedLabel: string };
type CrmLink = { href: string; title: string; description: string };

type CampaignDraw<Slot extends string> = (
  ...args:
    | [Slot, object]
    | ['Link', { href: string; className: string; children: string }]
    | ['h1' | 'p' | 'header' | 'div', { className: string; children?: string }, ...number[]]
) => number;

type LicenseDenial = { kind: 'deny'; status: 401 | 503; error: string };

type ConsentIdentity = {
  consentId: string;
  userId: string | undefined;
  email: string | undefined;
};
type ConsentGuard<K extends string> =
  Record<K, null> | { OR: [Record<K, null>, Record<K, { equals: string }>] };
type ConsentRow = ConsentSubmission['decisions'][number] & {
  subjectId: string;
  source: ConsentSubmission['source'];
};

type CampaignDraft = Pick<CampaignRecord, 'subject' | 'preview' | 'audience'> & { body: string };

type CampaignRun = { readonly campaign: unique symbol };

type PublishResponse = { status: number; body: Record<string, unknown> };

type DirectoryFailure = { body: { error: string }; init: { status: number } };
type DirectoryOrg = { orgId: string };
type DirectoryFields = { instanceHost: string; actorUri: string; orgName: string; handle: string };

type CaseloadCount = { where: { status: { in: string[] }; dueAt?: { lt: Date } } };

type InboxParams = { status?: RequestStatus; cursor?: string };
type InboxFilter = { status: RequestStatus | { not: 'spam' } };
type InboxBound = { OR?: [{ createdAt: { lt: Date } }, { createdAt: Date; id: { lt: string } }] };

type SubjectSearch = {
  OR?: [{ email: { contains: string; mode: 'insensitive' } }, { consentId: { contains: string } }];
};
type SubjectBound = { OR?: [{ updatedAt: { lt: Date } }, { updatedAt: Date; id: { lt: string } }] };

type StoredNote = Omit<OrgNote, 'at'> & { orgId: string; at: Date };
type NoteScope = { orgId: string };
type NoteOrder = { where: NoteScope; orderBy: [{ at: 'desc' }, { id: 'desc' }] };

type NewInvitation = Pick<
  InviteRecord,
  'id' | 'token' | 'email' | 'createdBy' | 'createdByEmail'
> & {
  createdAt: Date;
  expiresAt: Date;
};
type InvitationRow = NewInvitation & {
  usedAt: Date | null;
  usedBy: string | null;
  usedByEmail: string | null;
  revokedBy: string | null;
  revokedAt: Date | null;
};
type InvitationOrder = [{ createdAt: 'desc' }, { id: 'desc' }];
type PendingInvitation = { usedAt: null; revokedAt: null; expiresAt: { gt: Date } };

type IntakeWork = { pending: unknown };

type CacheHeaders = { 'Cache-Control': string };

type RequestPlan<T> = { ok: true; input: T } | { ok: false; error: string };

type ScheduledError = { body: { error: string; missing?: string[] }; status: number };

type SettingsFailure = { ok: false; message: string };

export type BulkUserAction = 'enable' | 'disable' | 'delete';
type BulkUserStep =
  | 'checkDisable'
  | 'checkDelete'
  | 'readMetadata'
  | 'disable'
  | 'enable'
  | 'lookup'
  | 'delete'
  | 'user.disable'
  | 'user.enable'
  | 'user.delete'
  | 'revoke'
  | 'done'
  | 'skipped';

export type BulkUserTarget = { id: string; step: BulkUserStep };

type InviteFailure = { error: string };
type TrimField = (value: string) => string;

type DisconnectResult = { ok: boolean; message: string };

type Renewal = 'keep' | 'renew' | 'reconnect';

type SocialProvider = 'instagram' | 'tiktok';

export interface DirectoryRequest {
  tenantId: string;
  limit: number;
  query: { email: string };
}

type SectionCheck = typeof import('@/app/lib/exportSection').isSectionError;
type PrivacySection<T> = { kind: 'error' } | { kind: 'content'; value: T };
type EmptySection = { kind: 'empty'; what: string };
type LeadField = { label: string; value: string | null };

export interface OrganizationNavigation {
  activeFilter: OrgFilter;
  environment: ApiEnvironment;
  demo: boolean;
  keepStatus: boolean;
  keepEnvironment: boolean;
  tabs: { key: OrgFilter; label: string; active: boolean; suffix: string }[];
  rowSuffix: string;
  environments: Record<ApiEnvironment, string>;
}

type IntakeReply = { status: number; body: { ok: true } | { message: string } };
type IntakeResponse = { action: 'respond'; reply: IntakeReply };
type IntakeGate =
  | { action: 'limited'; status: 429; message: string }
  | { action: 'unconfigured'; status: 503 }
  | { action: 'unauthorized'; status: 401; message: string }
  | { action: 'read' };

type AnalyticsDay = { label: string; count: number; width: string };

type UserDirectoryQueryFields = readonly ('search' | 'cursor' | 'type')[];

type AuditChainCheck =
  | 'inBounds'
  | 'hasHash'
  | 'anyHash'
  | 'contentMatches'
  | 'hasOlder'
  | 'olderHasHash'
  | 'genesis'
  | 'linkMatches';

type SubjectRow = { id: string; type: string; subjectEmail: string };
type SubjectEvent = Parameters<typeof import('@/app/features/audit/store').tryRecordAuditEvent>[0];
type SubjectCounts = Pick<SubjectErasureReport, 'deleted' | 'retained'>;
type SubjectScope = { email: { equals: string } };
type RequestScope = { subjectEmail: { equals: string } };
type SubjectPage<K extends string> = { orderBy: Record<K, 'desc'>; take: number };

type MessagePlan = { error: string } | { fallback: string };

type LicenseInput = { orgId: string; instanceDomain: string; tier: APTokenTier };
type LicenseCompletion = {
  action: 'ap_token.issue' | 'ap_token.revoke';
  targetType: 'ap_token';
  path: string;
};

type UserAction =
  | 'disable'
  | 'enable'
  | 'verify'
  | 'unverify'
  | 'revokeSession'
  | 'revokeAll'
  | 'resetMfa'
  | 'grant'
  | 'revoke'
  | 'export';

type UserOutcome =
  | { kind: 'bootstrap'; protected: boolean }
  | { kind: 'disabled'; changed: boolean }
  | { kind: 'metadata'; numeric: boolean }
  | { kind: 'email'; verified: boolean; changed: boolean }
  | { kind: 'session'; found: boolean }
  | { kind: 'revoked'; revoked: boolean }
  | { kind: 'sessions'; count: number }
  | { kind: 'mfa'; removed: boolean; sessions: boolean }
  | { kind: 'granted'; ok: boolean; alreadyHeld: boolean }
  | { kind: 'permission'; allowed: boolean }
  | { kind: 'removed' | 'adminRemoved'; ok: boolean; held: boolean }
  | { kind: 'bundle'; found: boolean };

type UserEffect =
  | { kind: 'enable' }
  | { kind: 'audit'; action: AuditAction }
  | { kind: 'revokeAll' }
  | { kind: 'detail'; prefix: string }
  | { kind: 'refresh'; path: string }
  | { kind: 'download'; indent: number };

type ContactChange = {
  requestId: string;
  status: RequestStatus;
  expectedStatus: RequestStatus;
  actorId: string;
};

type SystemRow = { label: string } & (
  | { source: 'environment' | 'host' }
  | { source: 'build'; value: number }
  | { source: 'text'; value: string }
);

type ActionStage = 'session' | 'present' | 'panel' | 'mfa' | 'role' | 'enabled';

export type WebhookSegment = 'decimal' | 'word' | 'empty' | 'other';

type ProfileRejection = { action: 'reject'; status: number; body: { error: string } };

interface Inquiry {
  id: string;
  question: {
    type: 'noul' | 'score';
    instructions: string;
    criteria?: readonly string[];
  };
}

interface NativeApi {
  analyticsQuery(): { tenantId: 'public'; limit: number };
  analyticsActivity(
    timestamps: number[],
    now: number,
    size: number
  ): { sampleHint?: string; last7: string; last30: string };
  analyticsVerification(
    size: number,
    some: (index: number, matches: (recipe: string, verified: () => boolean) => boolean) => boolean
  ): { value: string; sub?: string };
  analyticsMethodRow(
    row: NonNullable<ReturnType<NativeApi['analyticsMethods']>>[number],
    create: typeof import('react').createElement,
    icons: Record<'Mail' | 'Google' | 'Phone' | 'Key', IconType>,
    describe: (method: string) => string
  ): React.ReactElement;
  analyticsPanels(
    chart: ReturnType<NativeApi['analyticsTrend']> & { sample: string | undefined },
    rows: React.ReactElement[] | null,
    create: typeof import('react').createElement,
    star: IconType
  ): React.ReactElement;
  analyticsMethods(groups: string[][]): { method: string; count: number; share: string }[] | null;
  analyticsTrend(
    timestamps: number[],
    midnight: number,
    format: (start: number) => string
  ): { trend: AnalyticsDay[]; peakDay?: AnalyticsDay & { suffix: string } };
  analyticsMfa(stats: MFAStats): { value: string; sub?: string; hint?: string };
  apListing(): {
    select: Record<
      'id' | 'orgId' | 'instanceDomain' | 'tier' | 'issuedAt' | 'expiresAt' | 'revokedAt',
      true
    >;
    orderBy: { issuedAt: 'desc' };
  };
  apCounts(
    rows: readonly { expiresAt: Date; revokedAt: Date | null }[],
    now: () => number
  ): { active: number; revoked: number };
  apOverview(
    rows: readonly import('@/app/(routes)/(dashboard)/ap/InstancesTable').LicenseTokenRow[],
    now: () => number,
    table: typeof import('@/app/(routes)/(dashboard)/ap/InstancesTable').InstancesTable,
    create: typeof import('react').createElement
  ): React.ReactElement;
  apRevocations(): {
    query: {
      where: { revokedAt: { not: null } };
      select: { id: true };
      orderBy: { revokedAt: 'desc' };
    };
    headers: CacheHeaders;
  };
  apRevokedIds(rows: readonly { id: string }[]): string[];
  apSigningKey(
    configured: boolean
  ):
    | { action: 'exportPublicKey'; headers: CacheHeaders }
    | { action: 'unavailable'; status: 503; error: string };
  healthResponse(input: {
    reason: { name: string; code: string | null } | null;
    contact: boolean;
    consent: boolean;
    start: number;
    now: number;
    timestamp: Date;
    env: string | undefined;
    buildSha: string | undefined;
  }): {
    body: Omit<ReturnType<NativeApi['publicHealth']>, 'httpStatus'> & {
      reason?: { name: string; code: string | null };
      timestamp: string;
      env: string;
      buildSha: string | null;
    };
    init: { status: 200 | 503; headers: CacheHeaders };
  };
  publicHealth(
    up: boolean,
    contact: boolean,
    consent: boolean,
    start: number,
    now: number
  ): {
    status: 'ok' | 'degraded';
    database: 'up' | 'down';
    httpStatus: 200 | 503;
    intake: Record<'contact' | 'consent', 'configured' | 'unconfigured'>;
    uptime: number;
  };
  serviceCheck(ok: boolean, start: number, now: number): Pick<HealthCheck, 'status' | 'latencyMs'>;
  runtimeStats(
    rss: number,
    used: number,
    total: number,
    uptime: number
  ): Pick<SystemHealth, 'memory' | 'uptimeSec'>;
  formatUptime(seconds: number): string;
  panelSession(
    evidence:
      | { stage: 'session'; present: boolean; failed: boolean; payload: boolean }
      | { stage: 'subject'; valid: boolean }
      | { stage: 'origin'; matched: boolean }
  ): 'signIn' | 'retry' | 'readSubject' | 'checkOrigin' | 'readFactors';
  panelRole(
    evidence: { stage: 'assigned'; held: boolean } | { stage: 'bootstrap'; verified: boolean }
  ): 'confirmed' | 'lookup' | 'grant' | 'denied';
  panelAccess(
    gate:
      | { stage: 'factors'; complete: boolean }
      | { stage: 'role'; confirmed: boolean }
      | { stage: 'account'; blocked: boolean }
  ):
    | { kind: 'redirect'; path: string }
    | { kind: 'checkRole' | 'checkAccount' | 'revokeAndRetry' | 'allow' };
  accountState(
    scope: 'signin' | 'page' | 'mutation',
    metadata: Record<string, unknown> | null,
    retried: boolean
  ): 'blocked' | 'retry' | 'active';
  disableChange(metadata: Record<string, unknown>): 'manual' | 'disable' | 'unchanged';
  isMfaComplete(payload: Record<string, unknown>): boolean;
  bootstrapPolicy(
    available: boolean,
    configured: boolean,
    verified: boolean
  ): {
    protected: boolean;
    confirmed: boolean;
  };
  canChangeAccount(self: boolean, protectedAccount: boolean): boolean;
  checkRoleHolders(ok: boolean, count: number): boolean;
  hasConfirmedHolder(checks: boolean[]): boolean;
  dashboardShell(
    draw: (
      ...args:
        | ['Sidebar' | 'Header' | 'Children' | 'CommandPalette', object]
        | ['main', { id: string; className: 'shellContent'; tabIndex: number }, number]
        | ['div', { className: 'shellRoot' | 'shellMain' }, ...number[]]
    ) => number
  ): number;
  composeScreen(draw: CampaignDraw<'ComposeForm'>): number;
  discordScreen(draw: CampaignDraw<'DiscordSettings'>): number;
  licenseLookup(
    configured: boolean,
    checks: { bearer(): boolean; verify(): boolean }
  ): LicenseDenial | { kind: 'lookup' };
  licenseAccess(
    found: boolean,
    checks: { unrevoked(): boolean; organization(): boolean; domain(): boolean }
  ): LicenseDenial | { kind: 'accept' };
  mailTarget(found: boolean, verified: boolean): 'createToken' | 'checkVerified' | null;
  mailTenantIndex(hasEmail: boolean): 0 | null;
  mailUseDefault(isNull: boolean, isUndefined: boolean): boolean;
  mailAccepted(status: string | undefined): boolean;
  mailAfterCheck(verified: boolean): 'clear' | 'unchanged';
  mailChanged(results: readonly boolean[]): boolean;
  socialConfigReady(fields: [boolean, boolean, boolean] | null, keyPresent: boolean): boolean;
  socialConfigMissing(
    network: 'tiktok' | 'instagram',
    fields: [boolean, boolean, boolean],
    keyUsable: boolean
  ): string[];
  forbiddenPage(
    create: typeof import('react').createElement,
    icon: typeof import('react-icons/io5').IoLockClosedOutline,
    signOut: React.ComponentType
  ): React.ReactElement;
  auditDownloadQuery(
    inputs: Record<'action' | 'search' | 'from' | 'to', () => string | undefined>,
    action: (value: string | undefined) => NonNullable<AuditFilterOptions['action']>,
    date: (value: string | undefined, boundary: 'start' | 'end') => number | undefined
  ): AuditFilterOptions;
  auditDownloadRow(
    read: (key: keyof AuditEvent) => AuditEvent[keyof AuditEvent],
    timestamp: () => string,
    label: () => string | undefined
  ): [string, string, string, string, string, string];
  signInView(): SignInView;
  guestLayout(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    image: typeof import('next/image').default,
    main: (props: { id: string; className: string; tabIndex: number }) => React.ReactElement
  ): React.ReactElement;
  contactLookups(keys: number[]): number[];
  contactSelect(
    wanted: number,
    find: (matches: (key: number | undefined) => boolean) => boolean,
    project: () => void
  ): void;
  contactLinked(present: boolean[]): number[];
  requestAddress(
    read: (name: 'x-forwarded-for' | 'x-real-ip') => string | null,
    slice: (value: string, start: number, end: number) => string
  ): string;
  consentWrites(
    userId: boolean,
    email: boolean
  ): (
    { kind: 'activity' } | { kind: 'fill'; userId: boolean; email: boolean } | { kind: 'append' }
  )[];
  consentActivity(values: ConsentIdentity & { updatedAt: Date }): {
    where: { consentId: string };
    create: { consentId: string; userId: string | null; email: string | null };
    update: { updatedAt: Date };
  };
  consentFill(
    values: ConsentIdentity,
    userId: boolean,
    email: boolean
  ): {
    where: {
      consentId: { equals: string };
      AND: [ConsentGuard<'userId'>, ConsentGuard<'email'>];
    };
    data: { userId?: string; email?: string };
  };
  consentEventRow(
    values: ConsentRow & { policyVersion: string | undefined; userAgent: string | undefined }
  ): ConsentRow & { policyVersion: string | null; userAgent: string | null };
  latestSubmissionQuery(): { _max: { createdAt: true } };
  systemReport(
    users: 'available' | 'failed' | 'unknown',
    rolesAvailable: boolean,
    intakeAvailable: boolean,
    samples: Pick<HealthCheck, 'status' | 'latencyMs'> &
      Pick<SystemHealth, 'memory' | 'uptimeSec' | 'nodeVersion'> & {
        message: string | undefined;
        totalUsers: number | undefined;
        adminCount: number | undefined;
        contactConfigured: boolean;
        consentConfigured: boolean;
        newest: Date | null | undefined;
        env: string | undefined;
        buildSha: string | undefined;
      }
  ): SystemHealth;
  validEmailShape(shape: string): boolean;
  systemInfoRows(hasEnv: boolean, hasBuild: boolean, configured: boolean): SystemRow[];
  actionGuard(
    checks: [ActionStage, boolean][]
  ):
    | { kind: 'check'; next: ActionStage | 'lookup' }
    | { kind: 'deny'; status: 401 | 403 | 500; error: string };
  accountReport(present: boolean): {
    sections: ['metadata', 'roles', 'activeSessionCount', 'auditTrail'];
    auditLimit: number;
    auditOrder: ['asTarget', 'asActor'];
  } | null;
  firstLoginMethods(labels: number[]): number[];
  unreadableExportSection(): { error: string };
  auditHistoryLimit(): 250;
  auditHistory(size: number, limit: number): [boolean, number];
  validAuditEvent(
    kind: string,
    check: (key: keyof AuditEvent, expected: 'string' | 'number' | 'known') => boolean
  ): boolean;
  auditResolvers(): [AuditEvent['action'], 'contact' | 'status' | 'request'][];
  presentAuditEvent(
    describe: boolean,
    step: (key: 'label' | 'action' | 'prefix' | 'trim' | 'targetId' | 'resolve' | 'raw') => boolean
  ): void;
  platformEnvironment(): 0;
  platformEnvironment(repeated: boolean, lookup: (index: number | null) => number): 0 | 1;
  platformParameter(index: number): 'env' | undefined;
  platformRequest(
    verb: 'get' | 'post' | 'put' | 'patch' | 'delete',
    hasBase: boolean,
    hasBody: boolean
  ): {
    method: 'GET' | 'POST' | 'PUT' | 'PATCH' | 'DELETE';
    contentType: 'application/json';
    useDefault: boolean;
    serialize: boolean;
  };
  platformErrorPrefix(ok: boolean): 'HTTP ' | undefined;
  webhookAllowed(destination: {
    https: boolean;
    host: 'discord' | 'legacy' | 'other';
    hasPort: boolean;
    hasUserinfo: boolean;
    hasQuery: boolean;
    hasFragment: boolean;
    prefix: boolean;
    first: WebhookSegment;
    second: WebhookSegment;
  }): boolean;
  sessionRevokeAll(count: number, show: boolean): string | null;
  sessionBody(count: number):
    | { kind: 'empty'; message: string }
    | {
        kind: 'table';
        columns: [string, string, string, string, string];
        prefix: number;
        suffix: string;
        revoke: string;
      };
  sessionExpiry(remainingMs: number): string;
  organizationRoster(
    members: readonly SuperAdminOrganizationMember[] | null,
    memberCount: number,
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    format: (iso: string) => string,
    encode: typeof encodeURIComponent,
    concat: typeof String.prototype.concat
  ): React.ReactElement;
  organizationMembers(
    available: boolean,
    length: number,
    count: number
  ):
    | { kind: 'unavailable'; message: string }
    | { kind: 'empty'; message: string; notice: string }
    | { kind: 'list'; separator: string; since: string };
  memberUsesCode(isNull: boolean, isUndefined: boolean): boolean;
  memberJoinDate(invalid: boolean): { locale: string } | { fallback: string };
  organizationAvatarDimension(size: number, icon: boolean): number;
  auditViewEntries(
    timeline: boolean,
    size: number,
    custom: boolean,
    create: typeof import('react').createElement,
    fields: { message?: string; readonly rows: React.ReactElement[] }
  ): React.ReactElement;
  auditViewEntry(
    severity: string | undefined,
    timeline: boolean,
    showTarget: boolean,
    create: typeof import('react').createElement,
    fields: {
      id: string;
      readonly iso: string;
      readonly when: string;
      readonly actor: string;
      readonly severity: string;
      readonly description: string;
      readonly label: string;
      readonly target: string;
      readonly kind: string;
    }
  ): React.ReactElement;
  auditViewPage(
    state: {
      page: number;
      totalPages: number;
      total: number;
      requested: number;
      hasEvents: boolean;
      unavailable: boolean;
      severities: [string, string, string];
    },
    create: typeof import('react').createElement,
    components: {
      Search: IconType;
      Calendar: IconType;
      Integrity: typeof import('@/app/features/audit/AuditIntegrityBanner').AuditIntegrityBanner;
      Export: typeof import('@/app/(routes)/(dashboard)/audit/ExportAuditButton').ExportAuditButton;
      Table: typeof import('@/app/features/audit/AuditTable').AuditTable;
      Link: typeof import('next/link').default;
    },
    fields: {
      action: AuditActionFilter;
      search: string;
      from: string;
      to: string;
      filters: Omit<Parameters<NativeApi['auditHref']>[0], 'page'>;
      integrity: AuditChainStatus;
      readonly events: readonly AuditEvent[];
    },
    href: (page: number) => string
  ): React.ReactElement;
  auditViewIntegrity(
    read: Parameters<NativeApi['auditViewBanner']>[0],
    create: typeof import('react').createElement,
    fields: {
      readonly entry: string;
      readonly reason: string;
      readonly length: string;
      readonly total: string;
      readonly older: number;
      readonly singular: boolean;
    },
    join: (...parts: (string | number)[]) => string
  ): React.ReactElement | null;
  auditViewBanner(
    read: (
      fact: 'read-failed' | 'empty' | 'invalid-record' | 'ok' | 'partial' | 'located'
    ) => boolean
  ): {
    state: 'unavailable' | 'invalid' | 'broken' | 'partial' | 'verified';
    title: string;
    tone: 'ok' | 'partial' | 'broken';
    role: 'alert' | 'status';
    located: boolean;
  } | null;
  auditViewReasons(): [[string, string][], string];
  auditViewWording(partial: boolean, singular: boolean): string;
  auditViewEmpty(timeline: boolean, size: number): string | undefined;
  auditViewRow(
    level: 'info' | 'warning' | 'danger' | undefined,
    timeline: boolean,
    showTarget: boolean
  ): { severity: 'info' | 'warning' | 'danger' | null; badge: boolean; describe: boolean };
  socialInstructions(network: 'instagram' | 'tiktok'): {
    prompt: string;
    before: string;
    emphasis: string;
    after: string;
  };
  socialDisconnected(network: 'instagram' | 'tiktok'): string;
  instagramReel(
    named: boolean,
    limited: boolean
  ): {
    fallback: string | null;
    renewal: string;
    lapse: string;
    quota: string | null;
    title: string;
  };
  instagramLapsed(named: boolean): { fallback: string | null; notice: string };
  tiktokPost(
    named: boolean,
    creator: boolean
  ): {
    fallback: string | null;
    renewal: string;
    warning: string | null;
    title: string;
    audience: [];
    disabled: boolean;
  };
  organizationChecksPanel(): {
    heading: string;
    reminder: string;
    icons: Record<'pass' | 'warn' | 'fail' | 'skipped', string>;
  };
  organizationCheckBadge(corroborated: boolean): { title: string; prefix: string };
  organizationBackendTab(
    configured: boolean,
    selected: boolean,
    production: boolean
  ): { kind: 'disabled'; title: string } | { kind: 'current'; aria: 'page' } | { kind: 'link' };
  requestFlag(
    labels: string[],
    groups: number[][]
  ): {
    kinds: string;
    phrases: [number, number][];
    separator: string;
    contactPrefix: string;
    typePrefix: string;
    prefillIndex: number;
  } | null;
  documentView(): {
    titlePrefix: string;
    description: string;
    icons: { icon: string; shortcut: string; apple: string };
    lang: string;
    suppressHydrationWarning: boolean;
    body: ['skip', 'provider'];
  };
  skipLink(): { href: string; label: string };
  invitationStatus(
    recorded: (field: 'revokedAt' | 'usedAt') => boolean,
    timing: () => [number, number]
  ): InviteStatus;
  invitationLetter(
    status: InviteStatus | null,
    draw: (
      tag: 'div' | 'p' | 'h1' | 'Creator' | 'Email' | 'Text' | 'Expiry' | 'Accept',
      props: { className?: string; children?: string },
      ...children: React.ReactNode[]
    ) => React.ReactNode
  ): React.ReactElement;
  invitationEntry(
    status: InviteStatus,
    draw: (
      tag:
        'Email' | 'Creator' | 'Expiry' | 'Revoke' | 'Recipient' | 'tr' | 'td' | 'span' | 'button',
      props: { className?: string; children?: string; type?: 'submit' },
      ...children: React.ReactElement[]
    ) => React.ReactElement
  ): React.ReactElement;
  invitationRegister(
    form: React.ReactElement,
    rows: React.ReactElement[],
    create: typeof import('react').createElement
  ): React.ReactElement;
  invitePresentation(status: InviteStatus): {
    label: string;
    canRevoke: boolean;
    closedMessage: string | null;
  };
  inviteReturnTo(value?: string): string | null;
  accountNotification(decision: string, email: string, actor: string, timestamp: string): unknown;
  bulkNotification(decision: string, count: string, actor: string, timestamp: string): unknown;
  campaignNotification(subject: string, count: string, sender: string, timestamp: string): unknown;
  subjectRequestId(value: unknown): string | null;
  subjectAuthorization(actor: string, request: SubjectRow): SubjectEvent | null;
  authorizedSubject(approved: boolean, request: SubjectRow): { email: string } | null;
  subjectExportEvent(actor: string, request: SubjectRow): SubjectEvent;
  subjectErasureEvent(actor: string, request: SubjectRow): SubjectEvent;
  subjectDownload(json: string, auditRecorded: boolean): { json: string; auditRecorded: boolean };
  subjectEmailInput(value: unknown, error: TypeErrorConstructor): string;
  subjectExportQueries(
    email: string,
    erased: boolean
  ): {
    lead: { where: { email: string }; include: { requests: SubjectPage<'createdAt'> } };
    consent: SubjectPage<'createdAt'> & {
      where: { email: string };
      include: { events: SubjectPage<'seq'> };
    };
    requests: {
      where: { subjectEmail: string };
      orderBy: [{ receivedAt: 'desc' }, { id: 'desc' }];
      take: number;
    };
  } | null;
  subjectExportReport(
    at: string,
    email: string,
    ...sections:
      | []
      | [SubjectDataExport['lead'], SubjectDataExport['consent'], SubjectDataExport['dataRequests']]
  ): SubjectDataExport;
  subjectErasureQueries(
    email: string,
    erased: boolean,
    replacement: string
  ): {
    contacts: { where: { lead: SubjectScope } };
    subjects: { where: SubjectScope; select: { id: true } };
    events: { where: { subject: SubjectScope } };
    requests: { where: RequestScope };
    leads: { where: SubjectScope };
    redact: { where: RequestScope; data: { subjectEmail: string; notes: null } };
  } | null;
  subjectEventUpdate(ids: string[]): {
    where: { subjectId: { in: string[] } };
    data: { userAgent: null };
  };
  subjectConsentUpdate(
    id: string,
    replacement: string
  ): {
    where: { id: string };
    data: { email: null; userId: null; consentId: string };
  };
  subjectErasureCounts(...counts: [] | [number, number, number, number, number]): SubjectCounts;
  subjectErasureReport(
    at: string,
    email: string,
    deleted: SubjectCounts['deleted'],
    retained: SubjectCounts['retained']
  ): SubjectErasureReport;
  projectSubjectLead(row: object): SubjectLead;
  projectSubjectConsent(row: object): SubjectConsentRecord;
  projectSubjectRequest(row: object): SubjectDataRequest;
  projectAccountAudit(asTarget: boolean, event: AuditEvent): SubjectAuditEntry;
  reduceActorsToRole(value: unknown, spread: (source: object) => object): unknown;
  noteHistory(
    notes: OrgNote[],
    formatTime: (at: number) => string,
    create: typeof import('react').createElement
  ): React.ReactElement;
  dashboardLoading(create: typeof import('react').createElement): React.ReactElement;
  missingPage(
    standalone: boolean,
    create: typeof import('react').createElement,
    link: typeof import('next/link').default
  ): React.ReactElement;
  campaignDraft(
    subject: unknown,
    body: unknown,
    audience: unknown
  ): CampaignDraft | { error: string };
  campaignDelivery(
    draft: CampaignDraft,
    emails: string[] | null
  ): { emails: string[]; subject: string; body: string } | { error: string };
  campaignReceipt(
    draft: CampaignDraft,
    actorId: string,
    email: string | undefined,
    sent: number,
    failed: number,
    at: number
  ): {
    record: Omit<CampaignRecord, 'id'>;
    notice: Pick<CampaignRecord, 'subject' | 'sentCount' | 'sentByEmail'>;
  };
  campaignQuery(): { orderBy: [{ sentAt: 'desc' }, { id: 'desc' }]; take: number };
  isLegacyCampaign(value: unknown): value is CampaignRecord;
  mergeCampaigns(rows: CampaignRecord[]): CampaignRecord[];
  startCampaign(): CampaignRun;
  campaignWorkers(length: number): number;
  nextCampaignItem<T>(
    run: CampaignRun,
    length: number,
    read: (index: number) => { item: T }
  ): { item: T } | undefined;
  recordCampaignResult(run: CampaignRun, succeeded: boolean): void;
  campaignTally(run: CampaignRun): { ok: number; failed: number };
  publishOutcome(outcome: object, ok: boolean): PublishResponse;
  instagramPublishOutcome(outcome: object, ok: boolean): PublishResponse;
  publishFailure(error: Error | null): PublishResponse;
  organizationEvaluation(): {
    model: string;
    timeoutMs: number;
    cacheSeconds: number;
    websiteLimit: number;
    pass: 0.8;
    warn: 0.4;
    levels: readonly ['placeholder', 'thin', 'consistent', 'strongly-consistent'];
    website: Inquiry;
    detail: Inquiry;
  };
  websiteProbability(value: unknown): number | null;
  mapProbabilityToStatus(
    probability: number,
    pass: number,
    warn: number,
    compare: (threshold: number) => boolean
  ): 'pass' | 'warn' | 'fail';
  getStatusDetail(status: 'pass' | 'warn' | 'fail'): string;
  buildPlausibilityState(
    name: string,
    organization: (
      key: Exclude<keyof PlausibilityState, 'name' | 'city' | 'country'>
    ) => string | undefined,
    address: (key: 'city' | 'country') => string | undefined
  ): PlausibilityState;
  parsePlausibilityAnswer(
    score: unknown,
    levels: readonly PlausibilityLevel[],
    probabilities: () => unknown
  ): { level: PlausibilityLevel; probability: number } | null;
  adminAvatar(name: string, email: string): Avatar;
  userAvatar(id: string, email: string): Avatar;
  adminHolderIds(result: { status: string; users?: string[] }): string[];
  adminRow(
    id: string,
    caller: string,
    holders: number,
    results: readonly PromiseSettledResult<unknown>[],
    bootstrap: typeof import('@/app/features/users/bootstrap').hasVerifiedBootstrapEmail
  ): Omit<AdminRow, 'avatar'> | null;
  adminPage(
    rows: (AdminRow | null)[],
    compare: (a: AdminRow, b: AdminRow) => number,
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    icon: typeof import('react-icons/io5').IoPersonAddOutline,
    table: typeof import('@/app/(routes)/(dashboard)/admins/AdminsTable').AdminsTable
  ): React.ReactElement;
  adoptionStats(): MFAStats;
  adoptionStats(results: readonly PromiseSettledResult<unknown>[], length: () => number): MFAStats;
  clipsUploadBody(
    options: [string, TikTokPrivacyLevel, boolean, boolean, boolean, number] | null,
    size: number,
    chunk: number
  ): Record<string, unknown>;
  clipsContentRange(size: number): string;
  clipsCreatorInfo(
    data: Record<string, unknown>,
    filter: (options: unknown[]) => TikTokPrivacyLevel[]
  ): TikTokCreatorInfo;
  clipsUploadTarget(data: Record<string, unknown>): UploadTarget;
  clipsPublishStatus(
    data: Record<string, unknown>,
    filter: (ids: unknown) => string[]
  ): PublishStatus;
  computeDueAtMs(receivedAt: number, months: number): number;
  partitionDataRequests<T extends { status: string }>(rows: T[]): T[];
  contactStatusPlan(
    id: unknown,
    status: unknown,
    expected: unknown,
    actorId: string,
    known: (value: unknown) => boolean
  ):
    | { error: string }
    | {
        input: ContactChange;
        audit: {
          action: 'contact.status_change';
          actorId: string;
          targetType: 'contact_request';
          targetId: string;
          targetLabel: RequestStatus;
        };
        path: string;
        conflict: string;
      };
  contactStatusWrite(input: ContactChange): {
    where: { id: { equals: string }; status: { equals: RequestStatus } };
    data: { status: RequestStatus; handledBy: string };
  };
  contactStatusApplied(count: number): boolean;
  inboxPlan(params: InboxParams): {
    filter: InboxFilter;
    bookmark: { where: { id: string }; select: { createdAt: true } } | null;
  };
  inboxQuery(
    filter: InboxFilter,
    row: { createdAt: Date } | null,
    params: InboxParams
  ): {
    where: { AND: [InboxFilter, InboxBound] };
    include: { lead: true };
    orderBy: [{ createdAt: 'desc' }, { id: 'desc' }];
    take: number;
  };
  inboxEmail(id: string): {
    where: { id: string };
    select: { lead: { select: { email: true } } };
  };
  inboxGroups(): { by: ['status']; _count: { _all: true } };
  inboxCursor(value: unknown): string | undefined;
  inboxTake(): number;
  inboxFallback(rows: number, resolved: boolean): boolean;
  inboxPage(
    rows: readonly object[],
    statuses: readonly RequestStatus[]
  ): { requests: ContactRequestView[]; nextCursor: string | null };
  inboxCounts(
    rows: readonly object[],
    statuses: readonly RequestStatus[]
  ): Record<RequestStatus, number>;
  ledgerPage(
    search: string | undefined,
    cursor: Pick<SubjectSummary, 'updatedAt' | 'id'> | undefined
  ): {
    where: { AND: [SubjectSearch, SubjectBound] };
    orderBy: [{ updatedAt: 'desc' }, { id: 'desc' }];
    take: number;
  };
  ledgerLookup(id: string): { where: { id: string } };
  ledgerHistory(id: string): {
    where: { subjectId: string };
    orderBy: { seq: 'desc' };
    take: number;
  };
  ledgerLatest(ids: string[]): {
    by: ['subjectId', 'category'];
    where: { subjectId: { in: string[] } };
    _max: { seq: true };
  };
  ledgerDecisions(
    values: readonly (bigint | null | undefined)[]
  ): { where: { seq: { in: bigint[] } } } | null;
  ledgerSubject(
    row: object,
    states: Map<string, SubjectSummary['state']>,
    categories: readonly string[]
  ): SubjectSummary;
  ledgerHistoryEntry(row: object): ConsentHistoryEntry;
  ledgerStates(
    events: readonly object[],
    states: Map<string, SubjectSummary['state']>,
    categories: readonly string[]
  ): void;
  reelsProfile(payload: Record<string, unknown>): { userId: string; username: string };
  reelsUploadTarget(payload: Record<string, unknown>): { containerId: string; uploadUri: string };
  reelsContainerStatus(payload: Record<string, unknown>): { statusCode: string; error: string };
  reelsPublishingLimit(data: unknown): { used: number; cap: number };
  reelsResumableFields(caption: string, share: string): Record<string, string>;
  reelsUrlFields(url: string, caption: string, share: string): Record<string, string>;
  historyFromRow(row: object): StoredAuditEvent;
  historyToPublicEvent(event: StoredAuditEvent): AuditEvent;
  profileInput(parsed: boolean, hasNames: boolean): ProfileRejection | { action: 'session' };
  profileSession(
    failed: boolean,
    present: boolean,
    panel: boolean
  ): ProfileRejection | { action: 'update'; body: { status: 'OK' } };
  profileNames(firstName: unknown, lastName: unknown): [string, string] | null;
  createStatisticsCache(): {
    get(now: number): { stats: CloudUsersStats } | null;
    put(fetchedAt: number, entry: { stats: CloudUsersStats }): void;
    clear(): void;
  };
  statisticsExpired(ageMs: number): boolean;
  statisticsSignup(
    total: number,
    latest: number | undefined,
    iso: (timestamp: number) => string
  ): CloudUsersStats;
  statisticsSuccess(): ResponseInit;
  statisticsUnavailable(): [{ error: 'unavailable' }, ResponseInit];
  dashboardSignup(
    id: string,
    draw: (
      tag: 'Avatar' | 'Account' | 'Methods' | 'Joined' | 'td' | 'span' | 'tr',
      props: { className?: string; style?: React.CSSProperties; 'aria-hidden'?: boolean },
      ...children: React.ReactNode[]
    ) => React.ReactNode
  ): React.ReactElement;
  dashboardPanels(
    rows: React.ReactElement[] | null,
    timeline: React.ReactElement,
    create: typeof import('react').createElement,
    link: typeof import('next/link').default
  ): React.ReactElement;
  dashboardOverview(
    data: {
      total: string;
      signups: ReturnType<NativeApi['dashboardSignups']>;
      sample: string | null;
      latest: { value: string; hint: string | undefined };
      approvals: ReturnType<NativeApi['dashboardApprovals']>;
    },
    panels: React.ReactElement,
    create: typeof import('react').createElement,
    link: typeof import('next/link').default
  ): React.ReactElement;
  analyticsOverview(
    data: {
      total: string;
      week: string;
      month: string;
      sample: string | undefined;
      verification: ReturnType<NativeApi['analyticsVerification']>;
      mfa: ReturnType<NativeApi['analyticsMfa']>;
    },
    panels: React.ReactElement,
    create: typeof import('react').createElement
  ): React.ReactElement;
  dashboardFetch(): {
    tenantId: string;
    limit: number;
    recent: number;
    audit: number;
    demo: boolean;
    missingEmail: string;
  };
  dashboardApprovals(count: number | null): { value: string; hint: string };
  dashboardSampleHint(fetched: number): string | null;
  dashboardSignups(
    now: number,
    times: number[],
    fetched: number,
    recent: number
  ): { label: string; value: string; empty: boolean };
  dashboardLatest(ms: number | undefined): {
    placeholder: string;
    relative: boolean;
    hint: boolean;
  };
  dashboardRelative(now: number, ms: number): string | null;
  dashboardInitials(email: string): string;
  dashboardTone(seed: string): 0 | 1 | 2;
  dashboardMethods(ids: string[]): number[];
  directoryLookup(raw: unknown): {
    request: DirectoryRequest;
    order: ['users', 'organizations'];
  } | null;
  directoryUserHits(rows: unknown): DirectoryHit[];
  directoryOrganizationHits(rows: unknown, query: string): DirectoryHit[];
  directoryLicenses(now: Date): {
    where: { revokedAt: null; expiresAt: { gt: Date } };
    select: { orgId: true };
    distinct: ['orgId'];
  };
  directoryListings(licenses: DirectoryOrg[]): {
    where: { listed: true; orgId: { in: string[] } };
    select: Record<keyof DirectoryFields, true>;
    orderBy: { orgName: 'asc' };
  };
  directoryResult(rows: DirectoryFields[]): {
    body: { clinics: DirectoryFields[] };
    init: { headers: CacheHeaders };
  };
  directoryInvalidJson(): DirectoryFailure;
  directoryListing(
    body: unknown,
    orgId: string,
    domain: string,
    parse: (uri: string) => URL
  ):
    | DirectoryFailure
    | { unlist: { where: DirectoryOrg; data: { listed: false } }; body: { listed: false } }
    | {
        lookup: { where: { actorUri: string }; select: { orgId: true } };
        write: {
          where: DirectoryOrg;
          create: DirectoryOrg & DirectoryFields & { listed: true };
          update: DirectoryFields & { listed: true };
        };
        body: { listed: true };
      };
  directoryOwner(clash: DirectoryOrg | null, orgId: string): DirectoryFailure | null;
  directoryConflict(error: unknown): DirectoryFailure | null;
  recipientsUseRoles(audience: string): boolean;
  recipientsRequireRoles(status: string): asserts status is 'OK';
  recipientsPage(
    tenantId: string,
    paginationToken?: string
  ): {
    tenantId: string;
    limit: number;
    paginationToken: string | undefined;
  } | null;
  recipientsFirstEmail(
    audience: 'admins' | 'all',
    read: (index: number) => string | undefined
  ): string | undefined;
  recipientsUnique(emails: (string | undefined)[]): string[];
  recipientsStartSync(configured: boolean): { audience: 'all' } | { error: string };
  recipientsCheckContacts(count: null): { error: string };
  recipientsCheckContacts(count: number): { error: string } | null;
  recipientsComplete(
    actorId: string,
    synced: number,
    failed: number
  ): {
    audit: {
      action: 'crm.contact_sync';
      actorId: string;
      targetType: 'system';
      targetId: 'plunk';
      targetLabel: string;
    };
    path: '/crm';
    result: { synced: number; failed: number };
  };
  approvalsQuery(
    demo: unknown,
    env: unknown,
    environments: readonly ApiEnvironment[],
    fallback: ApiEnvironment
  ): {
    demo: boolean;
    environment: ApiEnvironment;
    suffix: string;
    tabs: Record<ApiEnvironment, string>;
  };
  approvalsPage(
    ui: object,
    props: {
      organizations: SuperAdminOrganization[];
      environment: ApiEnvironment;
      suffix: string;
      hrefFor: (key: ApiEnvironment) => string;
      loadError: boolean;
      errorMessage: () => string;
    }
  ): React.ReactElement;
  approvalsCard(
    ui: object,
    props: {
      org: SuperAdminOrganization;
      environment: ApiEnvironment;
      suffix: string;
      now: number;
    }
  ): React.ReactElement;
  privacyContact(
    link: DataRequestLink,
    lookup: (id: string) => Promise<string | null>
  ): Promise<string | null> | undefined;
  privacyPrefill(email: string | null | undefined, type?: RequestType): DataRequestPrefill;
  privacyRegisterReads<T>(
    now: Date,
    list: () => Promise<T>,
    stats: (now: Date) => Promise<DataRequestStats>
  ): [Promise<T>, Promise<DataRequestStats>];
  privacyRecord(
    record: {
      back: React.ReactElement;
      email: string;
      kind: string;
      received: string;
      download: React.ReactElement;
      erase: React.ReactElement | false;
      lead: React.ReactElement;
      consentCount: number | undefined;
      consent: React.ReactElement;
      requestCount: number | undefined;
      requests: React.ReactElement;
    },
    create: typeof import('react').createElement
  ): React.ReactElement;
  privacyRegister(
    stats: DataRequestStats,
    requests: readonly DataRequest[],
    now: Date,
    prefill: DataRequestPrefill,
    table: typeof import('@/app/(routes)/(dashboard)/privacy/requests/RequestsTable').RequestsTable,
    create: typeof import('react').createElement
  ): React.ReactElement;
  privacyStat(
    stats: DataRequestStats,
    index: 0 | 1 | 2
  ): { label: string; value: string; tone?: 'blue' | 'danger' | 'neutral' };
  privacySubject<T extends { subjectEmail: string }>(
    request: T | null,
    missing: () => never
  ): { request: T; email: string };
  privacyCanErase(type: string): boolean;
  privacyRequestList(
    requests: readonly DataRequest[],
    nowMs: number,
    prefill: DataRequestPrefill | undefined,
    list: typeof import('@/app/(routes)/(dashboard)/privacy/requests/RequestList').RequestList,
    create: typeof import('react').createElement
  ): React.ReactElement<{
    requests: RequestRow[];
    maxReceivedOn: string;
    prefill?: DataRequestPrefill;
  }>;
  privacyRequestTable(
    rows: readonly RequestRow[],
    maxReceivedOn: string,
    prefill: DataRequestPrefill | undefined,
    components: {
      createElement: typeof import('react').createElement;
      Link: typeof import('next/link').default;
      LogForm: typeof import('@/app/(routes)/(dashboard)/privacy/requests/RequestControls').LogForm;
      StatusControl: typeof import('@/app/(routes)/(dashboard)/privacy/requests/RequestControls').StatusControl;
    }
  ): React.ReactElement;
  privacyDeadline(status: DataRequestStatus, now: number, dueAt: Date): RequestDeadline;
  privacyLead(
    lead: SubjectLead,
    date: (iso: string) => string,
    status: (status: string) => string,
    create: typeof import('react').createElement
  ): React.ReactElement;
  privacyLedger(
    records: SubjectConsentRecord[],
    date: (iso: string) => string,
    create: typeof import('react').createElement
  ): React.ReactElement;
  privacyHistory(
    requests: SubjectDataRequest[],
    currentId: string,
    date: (iso: string) => string,
    create: typeof import('react').createElement
  ): React.ReactElement;
  privacyCurrent(id: string, currentId: string): boolean;
  privacyBody<K extends 'lead' | 'consent' | 'dataRequests'>(
    key: K,
    value: SubjectDataExport[K],
    check: SectionCheck,
    draw: (
      data: {
        lead: SubjectLead;
        consent: SubjectConsentRecord[];
        dataRequests: SubjectDataRequest[];
      }[K]
    ) => React.ReactElement,
    create: typeof import('react').createElement
  ): React.ReactElement;
  privacySectionCount(
    data: SubjectDataExport,
    key: 'consent' | 'dataRequests',
    check: SectionCheck
  ): number | undefined;
  privacySection(
    key: 'lead',
    value: SubjectDataExport['lead'],
    check: SectionCheck
  ): PrivacySection<SubjectLead> | EmptySection;
  privacySection(
    key: 'consent',
    value: SubjectDataExport['consent'],
    check: SectionCheck
  ): PrivacySection<SubjectConsentRecord[]> | EmptySection;
  privacySection(
    key: 'dataRequests',
    value: SubjectDataExport['dataRequests'],
    check: SectionCheck
  ): PrivacySection<SubjectDataRequest[]>;
  privacyLeadFields(
    lead: SubjectLead,
    format: (iso: string) => string
  ): [LeadField, LeadField, LeadField, LeadField, LeadField, LeadField, LeadField];
  privacyConsent(event: { granted: boolean }): { className: string; children: string };
  prepareRequestCreation(
    form: FormData,
    date: DateConstructor,
    validate: (email: string) => boolean
  ): RequestPlan<CreateDataRequestInput>;
  prepareRequestUpdate(form: FormData, actor: string): RequestPlan<UpdateStatusInput>;
  finishRequestWrite(
    operation: 'create' | 'update',
    written: boolean,
    actor: string,
    id: string,
    label: RequestType | DataRequestStatus
  ): {
    path: string;
    result: { ok: true } | { ok: false; error: string };
    audit?: {
      action: 'privacy.request_create' | 'privacy.request_update';
      actorId: string;
      targetType: 'data_request';
      targetId: string;
      targetLabel: RequestType | DataRequestStatus;
    };
  };
  socialStored(clear: boolean, absent: boolean, stringLength: number): boolean;
  socialValid(provider: SocialProvider, inspect: (field: string) => string): boolean;
  socialRenewal(
    provider: 'tiktok',
    remaining: number,
    expired: (field: 'refreshExpiresAt') => boolean
  ): Renewal;
  socialRenewal(
    provider: 'instagram',
    remaining: number,
    expired: (field: 'expiresAt') => boolean
  ): Renewal;
  socialKeepAfterFailure(provider: SocialProvider): boolean;
  socialReplace(
    provider: SocialProvider,
    field: 'accessToken' | 'refreshToken' | 'scope',
    supplied: boolean
  ): boolean;
  socialDurationMs(seconds: number): number;
  socialQuery(params: Record<string, string | string[] | undefined>): {
    error: string | undefined;
    connected: string | undefined;
  };
  socialPage(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    error: string | null,
    connected: string | null,
    tiktok: React.ReactElement,
    instagram: React.ReactElement
  ): React.ReactElement;
  socialErrorMessage(key: string): string;
  socialConnectedMessage(key: string): string;
  socialLoadStep(stage: 'config', present: boolean): 'unconfigured' | 'read';
  socialLoadStep(stage: 'connection', present: boolean): 'disconnected' | 'connected';
  instagramCard(expiresAt: number, now: number): 'lapsed' | 'connected';
  socialDisconnectStart(network: SocialProvider, configured: boolean): DisconnectResult | null;
  socialDisconnectFinish(
    network: SocialProvider,
    cleared: boolean,
    actor: string,
    existing: { id: string; handle: string } | null
  ): {
    event: Parameters<typeof import('@/app/features/audit/store').recordAuditEvent>[0] | null;
    path: string;
    result: DisconnectResult;
  };
  connectionStart(
    provider: SocialProvider,
    sameOrigin: boolean
  ):
    | { error: string; status: number }
    | {
        cookie: { path: string; httpOnly: true; secure: true; sameSite: 'lax' };
        pkce: boolean;
        unavailable: string;
        status: number;
      };
  connectionCompletion(provider: SocialProvider): {
    path: string;
    success: { connected: string };
    unconfigured: { error: string };
    mismatch: { error: string };
    action: 'social.connect';
    targetType: 'social_account';
    prefix: string;
    label: string;
    failure: string;
    exchangeError: { error: string };
  };
  connectionQuery(codePresent: boolean, statePresent: boolean): string | null;
  connectionLifetime(seconds: number): string | null;
  connectionExpiry(now: number, seconds: number): number;
  intakeGate(allowed: boolean, configured: () => boolean, matches: () => boolean): IntakeGate;
  intakeRetrySeconds(remainingMs: number): number;
  intakeInvalidJson(): IntakeReply;
  contactPlan(trapped: boolean, valid: boolean): IntakeResponse | { action: 'record' };
  consentBadges(
    create: typeof import('react').createElement
  ): Readonly<Record<CategoryState, React.ReactElement>>;
  consentRegister(
    register: {
      icon: React.ReactElement;
      input: React.ReactElement;
      empty: string | null;
      subjects: ReadonlyArray<{
        id: string;
        name: string;
        reference: string | null;
        analytics: React.ReactElement;
        marketing: React.ReactElement;
        updated: React.ReactElement;
        history: React.ReactElement;
      }>;
      next: React.ReactElement | null;
    },
    create: typeof import('react').createElement
  ): React.ReactElement;
  consentHeading(
    identity: {
      initials: string;
      title: string;
      consentId: string;
      account: React.ReactElement | null;
      unlinked: string;
    },
    create: typeof import('react').createElement
  ): React.ReactElement;
  consentDetail(
    detail: {
      back: React.ReactElement;
      header: React.ReactElement;
      analytics: React.ReactElement;
      marketing: React.ReactElement;
      latest: { decision: string; policy: string } | null;
      lock: React.ReactElement;
      count: number;
      trail: React.ReactElement;
    },
    create: typeof import('react').createElement
  ): React.ReactElement;
  consentTrail(
    events: ReadonlyArray<
      Pick<ConsentHistoryEntry, 'id' | 'source' | 'policyVersion'> & {
        time: React.ReactElement;
        category: string;
        decision: React.ReactElement;
      }
    >,
    create: typeof import('react').createElement
  ): React.ReactElement;
  consentLayout(): {
    categories: ConsentCategory[];
    labels: Record<ConsentCategory, string>;
    states: Record<CategoryState, string>;
    register: string;
    latestIndex: number;
    accountPrefix: string;
    anonymous: string;
    unlinked: string;
  };
  consentQuery(
    search: unknown,
    cursor: unknown,
    normalize: (value: unknown) => string | undefined
  ): { trimmed: string; params: { search?: string; cursor?: string } };
  consentNextPrefix(trimmed: string): string;
  consentEmpty(size: number, searching: boolean): { before: string; after: string } | null;
  consentTruncateAt(size: number, compact: boolean): number | null;
  consentInitials(mask: string): number[];
  consentDate(ms: number, seconds: boolean): string;
  consentEventSuffix(size: number): string;
  consentNoEvents(size: number): boolean;
  consentDecision(granted: boolean): 'granted' | 'withdrawn';
  consentPlan(valid: boolean): IntakeResponse | { action: 'append' };
  intakeFinish(conflict: boolean): IntakeReply;

  crmInbox(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    fields: {
      tabs: {
        key: RequestStatus | 'all';
        href: string;
        active: boolean;
        label: string;
        count: number | undefined;
      }[];
      size: number;
      more: boolean;
      readonly rows: React.ReactElement[];
      destination: () => string;
    }
  ): React.ReactElement;
  crmSubmission(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    fields: {
      points: number[];
      initials: string;
      name: string;
      address: [string, string, string];
      status: RequestStatus;
      label: string;
      control: React.ReactElement;
      subject: string | undefined;
      message: string;
      flag: React.ReactElement;
      stamp: string;
      date: string;
      consent: string | undefined;
      destination: (prefix: string) => string;
      signup: string | undefined;
    }
  ): React.ReactElement;
  crmCampaigns(
    mail: boolean,
    chat: boolean,
    size: number,
    limit: string,
    create: typeof import('react').createElement,
    components: {
      Link: typeof import('next/link').default;
      Sync: typeof import('@/app/(routes)/(dashboard)/crm/SyncContactsButton').SyncContactsButton;
      Mail: IconType;
      Discord: IconType;
    },
    fields: {
      Endpoint: string;
      Channel: string | undefined;
      readonly rows: React.ReactElement[];
    }
  ): React.ReactElement;
  crmCampaignRow(
    fields: Pick<
      CampaignRecord,
      'id' | 'subject' | 'audience' | 'sentCount' | 'failedCount' | 'sentByEmail'
    > & {
      failed: number;
      readonly when: string;
    },
    create: typeof import('react').createElement
  ): React.ReactElement;
  crmOverview(
    plunk: boolean,
    discord: boolean
  ): {
    plunk: CrmConnection;
    discord: CrmConnection;
    discordFallback: string;
    compose: CrmLink;
    configure: CrmLink;
  };
  crmShowFailures(count: number): boolean;
  crmQueue(
    statuses: RequestStatus[],
    status: unknown
  ): {
    status: RequestStatus | null;
    nextPrefix: string;
    tabs: { key: RequestStatus | 'all'; href: string; active: boolean }[];
  };
  crmInitials(mask: string): number[];
  crmCard(
    points: number[],
    colors: number
  ): {
    color: number;
    accountPrefix: string;
    prospect: string;
    subscribed: string;
    unsubscribed: string;
  };
  crmEmpty(list: 'campaigns' | 'requests', size: number): string | null;
  rateWindow(
    now: number,
    oldest: number,
    start?: number,
    count?: number
  ): {
    windowStart: number;
    count: number;
    allowed: boolean;
    remaining: number;
    resetMs: number;
    sweepMs?: number;
  };
  rateRejection(
    auth: boolean,
    resetMs: number,
    now: number
  ): {
    body: { message: string } | { error: string };
    status: number;
    retrySeconds: number;
  };
  authCacheFallback(present: boolean): string | null;
  authExpirations(pathname: string): string[] | null;
  messageSettings(
    empty: boolean,
    valid: boolean,
    checked: boolean
  ): { error: string } | { notifyOnEvents: boolean; revalidate: string };
  messageTest(valid: boolean): MessagePlan;
  messageBroadcast(units: number): MessagePlan;
  messageDefaults(
    stringTarget: boolean,
    booleanEvents: boolean
  ): { webhookUrl: string; channelName: string; notifyOnEvents: boolean } | null;
  messageDelivery(configured: boolean, automatic: boolean, enabled: boolean): boolean;
  invalidMessageTarget(): string;
  messageFailure(ok: boolean): string | null;
  licenseInput(
    org: string,
    host: unknown,
    tier: unknown
  ): ({ ok: true } & LicenseInput) | { ok: false; error: string };
  licenseKeyError(): { ok: false; error: string };
  licenseIssuePlan(
    now: number,
    ttl: number,
    input: LicenseInput,
    id: string,
    keyId: string
  ): { claims: APTokenClaims; issuedAt: number; completion: LicenseCompletion };
  licenseRevocation(value: unknown): { id: string; revokedAt: null } | null;
  licenseRevoked(won: boolean): LicenseCompletion | null;
  acceptsUserTarget(action: UserAction, value: unknown, actorId: string): value is string;
  planUserAction(
    outcome: UserOutcome
  ):
    | { kind: 'stop' | 'disable' | 'revokeSession' | 'removeRole' }
    | { kind: 'complete'; effects: UserEffect[] };
  bulkUserTargets(
    action: BulkUserAction,
    limit: number,
    actorId: string,
    userIds: unknown
  ): BulkUserTarget[];
  bulkUserNext(step: BulkUserStep, observation: unknown): BulkUserStep;
  bulkUserCounts(outcomes: ('done' | 'skipped' | 'failed')[]): {
    done: number;
    skipped: number;
    failed: number;
  };
  caseloadCreate(
    subjectEmail: string,
    type: RequestType,
    notes: string | undefined,
    receivedAt: Date,
    dueAt: Date
  ): {
    data: {
      subjectEmail: string;
      type: RequestType;
      notes: string | null;
      receivedAt: Date;
      dueAt: Date;
    };
  };
  caseloadLookup(id: string): { where: { id: string } };
  caseloadTransition(
    requested: DataRequestStatus,
    now: Date,
    input: UpdateStatusInput
  ): {
    where: { id: { equals: string }; status: { equals: DataRequestStatus } };
    data: { status: DataRequestStatus; handledBy: string; fulfilledAt: Date | null };
  };
  caseloadApplied(count: number): boolean;
  caseloadConflict(row: { status: string } | null): {
    ok: false;
    currentStatus: DataRequestStatus | null;
  };
  caseloadCounts(now: Date): [[], [CaseloadCount], [CaseloadCount]];
  sameAppOrigin(
    origin: string | null,
    requestOrigin: (origin: string) => string,
    publicOrigin: () => string
  ): boolean;
  clearSettingsSession(remove: (name: string) => void): string;
  settingsEmail(
    raw: unknown,
    normalize: (value: string) => string,
    validate: (value: string) => boolean
  ): SettingsFailure | { email: string };
  settingsUpdate<T extends { recipeUserId: unknown; email?: string }>(
    email: string,
    find: (recipe: string) => T | undefined,
    current: (method: T) => string | undefined
  ): SettingsFailure | { recipeUserId: T['recipeUserId']; email: string };
  settingsOutcome(
    matches: (status: string) => boolean,
    caller: string,
    email: string
  ):
    | { result: SettingsFailure }
    | {
        result: { ok: true; message: string };
        audit: {
          action: 'user.email_change';
          actorId: string;
          targetType: 'user';
          targetId: string;
          targetLabel: string;
        };
        path: string;
      };
  signoutResponse<T>(
    allowed: boolean,
    production: boolean,
    deny: (status: number, message: string) => T,
    redirect: () => T,
    append: (response: T, name: string, value: string) => void
  ): T;
  orgNotesLookup(orgId: string): { where: NoteScope; select: { orgId: true } };
  orgNotesCheck(orgId: string, marker: unknown): { where: NoteScope; select: { id: true } } | null;
  orgNotesLegacyKey(orgId: string, first: unknown): string | null;
  orgNotesLegacy(raw: unknown): OrgNote[];
  orgNotesNonempty(length: number): boolean;
  orgNotesBatch(
    orgId: string,
    notes: OrgNote[],
    copy: (note: OrgNote) => OrgNote
  ): { data: StoredNote[]; skipDuplicates: true };
  orgNotesMark(orgId: string): {
    where: NoteScope;
    create: NoteScope;
    update: Record<string, never>;
  };
  orgNotesRecent(orgId: string, limit: number): NoteOrder & { take: number };
  orgNotesRow(
    row: StoredNote,
    id: (row: StoredNote) => string,
    time: (at: Date) => number
  ): OrgNote;
  orgNotesCreate(
    params: Omit<StoredNote, 'id' | 'at'>,
    generateId: () => string,
    trimContent: () => string
  ): { data: StoredNote };
  orgNotesStale(orgId: string, limit: number): NoteOrder & { skip: number; select: { id: true } };
  orgNotesDelete(
    stale: { id: string }[],
    id: (row: { id: string }) => string
  ): { where: { id: { in: string[] } } };
  inviteInput(field: 'email', value: unknown, trim: TrimField): InviteFailure | { email: string };
  inviteInput(
    field: 'inviteId',
    value: unknown,
    trim: TrimField,
    actor: string
  ): { inviteId: string; revokedBy: string } | null;
  inviteInput(
    field: 'token',
    value: unknown,
    trim: TrimField,
    encode: (value: string) => string
  ): InviteFailure | { token: string; returnTo: string };
  inviteCreation(
    email: string,
    actor: string,
    address: string | undefined
  ): { email: string; createdBy: string; createdByEmail: string };
  inviteStatusError(status: null, conflict: false): InviteFailure;
  inviteStatusError(status: InviteStatus | null, conflict: true): InviteFailure;
  inviteStatusError(status: InviteStatus, conflict: false): InviteFailure | null;
  inviteRecipient(
    email: string,
    normalize: (value: string) => string,
    invited: () => string
  ): InviteFailure | { usedByEmail: string };
  inviteAccess(disabled: boolean, complete: boolean): InviteFailure | 'claim' | 'devices';
  inviteAccess(disabled: boolean, complete: boolean, enrolled: boolean): InviteFailure | 'claim';
  inviteGrantError(status: string): string | null;
  inviteAudit(
    operation: 'create' | 'revoke' | 'use',
    actor: string,
    id: string,
    label?: string
  ): {
    event: {
      action: 'invite.create' | 'invite.revoke' | 'invite.use';
      actorId: string;
      targetType: 'invite';
      targetId: string;
      targetLabel?: string;
    };
    path: string;
  };
  invitationPolicy(): {
    ttlMs: number;
    lockId: number;
    storeId: string;
    key: string;
    marker: string;
    skipDuplicates: boolean;
  };
  invitationQuery(stale: false): { orderBy: InvitationOrder; take: number };
  invitationQuery(stale: true): { orderBy: InvitationOrder; skip: number; select: { id: true } };
  invitationHasRows(count: number): boolean;
  invitationIsLegacy(value: unknown): value is InviteRecord;
  invitationLegacyRow(record: InviteRecord, date: (ms: number) => Date): InvitationRow;
  invitationRecord(
    read: (key: keyof InviteRecord) => string | Date | null,
    millis: Record<'createdAt' | 'expiresAt' | 'usedAt' | 'revokedAt', () => number>
  ): InviteRecord;
  invitationMatch<T>(rows: T[], matches: (row: T) => boolean): T | null;
  invitationCreate(
    now: number,
    generate: () => string,
    read: (key: 'email' | 'createdBy' | 'createdByEmail') => string,
    date: (ms: number) => Date
  ): NewInvitation;
  invitationClaim(
    read: (key: 'token' | 'usedBy' | 'usedByEmail') => string,
    now: () => Date
  ): {
    where: PendingInvitation & { token: { equals: string } };
    data: { usedAt: Date; usedBy: string; usedByEmail: string };
  };
  invitationRelease(read: (key: 'token' | 'usedBy') => string): {
    where: {
      token: { equals: string };
      usedBy: { equals: string };
      usedAt: { not: null };
      revokedAt: null;
    };
    data: { usedAt: null; usedBy: null; usedByEmail: null };
  };
  invitationRevoke(
    read: (key: 'inviteId' | 'revokedBy') => string,
    now: () => Date
  ): {
    where: PendingInvitation & { id: { equals: string } };
    data: { revokedAt: Date; revokedBy: string };
  };
  intakeSourced(
    input: ContactSubmission,
    email: unknown,
    name: unknown,
    company: unknown,
    phone: unknown
  ): boolean;
  intakePrepare(input: ContactSubmission, sourced: boolean, clock: DateConstructor): object;
  intakeStart(context: object, db: object, clock: DateConstructor): IntakeWork;
  intakeNext(
    context: object,
    db: object,
    previous: IntakeWork,
    result: unknown,
    conflict: new (id: string) => Error
  ): IntakeWork | null;
  healthPage(
    health: SystemHealth,
    report: React.ReactElement,
    create: typeof import('react').createElement
  ): React.ReactElement;
  healthReport(
    health: SystemHealth,
    now: number,
    create: typeof import('react').createElement,
    uptime: (seconds: number) => string
  ): React.ReactElement;
  checkVideo(value: unknown): ParseFailure | UploadedVideo;
  manualOrigin(sameOrigin: boolean): ScheduledError | null;
  manualStart(
    providerOrPublishIdLength: 'instagram' | 'tiktok' | number,
    configure: () => boolean,
    missing: () => string[]
  ): ScheduledError | null;
  manualFinish(trimmedLength: number | null): ScheduledError | null;
  manualConnection(usable: boolean): ScheduledError | null;
  manualValidation(failure: ParseFailure): ScheduledError;
  settingsPage(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    signOut: () => Promise<void>,
    system: ReadonlyArray<{ label: string; value: string }>,
    content: {
      email: string;
      profile: React.ReactElement;
      changeEmail: React.ReactElement;
      theme: React.ReactElement;
      device: string;
      sessions: React.ReactElement;
      count: number;
      label: string;
      bootstrap: string;
      timeline: React.ReactElement;
    }
  ): React.ReactElement;
  settingsSessionIndices(present: boolean[]): number[];
  settingsDeviceLabel(verified: number | null): string;
  settingsAdminLabel(count: number): string;
  settingsBootstrapPlaceholder(count: number): string | null;
  orgDetailPlan(
    demo: unknown,
    checks: unknown,
    environment: string
  ): {
    demo: boolean;
    corroborate: boolean;
    environmentQuery: string;
    checksQuery: string;
    activityLimit: number;
  };
  orgTopActions(entries: [number, number][]): [number, number][];
  orgProfilePage(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    value: React.ComponentType<{ readonly children?: string }>,
    backHref: string,
    fields: {
      activityHref: string;
      checksHref: string;
      avatar: React.ReactElement;
      name: string;
      badgeClass: string;
      badge: string;
      id: string;
      verification: { flag: React.ReactElement; panel: React.ReactElement } | null;
      actions: React.ReactElement;
      identity: [string, string | undefined, string | undefined, string | undefined];
      contact: [string | undefined, string | undefined, string];
      compliance: [string | undefined, string | undefined, string | undefined];
      activity: [string, string, string, string];
      members: React.ReactElement;
      notes: React.ReactElement;
    } | null
  ): React.ReactElement;
  orgActivityPage(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    timeline: typeof import('@/app/features/audit/AuditTimeline').AuditTimeline,
    fields: {
      href: string;
      name: string | null;
      heading: string | null;
      limit: number;
      actions: { action: AuditAction; count: number }[];
      events: AuditEvent[];
    }
  ): React.ReactElement;
  scheduledStart(
    provider: 'instagram' | 'tiktok',
    enabled: boolean,
    verify: (header: string) => boolean,
    configure: () => boolean,
    missing: () => string[]
  ): ScheduledError | { actor: { actorId: string } };
  scheduledBodyError(): ScheduledError;
  scheduledContainer(form: FormData, trim: (id: string) => string): string | null;
  scheduledReelUrl(parsed: ParsedReel): Required<Pick<ParsedReel, 'videoUrl' | 'options'>> | null;
  scheduledUpload(
    provider: 'instagram',
    parsed: ParsedReel,
    bytes: Uint8Array
  ): Pick<ParsedReel, 'options'> & { bytes: Uint8Array };
  scheduledUpload(
    provider: 'tiktok',
    parsed: ParsedPost,
    bytes: Uint8Array
  ): Omit<ParsedPost, 'video'> & { bytes: Uint8Array };
  parsePostForm(form: FormData): ParsedPost | ParseFailure;
  parseReelForm(form: FormData): ParsedReel | ParseFailure;
  isPrivacyLevel(value: unknown): value is TikTokPrivacyLevel;
  requestSignals(subject: string, message: string): DataRequestSignal[];
  requestLink(
    params: Readonly<{ fromContact?: string | string[]; type?: string | string[] }>
  ): [string | null, RequestType | null];
  userDirectory(
    search: boolean,
    cursor: boolean,
    filtered: boolean
  ): {
    search: boolean;
    keepType: boolean;
    current: UserDirectoryQueryFields;
    first: UserDirectoryQueryFields | null;
    clear: UserDirectoryQueryFields | null;
    next: UserDirectoryQueryFields;
  };
  userAccountPage(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    person: {
      initials: string;
      email: string;
      id: string;
      exportData: React.ReactElement;
      emails: string;
      methods: string;
      tenants: string;
      joined: string;
      lastSeen: string | null;
      phones: string | null;
      state: {
        access: 'bootstrap' | 'role' | 'none';
        disabled: boolean;
        emailVerified: boolean | null;
        primary: boolean;
      };
    },
    actions: {
      roleHint: string;
      role: React.ReactElement | null;
      status: React.ReactElement | null;
      verification: React.ReactElement | null;
      sessions: React.ReactElement;
      factors: string;
      reset: React.ReactElement;
      activity: React.ReactElement;
      delete: React.ReactElement | null;
    }
  ): React.ReactElement;
  userListPage(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    options: {
      filter: UserTypeFilter;
      keepType: boolean;
      tabs: { key: UserTypeFilter; href: string; hint: string; label: string }[];
      clear: string | null;
      first: string | null;
      next: string | null;
      count: number;
    },
    exportButton: React.ReactElement,
    search: React.ReactElement,
    contents: React.ReactElement | string
  ): React.ReactElement;
  userDirectoryLinks(
    search: string,
    cursor: string | undefined,
    filter: UserTypeFilter,
    next: string | undefined
  ): {
    current: string;
    first: string | null;
    clear: string | null;
    next: string | null;
    tabs: Record<UserTypeFilter, string>;
  };
  userRowDisplay(
    idUnits: number,
    signedIn: boolean
  ): {
    truncateAt: number | null;
    joined: boolean;
    title: string;
  };
  userDetailDisplay(account: {
    bootstrap: boolean;
    own: boolean;
    admin: boolean;
    verifiedDevices: number;
    emailMethods: number;
    allVerified: boolean;
  }): {
    access: 'bootstrap' | 'role' | 'none';
    roleHint: string;
    canManage: boolean;
    emailVerified: boolean | null;
    hasDevice: boolean;
    totpStatusLabel: string;
  };
  userFilter(value: string): UserTypeFilter;
  userMethods(filter: UserTypeFilter): string[] | null;
  isMobileAppUser(methods: readonly string[]): boolean;
  websiteText(lowerHtml: string): Buffer;
  websiteFallback(lowerName: string, text: string): CorroborationCheck;
  structuralChecks(org: SuperAdminOrganizationDetail): CorroborationCheck[];
  plausibilityDetails(): Record<PlausibilityLevel, Pick<CorroborationCheck, 'status' | 'detail'>>;
  corroborationLevel(checks: CorroborationCheck[]): CorroborationLevel;
  businessRequest(
    operation: 'list' | 'detail' | 'members' | 'update',
    id?: string
  ):
    | { method: 'patch'; path: string }
    | {
        method: 'get';
        path: string;
        field: 'businesses' | 'business' | 'members';
        copyConfig: boolean;
        emptyList: boolean;
      };
  businessLoadConfig(
    cookie: string | null,
    baseUrl: string
  ): { headers: { cookie: string }; baseUrl: string };
  businessLoadResult(
    failed: boolean,
    value: SuperAdminOrganization[] | string
  ): { organizations: SuperAdminOrganization[]; loadError: boolean; loadErrorDetail?: string };
  businessLoadMessage(baseUrl: string, environment: string, detail?: string): string;
  businessState(active: boolean, verified: boolean): VerificationState;
  organizationId(input: unknown): string | null;
  organizationStatusPlan(
    intent: 'verify' | 'suspend' | 'reactivate',
    environment: string,
    defaultEnvironment: string,
    read: (field: 'isActive' | 'isVerified') => boolean | undefined
  ): {
    patch: OrganizationStatusPatch | null;
    action: 'org.verify' | 'org.suspend' | 'org.reactivate';
    targetType: 'organization';
    includeEnvironment: boolean;
    views: [string, string, string, string];
  };
  prepareOrganizationNote(
    org: unknown,
    content: unknown,
    max: number
  ):
    | { error: string }
    | {
        orgId: string;
        content: string;
        action: 'org.note_add';
        targetType: 'organization';
        detail: string;
      };
  organizationDirectory(
    create: typeof import('react').createElement,
    link: typeof import('next/link').default,
    fields: {
      navigation: OrganizationNavigation;
      counts: Record<OrgFilter, number>;
      matches: number;
      error: string | null;
      environments: React.ReactElement;
      business: React.ReactElement;
      hourglass: React.ReactElement;
      search: React.ReactElement;
      table: React.ReactElement;
    }
  ): React.ReactElement;
  organizationTable(
    create: typeof import('react').createElement,
    rows: {
      key: string;
      avatar: React.ReactElement;
      link: React.ReactElement;
      kind: string;
      badge: React.ReactElement;
      members: number;
      created: string;
      actions: React.ReactElement;
    }[]
  ): React.ReactElement;
  organizationPageQuery(
    status: unknown,
    search: unknown,
    demo: unknown,
    env: unknown,
    environments: readonly ApiEnvironment[],
    defaultEnvironment: ApiEnvironment
  ): { navigation: OrganizationNavigation; searchTerm: string };
  organizationPageView(
    failed: boolean,
    organizations: readonly SuperAdminOrganization[],
    counts: Record<OrgFilter, number>,
    filtered: readonly SuperAdminOrganization[]
  ): {
    failed: boolean;
    countLabel: string | null;
    banner: string | null;
    emptyMessage: string;
    noMatch: string | null;
  };
  organizationFilter(value: string): OrgFilter;
  parseOrgFilter(value: string | undefined): OrgFilter;
  filterOrganizations(
    organizations: SuperAdminOrganization[],
    options: { state?: OrgFilter; search?: string }
  ): SuperAdminOrganization[];
  organizationCounts(organizations: SuperAdminOrganization[]): Record<OrgFilter, number>;
  matchingOrganizations(rows: Business[], state: OrgFilter, search: string): number[];
  countOrganizations(rows: Business[]): Record<OrgFilter, number>;
  pendingOrganizations(
    rows: SuperAdminOrganization[],
    date: DateConstructor
  ): SuperAdminOrganization[];
  approvalWait(createdAt: string, now: number, date: DateConstructor): string;
  approvalOrder(created: number[]): number[];
  businessWait(created: number, now: number): string;
  filterAuditEvents(events: AuditEvent[], options: AuditFilterOptions): AuditEvent[];
  auditSearch(value: string): string;
  auditWhere(options: AuditFilterOptions, date: DateConstructor): AuditWhere;
  auditDayBound(ms: number, end: boolean): number | undefined;
  auditRequestedPage(value: number): number;
  auditHref(query: {
    action: AuditActionFilter;
    search: string;
    from: string;
    to: string;
    page: number;
  }): string;
  auditPage(
    total: number,
    requested: number,
    size: number
  ): {
    page: number;
    totalPages: number;
    start: number;
    end: number;
  };
  escapeCsvField(value: string): string;
  rowsToCsv(
    headers: readonly string[],
    rows: ReadonlyArray<ReadonlyArray<string | number>>
  ): string;
  userExportPage(completed: number, hasCursor: boolean): { tenantId: string; limit: number } | null;
  userExportRow(
    user: {
      id: string;
      emails: readonly string[];
      loginMethods: readonly { recipeId: string }[];
      tenantIds: readonly string[];
      timeJoined: number;
    },
    date: DateConstructor
  ): UserCsvRow;
  usersCsv(rows: [string, string, string, string, string][]): string;
  auditChainStatus(read: (check: AuditChainCheck, index: number) => boolean): {
    length: number;
    reason?: 'head-unchained' | 'content-altered' | 'link-broken';
  };
  auditCsv(rows: [string, string, string, string, string, string][]): string;

  parseConsentSubmission(
    body: Record<string, unknown>,
    userAgent?: string
  ): ConsentSubmission | null;

  parseContact(body: Record<string, unknown>): Omit<ContactSubmission, 'submittedAt'> | null;
  isHoneypotTripped(body: Record<string, unknown>): boolean;
  contactLimits(): Readonly<{
    email: number;
    name: number;
    company: number;
    phone: number;
    subject: number;
    message: number;
    sourceUrl: number;
    sourceRequestId: number;
  }>;
}

const load = process.getBuiltinModule('node:module').createRequire(`${process.cwd()}/package.json`);
const native: NativeApi = load(
  process.env.NODE_ENV === 'production' ? './.next/server/superadmin.node' : './native/index.node'
);

export const recipientsRequireRoles: NativeApi['recipientsRequireRoles'] =
  native.recipientsRequireRoles;

export const {
  analyticsActivity,
  analyticsMethodRow,
  analyticsMethods,
  analyticsMfa,
  analyticsOverview,
  analyticsPanels,
  analyticsQuery,
  analyticsTrend,
  analyticsVerification,
  apListing,
  apCounts,
  apOverview,
  apRevocations,
  apRevokedIds,
  apSigningKey,
  healthResponse,
  publicHealth,
  serviceCheck,
  runtimeStats,
  formatUptime,
  panelSession,
  panelRole,
  panelAccess,
  accountState,
  disableChange,
  isMfaComplete,
  bootstrapPolicy,
  canChangeAccount,
  checkRoleHolders,
  hasConfirmedHolder,
  dashboardShell,
  composeScreen,
  discordScreen,
  licenseLookup,
  licenseAccess,
  mailTarget,
  mailTenantIndex,
  mailUseDefault,
  mailAccepted,
  mailAfterCheck,
  mailChanged,
  socialConfigReady,
  socialConfigMissing,
  forbiddenPage,
  auditDownloadQuery,
  auditDownloadRow,
  signInView,
  guestLayout,
  contactLookups,
  contactSelect,
  contactLinked,
  requestAddress,
  consentWrites,
  consentActivity,
  consentFill,
  consentEventRow,
  latestSubmissionQuery,
  systemReport,
  validEmailShape,
  systemInfoRows,
  actionGuard,
  accountReport,
  firstLoginMethods,
  unreadableExportSection,
  auditHistoryLimit,
  auditHistory,
  validAuditEvent,
  auditResolvers,
  presentAuditEvent,
  platformEnvironment,
  platformParameter,
  platformRequest,
  platformErrorPrefix,
  webhookAllowed,
  sessionRevokeAll,
  sessionBody,
  sessionExpiry,
  organizationMembers,
  organizationRoster,
  memberUsesCode,
  memberJoinDate,
  organizationAvatarDimension,
  auditViewPage,
  auditViewEntries,
  auditViewEntry,
  auditViewIntegrity,
  auditViewBanner,
  auditViewReasons,
  auditViewWording,
  auditViewEmpty,
  auditViewRow,
  socialInstructions,
  socialDisconnected,
  instagramReel,
  instagramLapsed,
  tiktokPost,
  organizationChecksPanel,
  organizationCheckBadge,
  organizationBackendTab,
  requestFlag,
  documentView,
  skipLink,
  invitationStatus,
  invitationLetter,
  invitationEntry,
  invitationRegister,
  invitePresentation,
  inviteReturnTo,
  accountNotification,
  bulkNotification,
  campaignNotification,
  subjectRequestId,
  subjectAuthorization,
  authorizedSubject,
  subjectExportEvent,
  subjectErasureEvent,
  subjectDownload,
  subjectEmailInput,
  subjectExportQueries,
  subjectExportReport,
  subjectErasureQueries,
  subjectEventUpdate,
  subjectConsentUpdate,
  subjectErasureCounts,
  subjectErasureReport,
  projectSubjectLead,
  projectSubjectConsent,
  projectSubjectRequest,
  projectAccountAudit,
  reduceActorsToRole,
  dashboardLoading,
  noteHistory,
  missingPage,
  campaignDraft,
  campaignDelivery,
  campaignReceipt,
  campaignQuery,
  isLegacyCampaign,
  mergeCampaigns,
  startCampaign,
  campaignWorkers,
  nextCampaignItem,
  recordCampaignResult,
  campaignTally,
  publishOutcome,
  instagramPublishOutcome,
  publishFailure,
  organizationEvaluation,
  websiteProbability,
  mapProbabilityToStatus,
  getStatusDetail,
  buildPlausibilityState,
  parsePlausibilityAnswer,
  adminAvatar,
  userAvatar,
  adminHolderIds,
  adminRow,
  adminPage,
  adoptionStats,
  clipsUploadBody,
  clipsContentRange,
  clipsCreatorInfo,
  clipsUploadTarget,
  clipsPublishStatus,
  computeDueAtMs,
  partitionDataRequests,
  contactStatusPlan,
  contactStatusWrite,
  contactStatusApplied,
  inboxPlan,
  inboxQuery,
  inboxEmail,
  inboxGroups,
  inboxCursor,
  inboxTake,
  inboxFallback,
  inboxPage,
  inboxCounts,
  ledgerDecisions,
  ledgerHistory,
  ledgerLatest,
  ledgerLookup,
  ledgerPage,
  ledgerSubject,
  ledgerHistoryEntry,
  ledgerStates,
  reelsContainerStatus,
  reelsProfile,
  reelsPublishingLimit,
  reelsResumableFields,
  reelsUploadTarget,
  reelsUrlFields,
  historyFromRow,
  historyToPublicEvent,
  profileInput,
  profileSession,
  profileNames,
  createStatisticsCache,
  statisticsExpired,
  statisticsSignup,
  statisticsSuccess,
  statisticsUnavailable,
  dashboardApprovals,
  dashboardFetch,
  dashboardInitials,
  dashboardLatest,
  dashboardMethods,
  dashboardOverview,
  dashboardPanels,
  dashboardSignup,
  dashboardRelative,
  dashboardSampleHint,
  dashboardSignups,
  dashboardTone,
  directoryLookup,
  directoryUserHits,
  directoryOrganizationHits,
  directoryLicenses,
  directoryListings,
  directoryResult,
  directoryInvalidJson,
  directoryListing,
  directoryOwner,
  directoryConflict,
  recipientsUseRoles,
  recipientsPage,
  recipientsFirstEmail,
  recipientsUnique,
  recipientsStartSync,
  recipientsCheckContacts,
  recipientsComplete,
  approvalsQuery,
  approvalsPage,
  approvalsCard,
  privacyContact,
  privacyPrefill,
  privacyRegisterReads,
  privacyRecord,
  privacyRegister,
  privacyStat,
  privacySubject,
  privacyCanErase,
  privacyRequestList,
  privacyRequestTable,
  privacyDeadline,
  privacyLead,
  privacyLedger,
  privacyHistory,
  privacyCurrent,
  privacyBody,
  privacySectionCount,
  privacySection,
  privacyLeadFields,
  privacyConsent,
  prepareRequestCreation,
  prepareRequestUpdate,
  finishRequestWrite,
  socialStored,
  socialValid,
  socialRenewal,
  socialKeepAfterFailure,
  socialReplace,
  socialDurationMs,
  socialQuery,
  socialPage,
  socialErrorMessage,
  socialConnectedMessage,
  socialLoadStep,
  instagramCard,
  socialDisconnectStart,
  socialDisconnectFinish,
  connectionStart,
  connectionCompletion,
  connectionQuery,
  connectionLifetime,
  connectionExpiry,
  intakeGate,
  intakeRetrySeconds,
  intakeInvalidJson,
  contactPlan,
  consentBadges,
  consentRegister,
  consentHeading,
  consentDetail,
  consentTrail,
  consentLayout,
  consentQuery,
  consentNextPrefix,
  consentEmpty,
  consentTruncateAt,
  consentInitials,
  consentDate,
  consentEventSuffix,
  consentNoEvents,
  consentDecision,
  consentPlan,
  intakeFinish,
  crmInbox,
  crmSubmission,
  crmCampaigns,
  crmCampaignRow,
  crmOverview,
  crmShowFailures,
  crmQueue,
  crmInitials,
  crmCard,
  crmEmpty,
  rateWindow,
  rateRejection,
  authCacheFallback,
  authExpirations,
  messageSettings,
  messageTest,
  messageBroadcast,
  messageDefaults,
  messageDelivery,
  invalidMessageTarget,
  messageFailure,
  licenseInput,
  licenseKeyError,
  licenseIssuePlan,
  licenseRevocation,
  licenseRevoked,
  acceptsUserTarget,
  planUserAction,
  bulkUserTargets,
  bulkUserNext,
  bulkUserCounts,
  caseloadApplied,
  caseloadConflict,
  caseloadCounts,
  caseloadCreate,
  caseloadLookup,
  caseloadTransition,
  sameAppOrigin,
  clearSettingsSession,
  settingsEmail,
  settingsOutcome,
  settingsUpdate,
  signoutResponse,
  orgNotesBatch,
  orgNotesCheck,
  orgNotesCreate,
  orgNotesDelete,
  orgNotesLegacy,
  orgNotesLegacyKey,
  orgNotesLookup,
  orgNotesMark,
  orgNotesNonempty,
  orgNotesRecent,
  orgNotesRow,
  orgNotesStale,
  inviteAccess,
  inviteAudit,
  inviteCreation,
  inviteGrantError,
  inviteInput,
  inviteRecipient,
  inviteStatusError,
  invitationPolicy,
  invitationQuery,
  invitationHasRows,
  invitationIsLegacy,
  invitationLegacyRow,
  invitationRecord,
  invitationMatch,
  invitationCreate,
  invitationClaim,
  invitationRelease,
  invitationRevoke,
  intakeSourced,
  intakePrepare,
  intakeStart,
  intakeNext,
  healthPage,
  healthReport,
  checkVideo,
  manualOrigin,
  manualStart,
  manualFinish,
  manualConnection,
  manualValidation,
  settingsPage,
  settingsSessionIndices,
  settingsDeviceLabel,
  settingsAdminLabel,
  settingsBootstrapPlaceholder,
  orgDetailPlan,
  orgTopActions,
  orgActivityPage,
  orgProfilePage,
  scheduledStart,
  scheduledBodyError,
  scheduledContainer,
  scheduledReelUrl,
  scheduledUpload,
  parsePostForm,
  parseReelForm,
  isPrivacyLevel,
  requestSignals,
  requestLink,
  userDirectory,
  userAccountPage,
  userListPage,
  userDirectoryLinks,
  userRowDisplay,
  userDetailDisplay,
  userFilter,
  userMethods,
  isMobileAppUser,
  websiteText,
  websiteFallback,
  structuralChecks,
  plausibilityDetails,
  corroborationLevel,
  businessRequest,
  businessLoadConfig,
  businessLoadResult,
  businessLoadMessage,
  businessState,
  organizationId,
  organizationStatusPlan,
  prepareOrganizationNote,
  organizationDirectory,
  organizationTable,
  organizationPageQuery,
  organizationPageView,
  organizationFilter,
  parseOrgFilter,
  filterOrganizations,
  organizationCounts,
  matchingOrganizations,
  countOrganizations,
  pendingOrganizations,
  approvalWait,
  approvalOrder,
  businessWait,
  filterAuditEvents,
  auditSearch,
  auditWhere,
  auditDayBound,
  auditRequestedPage,
  auditHref,
  auditPage,
  contactLimits,
  isHoneypotTripped,
  parseContact,
  parseConsentSubmission,
  auditChainStatus,
  auditCsv,
  userExportPage,
  userExportRow,
  usersCsv,
  escapeCsvField,
  rowsToCsv,
} = native;
