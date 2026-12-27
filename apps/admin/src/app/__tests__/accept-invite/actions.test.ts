jest.mock('server-only', () => ({}));

const redirectMock = jest.fn();
jest.mock('next/navigation', () => ({
  redirect: (...a: unknown[]) => redirectMock(...a),
}));

jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  getAuthenticatedSession: jest.fn(),
  isDisabledOrUnknown: jest.fn(),
}));

jest.mock('supertokens-node/recipe/totp', () => ({
  __esModule: true,
  default: { listDevices: jest.fn() },
}));

jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: { getUser: jest.fn() },
}));

jest.mock('supertokens-node/recipe/userroles', () => ({
  __esModule: true,
  default: { addRoleToUser: jest.fn(), removeUserRole: jest.fn() },
}));

jest.mock('@/app/features/audit/store', () => ({
  recordAuditEvent: jest.fn(),
}));

jest.mock('@/app/features/invites/store', () => ({
  getInviteByToken: jest.fn(),
  markInviteUsed: jest.fn(),
  releaseInvite: jest.fn(),
}));

import SuperTokens from 'supertokens-node';
import TotpNode from 'supertokens-node/recipe/totp';
import UserRolesNode from 'supertokens-node/recipe/userroles';

import { acceptInviteAction } from '@/app/(routes)/accept-invite/actions';
import { getAuthenticatedSession, isDisabledOrUnknown } from '@/app/config/backend';
import { DEFAULT_TENANT_ID, SUPERADMIN_ROLE } from '@/app/constants';
import { recordAuditEvent } from '@/app/features/audit/store';
import { getInviteByToken, markInviteUsed, releaseInvite } from '@/app/features/invites/store';
import type { InviteRecord } from '@/app/features/invites/types';

const mockGetSession = getAuthenticatedSession as jest.MockedFunction<
  typeof getAuthenticatedSession
>;
const mockGetUser = SuperTokens.getUser as jest.MockedFunction<typeof SuperTokens.getUser>;
const mockDisabled = isDisabledOrUnknown as jest.MockedFunction<typeof isDisabledOrUnknown>;
const mockListDevices = TotpNode.listDevices as jest.MockedFunction<typeof TotpNode.listDevices>;
const mockAddRole = UserRolesNode.addRoleToUser as jest.MockedFunction<
  typeof UserRolesNode.addRoleToUser
>;
const mockRemoveRole = UserRolesNode.removeUserRole as jest.MockedFunction<
  typeof UserRolesNode.removeUserRole
>;
const mockGetInvite = getInviteByToken as jest.MockedFunction<typeof getInviteByToken>;
const mockMarkUsed = markInviteUsed as jest.MockedFunction<typeof markInviteUsed>;
const mockRelease = releaseInvite as jest.MockedFunction<typeof releaseInvite>;
const mockRecordAudit = recordAuditEvent as jest.MockedFunction<typeof recordAuditEvent>;

const NOW = 1_700_000_000_000;

function invite(over: Partial<InviteRecord> = {}): InviteRecord {
  return {
    id: 'inv-1',
    token: 'tok-1',
    email: 'new@x.com',
    createdBy: 'admin-1',
    createdByEmail: 'admin@x.com',
    createdAt: NOW - 1000,
    expiresAt: NOW + 86_400_000,
    ...over,
  };
}

function formData(fields: Record<string, string>): FormData {
  const fd = new FormData();
  for (const [k, v] of Object.entries(fields)) fd.set(k, v);
  return fd;
}

beforeEach(() => {
  jest.clearAllMocks();
  jest.spyOn(Date, 'now').mockReturnValue(NOW);
  mockGetInvite.mockResolvedValue(invite());
  mockGetSession.mockResolvedValue({ userId: 'u-9', mfaComplete: true } as Awaited<
    ReturnType<typeof getAuthenticatedSession>
  >);
  mockDisabled.mockResolvedValue(false);
  mockListDevices.mockResolvedValue({ status: 'OK', devices: [] } as Awaited<
    ReturnType<typeof TotpNode.listDevices>
  >);
  mockGetUser.mockResolvedValue({ emails: ['new@x.com'] } as Awaited<
    ReturnType<typeof SuperTokens.getUser>
  >);
  mockMarkUsed.mockResolvedValue(true);
  mockRelease.mockResolvedValue(true);
  mockAddRole.mockResolvedValue({ status: 'OK', didUserAlreadyHaveRole: false });
  mockRemoveRole.mockResolvedValue({ status: 'OK', didUserHaveRole: true });
});

