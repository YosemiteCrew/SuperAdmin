/**
 * @jest-environment node
 */
import { renderToStaticMarkup } from 'react-dom/server';
import AuditLogPage from '@/app/(routes)/(dashboard)/audit/page';
import { exportSubjectDataAction } from '@/app/(routes)/(dashboard)/privacy/requests/[id]/actions';
import { exportAccountDataAction } from '@/app/(routes)/(dashboard)/users/[id]/actions';

const session = jest.fn();
const roles = jest.fn();
const metadata = jest.fn();
const revoke = jest.fn();
const user = jest.fn();
const request = jest.fn();
const readPage = jest.fn();
const write = jest.fn();
const history = jest.fn();

jest.mock('next/headers', () => ({ cookies: async () => ({ getAll: () => [] }) }));
jest.mock('next/navigation', () => ({
  redirect(path: string) {
    throw new Error(path);
  },
}));
jest.mock('@/app/config/appInfo', () => ({ appInfo: { appName: 'Test' } }));
jest.mock('@/app/config/env.server', () => ({
  serverEnv: { supertokensConnectionUri: 'https://panel.test', superadminBootstrapEmails: [] },
}));
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: { init: jest.fn(), getUser: (id: string) => user(id) },
}));
jest.mock('supertokens-node/nextjs', () => ({ getSSRSession: () => session() }));
jest.mock('supertokens-node/recipe/emailpassword', () => ({ init: jest.fn() }));
jest.mock('supertokens-node/recipe/emailverification', () => ({ init: jest.fn() }));
jest.mock('supertokens-node/recipe/totp', () => ({ init: jest.fn() }));
jest.mock('supertokens-node/recipe/multifactorauth', () => ({
  init: jest.fn(),
  FactorIds: { EMAILPASSWORD: 'emailpassword', TOTP: 'totp' },
}));
jest.mock('supertokens-node/recipe/openid', () => ({
  __esModule: true,
  default: { getOpenIdDiscoveryConfiguration: async () => ({ issuer: 'https://panel.test' }) },
}));
jest.mock('supertokens-node/recipe/session', () => ({
  __esModule: true,
  default: {
    init: jest.fn(),
    revokeAllSessionsForUser: (id: string) => revoke(id),
    getAllSessionHandlesForUser: async () => ['first', 'second'],
  },
}));
jest.mock('supertokens-node/recipe/usermetadata', () => ({
  __esModule: true,
  default: { init: jest.fn(), getUserMetadata: (id: string) => metadata(id) },
}));
jest.mock('supertokens-node/recipe/userroles', () => ({
  __esModule: true,
  default: { init: jest.fn(), getRolesForUser: (_: string, id: string) => roles(id) },
}));
jest.mock('@superadmin/database', () => ({
  prisma: {
    contactLead: { findUnique: async () => null },
    consentSubject: { findMany: async () => [] },
    dataRequest: {
      findUnique: (input: unknown) => request(input),
      findMany: async () => [
        {
          id: 'case',
          type: 'access',
          status: 'received',
          notes: null,
          receivedAt: new Date(1),
          dueAt: new Date(2),
          fulfilledAt: null,
          handledBy: 'internal',
        },
      ],
    },
  },
}));
jest.mock('@/app/features/audit/store', () => ({
  getAuditEventPage: (...args: unknown[]) => readPage(...args),
  verifyAuditChain: async () => ({ ok: true, length: 0, total: 0 }),
  readAuditEventsInvolving: (...args: unknown[]) => history(...args),
  recordAuditEvent: (entry: unknown) => write(entry),
  tryRecordAuditEvent: (entry: unknown) => write(entry),
}));

const auditPage = () => AuditLogPage({ searchParams: Promise.resolve({ q: ' target ' }) });

function form() {
  const data = new FormData();
  data.set('userId', 'subject');
  data.set('id', 'case');
  return data;
}

beforeEach(() => {
  jest.clearAllMocks();
  session.mockResolvedValue({
    hasToken: true,
    accessTokenPayload: { sub: 'operator', iss: 'https://panel.test', 'st-mfa': { v: true } },
  });
  metadata.mockResolvedValue({ metadata: {} });
  roles.mockResolvedValue({ roles: ['superadmin'] });
  user.mockResolvedValue(undefined);
  request.mockResolvedValue({ id: 'case', subjectEmail: 'Reader@Example.test', type: 'access' });
  readPage.mockResolvedValue({ items: [], total: 0, hasEvents: true, page: 1, totalPages: 1 });
  write.mockResolvedValue(true);
});

