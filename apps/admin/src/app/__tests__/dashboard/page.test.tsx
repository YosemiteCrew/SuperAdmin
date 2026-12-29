import { render, screen, within } from '@testing-library/react';

jest.mock('server-only', () => ({}));

const getUserCountMock = jest.fn();
const getUsersNewestFirstMock = jest.fn();
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: {
    getUserCount: (...args: unknown[]) => getUserCountMock(...args),
    getUsersNewestFirst: (...args: unknown[]) => getUsersNewestFirstMock(...args),
  },
}));

const loadOrganizationsMock = jest.fn();
jest.mock('@/app/features/organizations/load', () => ({
  loadOrganizations: (...args: unknown[]) => loadOrganizationsMock(...args),
}));

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: (...args: unknown[]) => requireSuperAdminMock(...args),
}));
jest.mock('@/app/features/audit/store', () => ({ getRecentAuditEvents: jest.fn(async () => []) }));
jest.mock('@/app/features/audit/AuditTimeline', () => ({
  AuditTimeline: () => <div data-testid="audit-timeline" />,
}));

function business(id: string, isVerified: boolean, isActive = true) {
  return {
    id,
    name: id,
    type: 'HOSPITAL',
    isVerified,
    isActive,
    memberCount: 1,
    createdAt: '2026-09-01T00:00:00.000Z',
  };
}

beforeEach(() => {
  jest.clearAllMocks();
  getUserCountMock.mockResolvedValue(42);
  getUsersNewestFirstMock.mockResolvedValue({ users: [], nextPaginationToken: undefined });
  loadOrganizationsMock.mockResolvedValue({
    organizations: [
      business('waiting-1', false),
      business('waiting-2', false),
      business('verified', true),
      business('suspended', false, false),
    ],
    loadError: false,
  });
});

