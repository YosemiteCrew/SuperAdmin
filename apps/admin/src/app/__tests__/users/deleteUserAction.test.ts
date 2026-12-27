jest.mock('next/cache', () => ({
  revalidatePath: jest.fn(),
}));

jest.mock('next/navigation', () => ({
  redirect: jest.fn(() => {
    throw new Error('NEXT_REDIRECT');
  }),
}));

const deleteUserMock = jest.fn();
const getUserMock = jest.fn();
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: {
    deleteUser: (...args: unknown[]) => deleteUserMock(...args),
    getUser: (...args: unknown[]) => getUserMock(...args),
  },
}));

const recordAuditEventMock = jest.fn();
jest.mock('@/app/features/audit/store', () => ({
  recordAuditEvent: (...args: unknown[]) => recordAuditEventMock(...args),
}));

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (...args: unknown[]) => requireSuperAdminMock(...args),
  ensureSuperTokensInit: jest.fn(),
}));

const isBootstrapAdminMock = jest.fn();
jest.mock('@/app/features/users/bootstrap', () => ({
  isBootstrapAdmin: (...args: unknown[]) => isBootstrapAdminMock(...args),
}));

jest.mock('@/app/lib/native', () => {
  const native = jest.requireActual<typeof import('@/app/lib/native')>('@/app/lib/native');
  return {
    ...native,
    canChangeAccount: jest.fn(native.canChangeAccount),
    bulkUserNext: jest.fn(native.bulkUserNext),
  };
});

function makeForm(entries: Record<string, string | undefined>): FormData {
  const fd = new FormData();
  for (const [k, v] of Object.entries(entries)) {
    if (v !== undefined) fd.append(k, v);
  }
  return fd;
}