afterEach(() => {
  jest.restoreAllMocks();
});

/** Every rejection path must leave the caller without the super-admin role. */
function expectNoGrant() {
  expect(mockAddRole).not.toHaveBeenCalled();
  expect(mockMarkUsed).not.toHaveBeenCalled();
  expect(redirectMock).not.toHaveBeenCalled();
}

describe('acceptInviteAction', () => {
  it('marks the invite used, grants the role, audits it, and redirects', async () => {
    await acceptInviteAction(formData({ token: 'tok-1' }));

    expect(mockGetSession).toHaveBeenCalledWith('/accept-invite?token=tok-1');
    expect(mockAddRole).toHaveBeenCalledWith(DEFAULT_TENANT_ID, 'u-9', SUPERADMIN_ROLE);
    expect(mockMarkUsed).toHaveBeenCalledWith({
      token: 'tok-1',
      usedBy: 'u-9',
      usedByEmail: 'new@x.com',
    });
    expect(mockMarkUsed.mock.invocationCallOrder[0]).toBeLessThan(
      mockAddRole.mock.invocationCallOrder[0]
    );
    expect(mockRecordAudit).toHaveBeenCalledWith({
      action: 'invite.use',
      actorId: 'u-9',
      targetType: 'invite',
      targetId: 'inv-1',
    });
    expect(redirectMock).toHaveBeenCalledWith('/dashboard');
  });

  it('starts the status recheck before granting access when two claims settle together', async () => {
    mockGetInvite
      .mockResolvedValueOnce(invite())
      .mockResolvedValueOnce(invite())
      .mockResolvedValueOnce(invite({ usedAt: NOW, usedBy: 'u-9' }));
    mockMarkUsed.mockResolvedValueOnce(true).mockResolvedValueOnce(false);

    const results = await Promise.all([
      acceptInviteAction(formData({ token: 'tok-1' })),
      acceptInviteAction(formData({ token: 'tok-1' })),
    ]);

    expect(results).toContainEqual({ error: 'This invite has already been used.' });
    expect(mockMarkUsed).toHaveBeenCalledTimes(2);
    expect(mockGetInvite).toHaveBeenCalledTimes(3);
    expect(mockGetInvite.mock.invocationCallOrder[2]).toBeLessThan(
      mockAddRole.mock.invocationCallOrder[0]
    );
    expect(mockAddRole).toHaveBeenCalledTimes(1);
    expect(mockRelease).not.toHaveBeenCalled();
    expect(mockRecordAudit).toHaveBeenCalledTimes(1);
    expect(redirectMock).toHaveBeenCalledTimes(1);
  });

  it('keeps the invitee email address out of the audit record', async () => {
    await acceptInviteAction(formData({ token: 'tok-1' }));

    const [event] = mockRecordAudit.mock.calls[0];
    // Asserted over every value, not just targetLabel: recordAuditEvent already
    // resolves actorEmail from actorId, so the address reaching this call under any
    // key would store it twice on one row. targetType 'invite' also keeps the store
    // from back-filling a label, which it does only for targetType 'user'.
    expect(Object.values(event)).not.toContain('new@x.com');
    expect(event).not.toHaveProperty('targetLabel');
  });

  it('stops when the role grant is unavailable', async () => {
    mockAddRole.mockResolvedValue({ status: 'UNKNOWN_ROLE_ERROR' });

    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).rejects.toThrow(
      'The super-admin role is unavailable.'
    );

    expect(mockMarkUsed).toHaveBeenCalledTimes(1);
    expect(mockRelease).toHaveBeenCalledWith({ token: 'tok-1', usedBy: 'u-9' });
    expect(mockRecordAudit).not.toHaveBeenCalled();
    expect(redirectMock).not.toHaveBeenCalled();
  });

  it('can be accepted on a second try after the role grant was unavailable', async () => {
    mockAddRole.mockResolvedValueOnce({ status: 'UNKNOWN_ROLE_ERROR' });
    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).rejects.toThrow(
      'The super-admin role is unavailable.'
    );
    expect(mockRelease).toHaveBeenCalledTimes(1);

    await acceptInviteAction(formData({ token: 'tok-1' }));

    expect(mockMarkUsed).toHaveBeenCalledTimes(2);
    expect(mockAddRole).toHaveBeenCalledTimes(2);
    expect(mockRecordAudit).toHaveBeenCalledTimes(1);
    expect(redirectMock).toHaveBeenCalledWith('/dashboard');
  });

  it('keeps the invite used when the role grant fails without an answer', async () => {
    const failure = new Error('roles unavailable');
    mockAddRole.mockRejectedValueOnce(failure);

    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).rejects.toBe(failure);

    expect(mockRelease).not.toHaveBeenCalled();
    expect(mockRecordAudit).not.toHaveBeenCalled();
    expect(redirectMock).not.toHaveBeenCalled();
  });

  it('does not grant the role when marking the invite used fails', async () => {
    const failure = new Error('invite store unavailable');
    mockMarkUsed.mockRejectedValueOnce(failure);

    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).rejects.toBe(failure);

    expect(mockAddRole).not.toHaveBeenCalled();
    expect(mockRemoveRole).not.toHaveBeenCalled();
    expect(mockRecordAudit).not.toHaveBeenCalled();
    expect(redirectMock).not.toHaveBeenCalled();
  });

  it.each([
    [invite({ revokedAt: NOW - 1 }), 'This invite has been revoked.'],
    [
      invite({ expiresAt: NOW - 1 }),
      'This invite link has expired. Ask a super-admin to generate a new one.',
    ],
    [invite({ usedAt: NOW - 1, usedBy: 'someone-else' }), 'This invite has already been used.'],
    [invite({ usedAt: NOW - 1, usedBy: 'u-9' }), 'This invite has already been used.'],
    [invite(), 'The invite status changed. Try again.'],
  ])(
    'returns the latest status when the invite can no longer be marked used',
    async (latest, error) => {
      mockMarkUsed.mockResolvedValue(false);
      mockGetInvite.mockResolvedValueOnce(invite()).mockResolvedValueOnce(latest);

      await expect(acceptInviteAction(formData({ token: 'tok-1' }))).resolves.toEqual({ error });

      expect(mockGetInvite).toHaveBeenCalledTimes(2);
      expect(mockAddRole).not.toHaveBeenCalled();
      expect(mockRecordAudit).not.toHaveBeenCalled();
    }
  );

  it('stops when the invite no longer exists after validation', async () => {
    mockMarkUsed.mockResolvedValue(false);
    mockGetInvite.mockResolvedValueOnce(invite()).mockResolvedValueOnce(null);

    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).resolves.toEqual({
      error: 'Invite not found or already used.',
    });
    expect(mockAddRole).not.toHaveBeenCalled();
  });

  it('does not grant the role again from an invite the same account already used', async () => {
    mockGetInvite.mockResolvedValue(invite({ usedAt: NOW - 1, usedBy: 'u-9' }));

    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).resolves.toEqual({
      error: 'This invite has already been used.',
    });

    expectNoGrant();
    expect(mockRecordAudit).not.toHaveBeenCalled();
  });

  it('does not restore the role from an expired invite used by the same account', async () => {
    mockGetInvite.mockResolvedValue(
      invite({ usedAt: NOW - 86_400_000, usedBy: 'u-9', expiresAt: NOW - 1 })
    );

    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).resolves.toEqual({
      error: 'This invite has already been used.',
    });

    expectNoGrant();
  });

  it('grants the role only after the invite is validated', async () => {
    // Ordering matters: a revoked or expired invite must never reach addRoleToUser.
    mockGetInvite.mockResolvedValue(invite({ revokedAt: NOW - 1 }));
    await acceptInviteAction(formData({ token: 'tok-1' }));
    expectNoGrant();
  });

  it.each([
    ['a missing token', {}, 'Invalid invite token.'],
    ['an empty token', { token: '   ' }, 'Invalid invite token.'],
  ])('rejects %s', async (_label, fields, message) => {
    const result = await acceptInviteAction(formData(fields as Record<string, string>));
    expect(result).toEqual({ error: message });
    expect(mockGetInvite).not.toHaveBeenCalled();
    expectNoGrant();
  });

  it('rejects an unknown token', async () => {
    mockGetInvite.mockResolvedValue(null);
    const result = await acceptInviteAction(formData({ token: 'nope' }));
    expect(result).toEqual({ error: 'Invite not found or already used.' });
    expectNoGrant();
  });

  it('rejects an expired invite with a renewal hint', async () => {
    mockGetInvite.mockResolvedValue(invite({ expiresAt: NOW - 1 }));
    const result = await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(result.error).toMatch(/expired/i);
    expectNoGrant();
  });

  it('rejects a revoked invite', async () => {
    mockGetInvite.mockResolvedValue(invite({ revokedAt: NOW - 1 }));
    const result = await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(result).toEqual({ error: 'This invite has been revoked.' });
    expectNoGrant();
  });

  it('rejects an already-used invite', async () => {
    mockGetInvite.mockResolvedValue(invite({ usedAt: NOW - 1, usedBy: 'someone' }));
    const result = await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(result).toEqual({ error: 'This invite has already been used.' });
    expectNoGrant();
  });

  it('rejects an account with no email', async () => {
    mockGetUser.mockResolvedValue(undefined);
    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).resolves.toEqual({
      error: 'Sign in with the email address this invitation was sent to.',
    });
    expectNoGrant();
  });

  it('rejects an authenticated account with a different email', async () => {
    mockGetUser.mockResolvedValue({ emails: ['other@x.com'] } as Awaited<
      ReturnType<typeof SuperTokens.getUser>
    >);
    await expect(acceptInviteAction(formData({ token: 'tok-1' }))).resolves.toEqual({
      error: 'Sign in with the email address this invitation was sent to.',
    });
    expectNoGrant();
  });

  it('matches the invited email case-insensitively', async () => {
    mockGetInvite.mockResolvedValue(invite({ email: 'New@X.COM' }));
    await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(mockAddRole).toHaveBeenCalledWith(DEFAULT_TENANT_ID, 'u-9', SUPERADMIN_ROLE);
  });

  it('audits the accepting user as the actor, not the inviter', async () => {
    // This event is the privilege escalation itself, so the actor has to be the
    // account that gained super-admin. Attributing it to the inviter would keep
    // the escalation out of the new admin's own activity feed and leave them
    // recorded only as a denormalised label. The inviter stays recoverable
    // through targetId -> the invite's createdBy.
    mockGetInvite.mockResolvedValue(invite({ createdBy: 'admin-7' }));
    await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(mockRecordAudit).toHaveBeenCalledWith(
      expect.objectContaining({ actorId: 'u-9', targetType: 'invite', targetId: 'inv-1' })
    );
  });
});

