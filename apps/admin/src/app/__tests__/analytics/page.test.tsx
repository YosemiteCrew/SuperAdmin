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

  it('keeps daily bar widths, counts and plural peak text aligned with the two-week window', async () => {
    const noon = new Date(2026, 1, 7, 12);
    jest.useFakeTimers().setSystemTime(noon);
    try {
      const users = [0, 1, 1, 1, 2, 2].map((days, index) => ({
        ...makeUser('emailpassword'),
        id: String(index),
        timeJoined: noon.getTime() - days * 86400000,
      }));
      getUserCountMock.mockResolvedValue(users.length);
      getUsersNewestFirstMock.mockResolvedValue({ users });
      render(await AnalyticsPage());
      const list = screen.getByRole('list');
      expect(list.parentElement).toContainElement(
        screen.getByRole('heading', { name: 'Signups · last 14 days', level: 2 })
      );
      const bars = within(list).getAllByRole('listitem');
      expect(bars).toHaveLength(14);
      expect(
        bars
          .slice(-4)
          .map((item) => [
            item.firstElementChild?.textContent,
            item.querySelector<HTMLElement>('[style]')?.style.width,
            item.lastElementChild?.textContent,
          ])
      ).toEqual([
        ['Feb 4', '0%', '0'],
        ['Feb 5', '66.66666666666666%', '2'],
        ['Feb 6', '100%', '3'],
        ['Feb 7', '33.33333333333333%', '1'],
      ]);
      const peak = screen.getByRole('heading', { name: 'Peak day', level: 2 });
      expect(peak.querySelector('svg')).toHaveAttribute('aria-hidden', 'true');
      expect(peak.nextElementSibling).toHaveTextContent(
        'Feb 6: 3 signups, the busiest of the last 14 days.'
      );
      expect(peak.nextElementSibling?.querySelector('em')).toHaveTextContent(/^3 signups$/);
    } finally {
      jest.useRealTimers();
    }
  });

  it('preserves distinct unfamiliar method names, the scroll area and a singular peak', async () => {
    const names = ['solo\uD800', 'solo\uD801', 'thumbs 👍'];
    getUserCountMock.mockResolvedValue(1);
    getUsersNewestFirstMock.mockResolvedValue({
      users: [
        {
          ...makeUser(names[0]),
          loginMethods: names.map((recipeId) => ({ recipeId, verified: false })),
        },
      ],
    });
    render(await AnalyticsPage());
    const table = screen.getByRole('table');
    expect(table.parentElement).toHaveClass('overflow-x-auto');
    expect(table).toHaveClass('min-w-[360px]');
    const rows = within(table).getAllByRole('row');
    expect(rows).toHaveLength(3);
    for (const [index, row] of rows.entries()) {
      const cells = within(row).getAllByRole('cell');
      expect(cells[0].textContent).toBe(names[index]);
      expect(cells[0].querySelector('svg')?.parentElement).toHaveAttribute('aria-hidden', 'true');
      expect(cells[1].textContent).toBe('1');
      expect(cells[2].textContent).toBe('100%');
    }
    const peak = screen.getByRole('heading', { name: 'Peak day' });
    expect(peak.nextElementSibling?.querySelector('em')).toHaveTextContent(/^1 signup$/);
  });

  it('keeps each ratio next to its own sample and below the signup windows', async () => {
    const { getMFAStats } = await import('@/app/features/analytics');
    jest.mocked(getMFAStats).mockResolvedValueOnce({ mfaEnabled: 3, total: 4, adoptionPct: 75 });
    getUserCountMock.mockResolvedValue(704);
    getUsersNewestFirstMock.mockResolvedValue({
      users: Array.from({ length: 500 }, (_, index) => ({
        ...makeUser('emailpassword'),
        id: String(index),
        timeJoined: Date.now() - (index === 0 ? 0 : 12 * 86400000),
      })),
    });
    render(await AnalyticsPage());
    const heading = screen.getByRole('heading', { name: 'Analytics', level: 1 });
    const totals = heading.closest('header')!.nextElementSibling!;
    expect(totals).toHaveClass('sm:grid-cols-3');
    expect(totals.children[1]).toHaveTextContent(
      'New in last 7 days1Based on the 500 newest users'
    );
    expect(totals.children[2]).toHaveTextContent(
      'New in last 30 days500Based on the 500 newest users'
    );
    const rates = totals.nextElementSibling!;
    expect(rates).toHaveClass('sm:grid-cols-2');
    expect(rates.firstElementChild).toHaveTextContent(
      'Email verification rate100%500 of 500 email accountsBased on the 500 newest users'
    );
    expect(rates.lastElementChild).toHaveTextContent(
      'MFA adoption rate75%3 of 4 sampled usersSample of 4 users, refreshed every 5 min'
    );
    expect(rates.lastElementChild).toHaveClass('gap-[7px]', 'py-[18px]');
    expect(screen.getByText('75%')).toHaveClass('text-[30px]');
    expect(screen.getByText('3 of 4 sampled users')).toHaveClass('text-[12.5px]', 'font-semibold');
    expect(screen.getByText('Sample of 4 users, refreshed every 5 min')).toHaveClass(
      'text-[11.5px]'
    );
    expect(rates.nextElementSibling).toContainElement(screen.getByRole('table'));
  });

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
