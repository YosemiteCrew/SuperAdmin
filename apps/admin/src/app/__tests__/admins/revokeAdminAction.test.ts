jest.mock('next/cache', () => ({
  revalidatePath: jest.fn(),
}));

jest.mock('supertokens-node/recipe/session', () => ({}));
jest.mock('supertokens-node/recipe/usermetadata', () => ({}));

const removeUserRoleMock = jest.fn();
const getUsersThatHaveRoleMock = jest.fn();
jest.mock('supertokens-node/recipe/userroles', () => ({
  __esModule: true,
  default: {
    removeUserRole: (...args: unknown[]) => removeUserRoleMock(...args),
    getUsersThatHaveRole: (...args: unknown[]) => getUsersThatHaveRoleMock(...args),
  },
}));

jest.mock('@/app/features/audit/store', () => ({ recordAuditEvent: jest.fn() }));

const canRevokeSuperAdminRoleMock = jest.fn();
jest.mock('@/app/features/users/adminRoleRevocation', () => ({
  canRevokeSuperAdminRole: (...args: unknown[]) => canRevokeSuperAdminRoleMock(...args),
}));

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: (...args: unknown[]) => requireSuperAdminMock(...args),
}));

function makeForm(entries: Record<string, string | undefined>): FormData {
  const fd = new FormData();
  for (const [k, v] of Object.entries(entries)) {
    if (v !== undefined) fd.append(k, v);
  }
  return fd;
}

beforeEach(() => {
  jest.clearAllMocks();
  requireSuperAdminMock.mockReset().mockResolvedValue({ userId: 'admin-self' });
  removeUserRoleMock.mockReset().mockResolvedValue({ status: 'OK', didUserHaveRole: true });
  getUsersThatHaveRoleMock
    .mockReset()
    .mockResolvedValue({ status: 'OK', users: ['admin-self', 'target-1'] });
  canRevokeSuperAdminRoleMock.mockReset().mockResolvedValue(true);
});