describe('DashboardPage', () => {
  it('keeps the first five identities, dates and links in the recent table', async () => {
    const { default: Dashboard } = await import('@/app/(routes)/(dashboard)/dashboard/page');
    const users = ['a', 'b', 'c', 'd', 'e', 'f'].map((id, index) => ({
      id,
      emails: [id + '.user@example.invalid'],
      loginMethods: [{ recipeId: 'thirdparty' }],
      tenantIds: ['public'],
      timeJoined: 1700000000000 - index * 86400000,
    }));
    getUsersNewestFirstMock.mockResolvedValue({ users });
    render(await Dashboard());
    const table = screen.getByRole('table');
    expect(table.parentElement).toHaveClass('overflow-x-auto');
    expect(table).toHaveClass('min-w-[560px]');
    expect(screen.getAllByRole('columnheader').map((el) => el.textContent)).toEqual([
      'Email',
      'Login method',
      'Joined',
    ]);
    const rows = screen.getAllByRole('row').slice(1);
    expect(rows).toHaveLength(5);
    for (const [index, row] of rows.entries()) {
      const user = users[index];
      const cells = within(row).getAllByRole('cell');
      const badge = within(cells[0]).getByText(user.id.toUpperCase() + 'U');
      expect(badge).toHaveAttribute('aria-hidden', 'true');
      const shade = ['violet', 'amber', 'green'][index % 3];
      expect(badge.style.background).toBe('var(--avatar-' + shade + '-bg)');
      expect(badge.style.color).toBe('var(--avatar-' + shade + '-ink)');
      expect(within(cells[0]).getByRole('link', { name: user.emails[0] })).toHaveAttribute(
        'href',
        '/users/' + user.id
      );
      expect(cells[1]).toHaveTextContent('Social sign-in');
      const date = new Date(user.timeJoined).toLocaleDateString('en-US', {
        year: 'numeric',
        month: 'short',
        day: 'numeric',
      });
      expect(within(cells[2]).getByTitle(date)).toHaveTextContent(date);
    }
    expect(screen.getByRole('link', { name: 'View all →' })).toHaveAttribute('href', '/users');
    expect(screen.getByRole('link', { name: 'Audit log →' })).toHaveAttribute('href', '/audit');
  });
  it('keeps the audit panel available on an empty dashboard', async () => {
    const { default: Dashboard } = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await Dashboard());
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
    expect(screen.getByText('No signups yet.')).toBeInTheDocument();
    expect(
      screen.getByRole('heading', { name: 'Recent admin activity', level: 2 }).closest('section')
    ).toContainElement(screen.getByTestId('audit-timeline'));
  });

  it('keeps the count and queue link together ahead of the activity panels', async () => {
    const { default: Dashboard } = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await Dashboard());
    const header = screen.getByRole('heading', { name: 'Dashboard', level: 1 }).closest('header')!;
    expect(header).toHaveTextContent('Overview of activity in your Super Admin account.');
    const summary = header.nextElementSibling!;
    const link = screen.getByRole('link', { name: /Businesses awaiting approval/ });
    expect(link).toHaveAttribute('href', '/approvals');
    expect(link).toHaveClass('group');
    expect(link).toHaveTextContent('Businesses awaiting approval2Review queue →');
    expect(summary).toHaveClass('lg:grid-cols-4');
    expect(summary.lastElementChild).toBe(link);
    expect(summary.firstElementChild).toHaveTextContent('Total users42');
    expect(summary.firstElementChild).toHaveClass('gap-2', 'py-5');
    expect(screen.getByText('42')).toHaveClass('text-[32px]');
    expect(screen.getByText('Review queue →')).toHaveClass('text-xs');
    expect(summary.nextElementSibling).toContainElement(screen.getByTestId('audit-timeline'));
  });

  it('counts the businesses waiting for approval on the production backend', async () => {
    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await mod.default());

    expect(loadOrganizationsMock).toHaveBeenCalledWith(false, 'production');
    expect(screen.getByText('Businesses awaiting approval')).toBeInTheDocument();
    expect(screen.getByText('2')).toBeInTheDocument();
    expect(screen.getByText('Review queue →')).toBeInTheDocument();
  });

  it('keeps a signup without an email reachable when the timestamp is zero', async () => {
    getUsersNewestFirstMock.mockResolvedValue({
      users: [{ id: 'early', emails: [], loginMethods: [], tenantIds: [], timeJoined: 0 }],
    });

    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await mod.default());

    expect(screen.getByRole('link', { name: '—' })).toHaveAttribute('href', '/users/early');
    expect(screen.getAllByText('—')).toHaveLength(2);
  });

  it('keeps the first occurrence of each sign-in method in recent signups', async () => {
    getUsersNewestFirstMock.mockResolvedValue({
      users: [
        {
          id: 'u-1',
          emails: ['user@example.com'],
          loginMethods: ['thirdparty', 'webauthn', 'thirdparty'].map((recipeId) => ({ recipeId })),
          tenantIds: ['public'],
          timeJoined: 1_700_000_000_000,
        },
      ],
      nextPaginationToken: undefined,
    });

    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await mod.default());

    expect(screen.getByText('Social sign-in, webauthn')).toBeInTheDocument();
  });

  it('names sign-in methods in words and prints an old signup date once per place', async () => {
    const timeJoined = 1_700_000_000_000;
    getUsersNewestFirstMock.mockResolvedValue({
      users: [
        {
          id: 'u-1',
          emails: ['user@example.com'],
          loginMethods: [{ recipeId: 'emailpassword' }],
          tenantIds: ['public'],
          timeJoined,
        },
      ],
      nextPaginationToken: undefined,
    });
    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await mod.default());

    expect(screen.getByText('Email and password')).toBeInTheDocument();
    expect(screen.queryByText('emailpassword')).not.toBeInTheDocument();
    const date = new Date(timeJoined).toLocaleDateString('en-US', {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    });
    // Once as the stat and once in the signups table, not twice in the stat.
    expect(screen.getAllByText(date)).toHaveLength(2);
  });

  it('keeps the exact date under a recent signup', async () => {
    const timeJoined = Date.now() - 2 * 60 * 60 * 1000;
    getUsersNewestFirstMock.mockResolvedValue({
      users: [
        {
          id: 'u-1',
          emails: ['user@example.com'],
          loginMethods: [{ recipeId: 'emailpassword' }],
          tenantIds: ['public'],
          timeJoined,
        },
      ],
      nextPaginationToken: undefined,
    });
    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await mod.default());

    expect(screen.getAllByText('2 hr ago').length).toBeGreaterThan(0);
    const date = new Date(timeJoined).toLocaleDateString('en-US', {
      year: 'numeric',
      month: 'short',
      day: 'numeric',
    });
    expect(screen.getByText(date)).toBeInTheDocument();
  });

  it('reads the queue as clear when no business is waiting', async () => {
    loadOrganizationsMock.mockResolvedValue({
      organizations: [business('verified', true)],
      loadError: false,
    });
    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await mod.default());

    expect(screen.getByText('Queue is clear')).toBeInTheDocument();
  });

  it('shows no count when the platform backend cannot be reached', async () => {
    loadOrganizationsMock.mockResolvedValue({ organizations: [], loadError: true });
    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');
    render(await mod.default());

    expect(screen.getByText('Could not reach the platform backend')).toBeInTheDocument();
    expect(screen.queryByText('Queue is clear')).not.toBeInTheDocument();
  });

  /**
   * The page must authorise for itself. The dashboard layout also calls the
   * guard, but a layout `redirect()` does not stop React rendering the page
   * beside it - Next then serialises the rendered payload into the body of the
   * 3xx response, which is how an account with no super-admin role read this
   * page's data. See __tests__/dashboardPageGuard.test.ts.
   */
  it('reads no data when the guard rejects the caller', async () => {
    const redirected = Symbol('redirected');
    requireSuperAdminMock.mockRejectedValueOnce(redirected);

    const mod = await import('@/app/(routes)/(dashboard)/dashboard/page');

    await expect(mod.default()).rejects.toBe(redirected);
    expect(requireSuperAdminMock).toHaveBeenCalledWith('page');
    expect(getUserCountMock).not.toHaveBeenCalled();
    expect(getUsersNewestFirstMock).not.toHaveBeenCalled();
    expect(loadOrganizationsMock).not.toHaveBeenCalled();
  });
});
