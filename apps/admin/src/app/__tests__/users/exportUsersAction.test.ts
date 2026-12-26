jest.mock('next/cache', () => ({ revalidatePath: jest.fn() }));
jest.mock('next/navigation', () => ({ redirect: jest.fn() }));

const getUsersNewestFirstMock = jest.fn();
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: {
    getUser: jest.fn(),
    deleteUser: jest.fn(),
    getUsersNewestFirst: (...a: unknown[]) => getUsersNewestFirstMock(...a),
  },
}));

jest.mock('@/app/features/audit/store', () => ({ recordAuditEvent: jest.fn() }));
jest.mock('@/app/features/users/bootstrap', () => ({
  isBootstrapAdmin: jest.fn().mockResolvedValue(false),
}));

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (...a: unknown[]) => requireSuperAdminMock(...a),
}));

import { exportUsersAction } from '@/app/(routes)/(dashboard)/users/actions';

function user(over: Record<string, unknown> = {}) {
  return {
    id: 'u-1',
    emails: ['a@x.com'],
    loginMethods: [{ recipeId: 'emailpassword' }],
    tenantIds: ['public'],
    timeJoined: Date.UTC(2026, 0, 2),
    ...over,
  };
}

beforeEach(() => {
  requireSuperAdminMock.mockReset().mockResolvedValue({ userId: 'admin-1' });
  getUsersNewestFirstMock.mockReset();
});

describe('exportUsersAction', () => {
  it('paginates through every page and returns a CSV of all users', async () => {
    getUsersNewestFirstMock
      .mockResolvedValueOnce({ users: [user()], nextPaginationToken: 'tok' })
      .mockResolvedValueOnce({
        users: [user({ id: 'u-2', emails: ['b@x.com'] })],
        nextPaginationToken: undefined,
      });

    const csv = await exportUsersAction();

    expect(getUsersNewestFirstMock).toHaveBeenCalledTimes(2);
    expect(getUsersNewestFirstMock.mock.calls[1][0]).toMatchObject({ paginationToken: 'tok' });
    const lines = csv.split('\n');
    expect(lines[0]).toBe('Email,Login methods,Tenants,Joined,User ID');
    expect(lines).toHaveLength(3);
    expect(csv).toContain('a@x.com');
    expect(csv).toContain('b@x.com');
  });

  it('falls back to empty email/default tenant', async () => {
    getUsersNewestFirstMock.mockResolvedValueOnce({
      users: [user({ emails: [], tenantIds: [] })],
      nextPaginationToken: undefined,
    });
    const csv = await exportUsersAction();
    expect(csv.split('\n')[1]).toBe(',emailpassword,public,2026-01-02T00:00:00.000Z,u-1');
  });

  it('uses the first email and keeps tenant order and the first occurrence of each method', async () => {
    getUsersNewestFirstMock.mockResolvedValueOnce({
      users: [
        user({
          emails: ['a,b@example.test', 'other@example.test'],
          loginMethods: [
            { recipeId: 'thirdparty' },
            { recipeId: 'thirdparty' },
            { recipeId: 'emailpassword' },
          ],
          tenantIds: ['β', 'β', 'alpha'],
          id: '=1+2',
        }),
        user({ emails: [null], loginMethods: [], tenantIds: [''] }),
      ],
      nextPaginationToken: '',
    });

    expect(await exportUsersAction()).toBe(
      [
        'Email,Login methods,Tenants,Joined,User ID',
        '"a,b@example.test",thirdparty; emailpassword,β; β; alpha,2026-01-02T00:00:00.000Z,\'=1+2',
        ',,public,2026-01-02T00:00:00.000Z,u-1',
      ].join('\n')
    );
    expect(getUsersNewestFirstMock).toHaveBeenCalledTimes(1);
    expect(getUsersNewestFirstMock.mock.calls[0][0]).toStrictEqual({
      tenantId: 'public',
      limit: 250,
      paginationToken: undefined,
    });
  });

  it('returns the last allowed page when no more users remain', async () => {
    let pages = 0;
    getUsersNewestFirstMock.mockImplementation(async ({ paginationToken }) => {
      expect(paginationToken).toBe(pages ? String(pages) : undefined);
      pages += 1;
      return pages === 200
        ? { users: [user({ id: 'last' })] }
        : { users: [], nextPaginationToken: String(pages) };
    });

    expect(await exportUsersAction()).toMatch(/,last$/);
    expect(pages).toBe(200);
  });

  it('stops at a rejected timestamp without reading the id or requesting another page', async () => {
    const readId = jest.fn();
    const invalid = Object.defineProperty(user({ timeJoined: NaN }), 'id', { get: readId });
    getUsersNewestFirstMock.mockResolvedValueOnce({
      users: [user(), invalid],
      nextPaginationToken: 'more',
    });

    await expect(exportUsersAction()).rejects.toThrow(RangeError);
    expect(readId).not.toHaveBeenCalled();
    expect(getUsersNewestFirstMock).toHaveBeenCalledTimes(1);
  });

  it('refuses to return a partial CSV when the pagination safety limit is reached', async () => {
    getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: 'more' });

    await expect(exportUsersAction()).rejects.toThrow(
      'User export exceeded its pagination safety limit'
    );
    expect(getUsersNewestFirstMock).toHaveBeenCalledTimes(200);
  });

  it('does nothing when the caller is not a super admin', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    await expect(exportUsersAction()).rejects.toThrow('NEXT_REDIRECT');
    expect(getUsersNewestFirstMock).not.toHaveBeenCalled();
  });
});