describe('acceptInviteAction authorization', () => {
  // The grant path is the only place in the panel that HANDS OUT super-admin.
  // requireSuperAdmin() - which merely consumes the role - checks the disabled
  // flag and the second factor; before this the grant checked neither.
  it('refuses a disabled account even with a valid session and a matching email', async () => {
    mockDisabled.mockResolvedValue(true);
    const res = await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(res.error).toMatch(/cannot accept invitations/i);
    expectNoGrant();
  });

  it('refuses a first-factor-only session when the account already has TOTP enrolled', async () => {
    mockGetSession.mockResolvedValue({ userId: 'u-9', mfaComplete: false } as Awaited<
      ReturnType<typeof getAuthenticatedSession>
    >);
    mockListDevices.mockResolvedValue({
      status: 'OK',
      devices: [{ name: 'd1', period: 30, skew: 1, verified: true }],
    } as Awaited<ReturnType<typeof TotpNode.listDevices>>);
    const res = await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(res.error).toMatch(/second factor/i);
    expectNoGrant();
  });

  it('allows a new admin with no second factor enrolled to accept', async () => {
    // The separating case: requiring MFA unconditionally would deadlock exactly
    // this person, so the check must key on whether a device exists.
    mockGetSession.mockResolvedValue({ userId: 'u-9', mfaComplete: false } as Awaited<
      ReturnType<typeof getAuthenticatedSession>
    >);
    mockListDevices.mockResolvedValue({ status: 'OK', devices: [] } as Awaited<
      ReturnType<typeof TotpNode.listDevices>
    >);
    await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(mockAddRole).toHaveBeenCalledWith(DEFAULT_TENANT_ID, 'u-9', SUPERADMIN_ROLE);
  });

  it('does not count an unverified TOTP device as an enrolled second factor', async () => {
    mockGetSession.mockResolvedValue({ userId: 'u-9', mfaComplete: false } as Awaited<
      ReturnType<typeof getAuthenticatedSession>
    >);
    mockListDevices.mockResolvedValue({
      status: 'OK',
      devices: [{ name: 'd1', period: 30, skew: 1, verified: false }],
    } as Awaited<ReturnType<typeof TotpNode.listDevices>>);
    await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(mockAddRole).toHaveBeenCalled();
  });

  it('demands the second factor when the device list cannot be read', async () => {
    mockGetSession.mockResolvedValue({ userId: 'u-9', mfaComplete: false } as Awaited<
      ReturnType<typeof getAuthenticatedSession>
    >);
    mockListDevices.mockRejectedValue(new Error('core unreachable'));
    const res = await acceptInviteAction(formData({ token: 'tok-1' }));
    expect(res.error).toMatch(/second factor/i);
    expectNoGrant();
  });
});