it.each([
  ['signed out', '/auth'],
  ['second step pending', '/auth/mfa/totp'],
  ['missing role', '/forbidden'],
  ['disabled', '/auth?again=1'],
])('denies the page and both downloads when %s', async (state, destination) => {
  if (state === 'signed out') session.mockResolvedValue({ hasToken: false });
  if (state === 'second step pending') {
    session.mockResolvedValue({
      hasToken: true,
      accessTokenPayload: { sub: 'operator', iss: 'https://panel.test' },
    });
  }
  if (state === 'missing role') roles.mockResolvedValue({ roles: [] });
  if (state === 'disabled') metadata.mockResolvedValue({ metadata: { disabledAt: 123 } });

  const redirect = { message: destination };
  await expect(auditPage()).rejects.toMatchObject(redirect);
  await expect(exportAccountDataAction(form())).rejects.toMatchObject(redirect);
  await expect(exportSubjectDataAction(form())).rejects.toMatchObject(redirect);
  expect(readPage).not.toHaveBeenCalled();
  expect(user).not.toHaveBeenCalledWith('subject');
  expect(request).not.toHaveBeenCalled();
  expect(write).not.toHaveBeenCalled();
  expect(revoke.mock.calls).toEqual(
    state === 'disabled' ? [['operator'], ['operator'], ['operator']] : []
  );
});

it('renders the requested audit page after both sign-in steps', async () => {
  const html = renderToStaticMarkup(await auditPage());
  expect(readPage).toHaveBeenCalledWith({ action: 'all', search: 'target' }, 1);
  expect(html).toContain('No activity matches these filters.');
  expect(html).toContain('Export CSV');
  expect(metadata).toHaveBeenCalledWith('operator');
});

it('exports an account with nested actors reduced to their role', async () => {
  const account = {
    id: 'subject',
    emails: ['reader@example.test'],
    tenantIds: ['public'],
    timeJoined: 0,
    loginMethods: [{ recipeId: 'emailpassword' }, { recipeId: 'emailpassword' }],
  };
  user.mockResolvedValue(account);
  const nested = (actor: string) => {
    let node: object = { approvedBy: actor, createdBy: null, nearByName: 'kept' };
    for (let i = 0; i < 128; i++) node = { entries: [node] };
    return node;
  };
  metadata.mockImplementation(async (id) => ({
    metadata: id === 'operator' ? {} : nested('internal'),
  }));
  roles.mockImplementation(async (id) => ({ roles: id === 'operator' ? ['superadmin'] : [] }));
  history.mockResolvedValue({
    asTarget: [{ id: 'a', action: 'user.enable', at: 1, targetType: 'user', actorId: 'internal' }],
    asActor: [],
  });

  const json = await exportAccountDataAction(form());
  if (!json) throw new Error('Missing account download');
  expect(JSON.parse(json)).toEqual({
    exportedAt: expect.any(String),
    account: { ...account, timeJoined: new Date(0).toISOString(), loginMethods: ['emailpassword'] },
    metadata: nested('super-admin'),
    roles: [],
    activeSessionCount: 2,
    auditTrail: {
      asTarget: [
        {
          id: 'a',
          action: 'user.enable',
          at: new Date(1).toISOString(),
          targetType: 'user',
          performedBy: 'super-admin',
        },
      ],
      asActor: [],
    },
  });
  expect(history).toHaveBeenCalledWith('subject', 250);
  expect(write).toHaveBeenCalledWith({
    actorId: 'operator',
    action: 'user.data_export',
    targetType: 'user',
    targetId: 'subject',
  });
});

it('exports a recorded request with its unfinished date and audit result', async () => {
  const data = form();
  data.set('email', 'other@example.test');
  const result = await exportSubjectDataAction(data);
  if (!result) throw new Error('Missing request download');
  expect(request).toHaveBeenCalledWith({ where: { id: 'case' } });
  expect(result.auditRecorded).toBe(true);
  expect(JSON.parse(result.json)).toEqual({
    exportedAt: expect.any(String),
    subjectEmail: 'reader@example.test',
    lead: null,
    consent: [],
    dataRequests: [
      {
        id: 'case',
        type: 'access',
        status: 'received',
        notes: null,
        receivedAt: new Date(1).toISOString(),
        dueAt: new Date(2).toISOString(),
        fulfilledAt: null,
      },
    ],
  });
  expect(write).toHaveBeenCalledWith({
    action: 'privacy.subject_export',
    actorId: 'operator',
    targetType: 'data_request',
    targetId: 'case',
    targetLabel: 'access',
  });
});