describe('deleteUserAction', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    deleteUserMock.mockReset();
    getUserMock.mockReset();
    getUserMock.mockResolvedValue({ emails: ['victim@x.com'] });
    recordAuditEventMock.mockReset();
    requireSuperAdminMock.mockReset();
    requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
    isBootstrapAdminMock.mockReset().mockResolvedValue(false);
  });

  it('does nothing when userId is missing', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    await deleteUserAction(makeForm({}));
    expect(deleteUserMock).not.toHaveBeenCalled();
  });

  it('refuses to delete the calling admin', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    await deleteUserAction(makeForm({ userId: 'admin-1' }));
    expect(deleteUserMock).not.toHaveBeenCalled();
  });

  it('refuses to delete a bootstrap admin', async () => {
    isBootstrapAdminMock.mockResolvedValue(true);
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    await deleteUserAction(makeForm({ userId: 'bootstrap-1' }));
    expect(deleteUserMock).not.toHaveBeenCalled();
  });

  it('does not delete or audit a user that is already absent', async () => {
    getUserMock.mockResolvedValueOnce(undefined);
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    await expect(deleteUserAction(makeForm({ userId: 'missing-user' }))).rejects.toThrow(
      'NEXT_REDIRECT'
    );
    expect(deleteUserMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });

  it('still deletes when the label lookup throws', async () => {
    getUserMock.mockRejectedValueOnce(new Error('lookup down'));
    deleteUserMock.mockResolvedValueOnce(undefined);
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    await expect(deleteUserAction(makeForm({ userId: 'user-9' }))).rejects.toThrow('NEXT_REDIRECT');
    expect(deleteUserMock).toHaveBeenCalledWith('user-9');
    expect(recordAuditEventMock).toHaveBeenCalledWith(
      expect.objectContaining({ action: 'user.delete', targetId: 'user-9', targetLabel: undefined })
    );
  });

  it('does not delete when the caller is not a super admin', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    await expect(deleteUserAction(makeForm({ userId: 'victim' }))).rejects.toThrow('NEXT_REDIRECT');
    expect(deleteUserMock).not.toHaveBeenCalled();
  });

  it('calls supertokens.deleteUser then revalidates + redirects', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const { revalidatePath } = jest.requireMock('next/cache') as {
      revalidatePath: jest.Mock;
    };
    const { redirect } = jest.requireMock('next/navigation') as {
      redirect: jest.Mock;
    };
    deleteUserMock.mockResolvedValueOnce(undefined);
    await expect(deleteUserAction(makeForm({ userId: 'user-1' }))).rejects.toThrow('NEXT_REDIRECT');
    expect(deleteUserMock).toHaveBeenCalledWith('user-1');
    expect(recordAuditEventMock).toHaveBeenCalledWith(
      expect.objectContaining({
        action: 'user.delete',
        targetId: 'user-1',
        targetLabel: 'victim@x.com',
      })
    );
    expect(revalidatePath).toHaveBeenCalledWith('/users');
    expect(redirect).toHaveBeenCalledWith('/users');
  });

  it('checks access before reading the form', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const form = makeForm({ userId: 'target' });
    const read = jest.spyOn(form, 'get');
    const failure = new Error('Access refused');
    requireSuperAdminMock.mockRejectedValueOnce(failure);
    await expect(deleteUserAction(form)).rejects.toBe(failure);
    expect(read).not.toHaveBeenCalled();
    expect(isBootstrapAdminMock).not.toHaveBeenCalled();
  });

  it('keeps the caller and blank values out of the account lookup', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    for (const userId of ['', 'admin-1']) {
      await deleteUserAction(makeForm({ userId }));
    }
    expect(isBootstrapAdminMock).not.toHaveBeenCalled();
    expect(getUserMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });

  it('requires an affirmative account decision before reading a label', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const { canChangeAccount } = await import('@/app/lib/native');
    jest.mocked(canChangeAccount).mockReturnValueOnce(false);
    await expect(deleteUserAction(makeForm({ userId: 'target' }))).resolves.toBeUndefined();
    expect(canChangeAccount).toHaveBeenCalledWith(false, false);
    expect(getUserMock).not.toHaveBeenCalled();
    expect(deleteUserMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });

  it('stops on an unrelated next step without changing the account or the list', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const { bulkUserNext } = await import('@/app/lib/native');
    const { revalidatePath } = await import('next/cache');
    jest.mocked(bulkUserNext).mockReturnValueOnce('enable');
    await expect(deleteUserAction(makeForm({ userId: 'target' }))).rejects.toThrow(
      'Unexpected account removal decision'
    );
    expect(deleteUserMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
    expect(revalidatePath).not.toHaveBeenCalled();
  });

  it('distinguishes an absent account from an unavailable label', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const { bulkUserNext } = await import('@/app/lib/native');
    const { revalidatePath } = await import('next/cache');
    getUserMock.mockResolvedValueOnce(undefined).mockRejectedValueOnce(new Error('Unavailable'));
    for (const userId of ['missing', 'unlabelled']) {
      await expect(deleteUserAction(makeForm({ userId }))).rejects.toThrow('NEXT_REDIRECT');
    }
    expect(jest.mocked(bulkUserNext).mock.calls).toEqual([
      ['lookup', false],
      ['lookup', undefined],
    ]);
    expect(deleteUserMock.mock.calls).toEqual([['unlabelled']]);
    expect(recordAuditEventMock).toHaveBeenCalledTimes(1);
    expect(revalidatePath).toHaveBeenCalledTimes(2);
  });

  it('preserves the caller and label of each overlapping request', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const reading = Promise.withResolvers<void>();
    const slow = Promise.withResolvers<{ emails: string[] }>();
    requireSuperAdminMock
      .mockResolvedValueOnce({ userId: 'first' })
      .mockResolvedValueOnce({ userId: 'second' });
    getUserMock
      .mockImplementationOnce(() => {
        reading.resolve();
        return slow.promise;
      })
      .mockResolvedValueOnce({ emails: ['b@example.test'] });
    const pending = expect(deleteUserAction(makeForm({ userId: 'a' }))).rejects.toThrow(
      'NEXT_REDIRECT'
    );
    try {
      await reading.promise;
      await expect(deleteUserAction(makeForm({ userId: 'b' }))).rejects.toThrow('NEXT_REDIRECT');
    } finally {
      slow.resolve({ emails: ['a@example.test'] });
      await pending;
    }
    expect(deleteUserMock.mock.calls).toEqual([['b'], ['a']]);
    expect(recordAuditEventMock.mock.calls).toEqual([
      [
        {
          action: 'user.delete',
          actorId: 'second',
          targetType: 'user',
          targetId: 'b',
          targetLabel: 'b@example.test',
        },
      ],
      [
        {
          action: 'user.delete',
          actorId: 'first',
          targetType: 'user',
          targetId: 'a',
          targetLabel: 'a@example.test',
        },
      ],
    ]);
  });

  it('leaves the list untouched when the account operation fails', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const { revalidatePath } = await import('next/cache');
    const failure = new Error('Unavailable');
    deleteUserMock.mockRejectedValueOnce(failure);
    await expect(deleteUserAction(makeForm({ userId: 'target' }))).rejects.toBe(failure);
    expect(recordAuditEventMock).not.toHaveBeenCalled();
    expect(revalidatePath).not.toHaveBeenCalled();
  });

  it('waits for the audit write before refreshing the list', async () => {
    const { deleteUserAction } = await import('@/app/(routes)/(dashboard)/users/actions');
    const { revalidatePath } = await import('next/cache');
    const failure = new Error('Write failed');
    recordAuditEventMock.mockRejectedValueOnce(failure);
    await expect(deleteUserAction(makeForm({ userId: 'target' }))).rejects.toBe(failure);
    expect(deleteUserMock).toHaveBeenCalledTimes(1);
    expect(revalidatePath).not.toHaveBeenCalled();
  });
});