describe('revokeAdminAction', () => {
  it('skips when userId is missing', async () => {
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await revokeAdminAction(makeForm({}));
    expect(removeUserRoleMock).not.toHaveBeenCalled();
  });

  it('skips when userId is the caller (self-lockout guard)', async () => {
    canRevokeSuperAdminRoleMock.mockResolvedValueOnce(false);
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await revokeAdminAction(makeForm({ userId: 'admin-self' }));
    expect(removeUserRoleMock).not.toHaveBeenCalled();
  });

  it('skips when this would remove the last admin', async () => {
    canRevokeSuperAdminRoleMock.mockResolvedValueOnce(false);
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await revokeAdminAction(makeForm({ userId: 'target-1' }));
    expect(removeUserRoleMock).not.toHaveBeenCalled();
  });

  it('skips bootstrap admins whose access is configuration-owned', async () => {
    canRevokeSuperAdminRoleMock.mockResolvedValueOnce(false);
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await revokeAdminAction(makeForm({ userId: 'bootstrap-1' }));
    expect(removeUserRoleMock).not.toHaveBeenCalled();
  });

  it('skips when getUsersThatHaveRole returns UNKNOWN_ROLE_ERROR', async () => {
    canRevokeSuperAdminRoleMock.mockResolvedValueOnce(false);
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await revokeAdminAction(makeForm({ userId: 'target-1' }));
    expect(removeUserRoleMock).not.toHaveBeenCalled();
  });

  it('skips when no current role holder is a protected bootstrap admin', async () => {
    canRevokeSuperAdminRoleMock.mockResolvedValue(false);
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await revokeAdminAction(makeForm({ userId: 'target-1' }));
    expect(removeUserRoleMock).not.toHaveBeenCalled();
  });

  it('preserves a bootstrap role holder across opposing concurrent revocations', async () => {
    requireSuperAdminMock
      .mockResolvedValueOnce({ userId: 'admin-a' })
      .mockResolvedValueOnce({ userId: 'admin-b' });

    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await Promise.all([
      revokeAdminAction(makeForm({ userId: 'admin-b' })),
      revokeAdminAction(makeForm({ userId: 'admin-a' })),
    ]);

    expect(removeUserRoleMock).toHaveBeenCalledTimes(2);
    expect(removeUserRoleMock).toHaveBeenCalledWith('public', 'admin-a', 'superadmin');
    expect(removeUserRoleMock).toHaveBeenCalledWith('public', 'admin-b', 'superadmin');
    expect(canRevokeSuperAdminRoleMock).toHaveBeenCalledWith('admin-a', 'admin-b');
    expect(canRevokeSuperAdminRoleMock).toHaveBeenCalledWith('admin-b', 'admin-a');
  });

  it('removes the role and revalidates /admins and /users/[id]', async () => {
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    const { revalidatePath } = jest.requireMock('next/cache') as { revalidatePath: jest.Mock };
    const { recordAuditEvent } = jest.requireMock('@/app/features/audit/store') as {
      recordAuditEvent: jest.Mock;
    };
    await revokeAdminAction(makeForm({ userId: 'target-1' }));
    expect(removeUserRoleMock).toHaveBeenCalledWith('public', 'target-1', 'superadmin');
    expect(recordAuditEvent).toHaveBeenCalledWith({
      action: 'role.revoke',
      actorId: 'admin-self',
      targetType: 'user',
      targetId: 'target-1',
    });
    expect(revalidatePath).toHaveBeenCalledWith('/admins');
    expect(revalidatePath).toHaveBeenCalledWith('/users/target-1');
  });

  it.each([{ status: 'OK', didUserHaveRole: false }, { status: 'UNKNOWN_ROLE_ERROR' }])(
    'does not audit a no-op result and refreshes both stale pages',
    async (result) => {
      removeUserRoleMock.mockResolvedValueOnce(result);
      const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
      const { revalidatePath } = jest.requireMock('next/cache') as { revalidatePath: jest.Mock };
      const { recordAuditEvent } = jest.requireMock('@/app/features/audit/store') as {
        recordAuditEvent: jest.Mock;
      };

      await revokeAdminAction(makeForm({ userId: 'target-1' }));

      expect(recordAuditEvent).not.toHaveBeenCalled();
      expect(revalidatePath).toHaveBeenCalledWith('/admins');
      expect(revalidatePath).toHaveBeenCalledWith('/users/target-1');
    }
  );

  it('reads the removal result once and refreshes the list before the user', async () => {
    const status = jest.fn().mockReturnValueOnce('OK');
    removeUserRoleMock.mockResolvedValueOnce({
      get status() {
        return status();
      },
      didUserHaveRole: true,
    });
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    const { revalidatePath } = jest.requireMock('next/cache') as { revalidatePath: jest.Mock };
    const { recordAuditEvent } = jest.requireMock('@/app/features/audit/store') as {
      recordAuditEvent: jest.Mock;
    };

    await revokeAdminAction(makeForm({ userId: 'target-1' }));

    expect(status).toHaveBeenCalledTimes(1);
    expect(recordAuditEvent).toHaveBeenCalledTimes(1);
    expect(recordAuditEvent.mock.invocationCallOrder[0]).toBeLessThan(
      revalidatePath.mock.invocationCallOrder[0]
    );
    expect(revalidatePath.mock.calls).toEqual([['/admins'], ['/users/target-1']]);
  });

  it('leaves both views untouched if recording the removal fails', async () => {
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    const { revalidatePath } = jest.requireMock('next/cache') as { revalidatePath: jest.Mock };
    const { recordAuditEvent } = jest.requireMock('@/app/features/audit/store') as {
      recordAuditEvent: jest.Mock;
    };
    recordAuditEvent.mockRejectedValueOnce(new Error('Could not record change'));
    await expect(revokeAdminAction(makeForm({ userId: 'target-1' }))).rejects.toThrow(
      'Could not record change'
    );
    expect(revalidatePath).not.toHaveBeenCalled();
  });

  it('throws when the caller is not a super admin', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    const { revokeAdminAction } = await import('@/app/(routes)/(dashboard)/admins/actions');
    await expect(revokeAdminAction(makeForm({ userId: 'target-1' }))).rejects.toThrow(
      'NEXT_REDIRECT'
    );
    expect(removeUserRoleMock).not.toHaveBeenCalled();
  });
});
