import { render, screen, within } from '@testing-library/react';
import { IoKeyOutline, IoLogoGoogle, IoMailOutline, IoPhonePortraitOutline } from 'react-icons/io5';

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: (...a: unknown[]) => requireSuperAdminMock(...a),
}));

const getUserCountMock = jest.fn();
const getUsersNewestFirstMock = jest.fn();
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: {
    getUserCount: (...a: unknown[]) => getUserCountMock(...a),
    getUsersNewestFirst: (...a: unknown[]) => getUsersNewestFirstMock(...a),
  },
}));

jest.mock('@/app/features/analytics', () => ({
  getMFAStats: jest.fn(async () => ({ mfaEnabled: 0, total: 0, adoptionPct: 0 })),
}));

import AnalyticsPage from '@/app/(routes)/(dashboard)/analytics/page';

function makeUser(recipeId: string) {
  return { id: recipeId, timeJoined: Date.now(), loginMethods: [{ recipeId, verified: true }] };
}

describe('AnalyticsPage sign-in methods', () => {
  beforeEach(() => jest.clearAllMocks());

  it('shows an empty methods panel without inventing a peak day', async () => {
    getUserCountMock.mockResolvedValue(0);
    getUsersNewestFirstMock.mockResolvedValue({ users: [] });
    render(await AnalyticsPage());

    expect(screen.getByText('No users yet.')).toBeInTheDocument();
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
    expect(screen.queryByText('Peak day')).not.toBeInTheDocument();
    expect(screen.queryByText(/Based on the/)).not.toBeInTheDocument();
  });

  it('identifies every metric limited to the newest 500 accounts', async () => {
    const users = Array.from({ length: 500 }, (_, i) => ({
      ...makeUser('emailpassword'),
      id: String(i),
    }));
    getUserCountMock.mockResolvedValue(725);
    getUsersNewestFirstMock.mockResolvedValue({ users });
    render(await AnalyticsPage());

    expect(screen.getByText('725')).toBeInTheDocument();
    expect(screen.getAllByText('Based on the 500 newest users')).toHaveLength(4);
    expect(screen.getByText('500 of 500 email accounts')).toBeInTheDocument();
  });

  it('counts each method once per user and preserves first appearance on ties', async () => {
    const users = [
      {
        ...makeUser('thirdparty'),
        loginMethods: [
          { recipeId: 'thirdparty', verified: true },
          { recipeId: 'thirdparty', verified: false },
          { recipeId: 'emailpassword', verified: true },
        ],
      },
      makeUser('passwordless'),
      makeUser('emailpassword'),
    ];
    getUserCountMock.mockResolvedValue(20);
    getUsersNewestFirstMock.mockResolvedValue({ users });
    render(await AnalyticsPage());

    const rows = screen.getAllByRole('row').map((row) =>
      within(row)
        .getAllByRole('cell')
        .map((cell) => cell.textContent)
    );
    expect(rows).toEqual([
      ['Email and password', '2', '67%'],
      ['Social sign-in', '1', '33%'],
      ['One-time code', '1', '33%'],
    ]);
  });

  it('renders a known recipe with its mapped icon', async () => {
    getUserCountMock.mockResolvedValue(1);
    getUsersNewestFirstMock.mockResolvedValue({ users: [makeUser('emailpassword')] });

    render(await AnalyticsPage());

    // The recipe id is what the core returns and what the icon map is keyed
    // on; the operator sees the words. Asserting both directions keeps the
    // mapping from being undone without this test noticing.
    const row = screen.getByText('Email and password').closest('tr');
    expect(row?.querySelector('svg')).toBeInTheDocument();
    expect(screen.queryByText('emailpassword')).not.toBeInTheDocument();
  });

  it('keeps the distinct icons for all three known methods', async () => {
    const methods = [
      ['emailpassword', 'Email and password', IoMailOutline],
      ['thirdparty', 'Social sign-in', IoLogoGoogle],
      ['passwordless', 'One-time code', IoPhonePortraitOutline],
    ] as const;
    getUserCountMock.mockResolvedValue(methods.length);
    getUsersNewestFirstMock.mockResolvedValue({ users: methods.map(([id]) => makeUser(id)) });
    render(await AnalyticsPage());

    for (const [, label, Icon] of methods) {
      const expected = render(<Icon />).container.firstElementChild;
      const actual = screen.getByText(label).closest('tr')?.querySelector('svg');
      expect(actual?.isEqualNode(expected)).toBe(true);
    }
  });

  it('keeps unfamiliar method names visible beside the neutral key', async () => {
    const names = Object.getOwnPropertyNames(Object.prototype);
    getUserCountMock.mockResolvedValue(names.length);
    getUsersNewestFirstMock.mockResolvedValue({ users: names.map(makeUser) });
    render(await AnalyticsPage());

    const expected = render(<IoKeyOutline />).container.firstElementChild;
    for (const name of names) {
      const icon = screen.getByText(name).closest('tr')?.querySelector('svg');
      expect(icon?.isEqualNode(expected)).toBe(true);
    }
  });

  it('falls back to a neutral icon for a sign-in method with no mapped entry', async () => {
    getUserCountMock.mockResolvedValue(1);
    getUsersNewestFirstMock.mockResolvedValue({ users: [makeUser('webauthn')] });

    render(await AnalyticsPage());

    const row = screen.getByText('webauthn').closest('tr');
    expect(row?.querySelector('svg')).toBeInTheDocument();
  });

  /**
   * The page must authorise for itself: a `redirect()` from the shared
   * dashboard layout does not stop React rendering the page beside it, and Next
   * serialises what rendered into the body of the 3xx response. See
   * __tests__/dashboardPageGuard.test.ts.
   */
  it('reads no data when the guard rejects the caller', async () => {
    const redirected = Symbol('redirected');
    requireSuperAdminMock.mockRejectedValueOnce(redirected);

    await expect(AnalyticsPage()).rejects.toBe(redirected);
    expect(requireSuperAdminMock).toHaveBeenCalledWith('page');
    expect(getUserCountMock).not.toHaveBeenCalled();
    expect(getUsersNewestFirstMock).not.toHaveBeenCalled();
  });
});
