import { render, screen, within } from '@testing-library/react';
import type { SessionInformation } from 'supertokens-node/recipe/session/types';

import { SessionsSection } from '@/app/(routes)/(dashboard)/users/[id]/SessionsSection';

jest.mock('@/app/(routes)/(dashboard)/users/[id]/actions', () => ({
  revokeAllSessionsAction: jest.fn(),
  revokeSessionAction: jest.fn(),
}));

const NOW = 1_750_000_000_000;
let nowSpy: jest.SpyInstance;

beforeEach(() => {
  nowSpy = jest.spyOn(Date, 'now').mockReturnValue(NOW);
});
afterEach(() => {
  nowSpy.mockRestore();
});

function makeSession(handle: string, expiry: number): SessionInformation {
  return {
    sessionHandle: handle,
    userId: 'u-1',
    tenantId: 'public',
    timeCreated: NOW - 60_000,
    expiry,
    sessionDataInDatabase: {},
    customClaimsInAccessTokenPayload: {},
    recipeUserId: { getAsString: () => 'u-1' },
  } as unknown as SessionInformation;
}

describe('SessionsSection', () => {
  it('shows the empty state and no "Revoke all" when there are no sessions', () => {
    render(<SessionsSection sessions={[]} userId="u-1" />);
    expect(screen.getByText('Active sessions (0)')).toBeInTheDocument();
    expect(screen.getByText('No active sessions.')).toBeInTheDocument();
    expect(screen.queryByRole('button', { name: /Revoke all/i })).not.toBeInTheDocument();
  });

  it('shows each creation time separately from the remaining lifetime', () => {
    const sessions = [
      {
        ...makeSession('morning', NOW + 59_999),
        timeCreated: new Date(2024, 1, 29, 0, 4, 53).getTime(),
      },
      {
        ...makeSession('afternoon', NOW + 60_000),
        timeCreated: new Date(2024, 1, 29, 17, 3, 44).getTime(),
      },
    ];

    render(<SessionsSection sessions={sessions} userId="u-1" />);
    const rows = screen.getAllByRole('row').slice(1);
    const dates = rows.map((row) =>
      within(row)
        .getAllByRole('cell')
        .slice(2, 4)
        .map((cell) => cell.textContent)
    );
    expect(dates).toEqual([
      ['Feb 29, 2024, 12:04 AM', '0 min'],
      ['Feb 29, 2024, 5:03 PM', '1 min'],
    ]);
  });

  it('renders a row per session with relative expiry labels and revoke controls', () => {
    const sessions = [
      makeSession('expired-handle-aaaaaaaaaa', NOW - 1000), // expired
      makeSession('soon-handle-bbbbbbbbbbbb', NOW + 30 * 60 * 1000), // minutes
      makeSession('hours-handle-cccccccccc', NOW + 5 * 60 * 60 * 1000), // hours
      makeSession('days-handle-dddddddddddd', NOW + 5 * 24 * 60 * 60 * 1000), // days
    ];
    render(<SessionsSection sessions={sessions} userId="u-1" />);

    expect(screen.getByText('Active sessions (4)')).toBeInTheDocument();
    expect(screen.getByRole('button', { name: /Revoke all/i })).toBeInTheDocument();
    expect(screen.getAllByRole('button', { name: /^Revoke$/i })).toHaveLength(4);
    expect(screen.getByText('expired')).toBeInTheDocument();
    expect(screen.getByText('30 min')).toBeInTheDocument();
    expect(screen.getByText('5 hr')).toBeInTheDocument();
    expect(screen.getByText('5 days')).toBeInTheDocument();
    // handle is truncated to 16 chars + ellipsis
    expect(screen.getByText('expired-handle-a…')).toBeInTheDocument();
  });

  it('hides "Revoke all" when showRevokeAll is false (still allows per-session revoke)', () => {
    const sessions = [makeSession('only-handle-eeeeeeeeee', NOW + 60 * 60 * 1000)];
    render(<SessionsSection sessions={sessions} userId="u-1" showRevokeAll={false} />);
    expect(screen.queryByRole('button', { name: /Revoke all/i })).not.toBeInTheDocument();
    expect(screen.getByRole('button', { name: /^Revoke$/i })).toBeInTheDocument();
  });

  it('distinguishes rows with the same visible handle when submitting a single revoke', () => {
    const handles = ['shared-prefix-01-first', 'shared-prefix-01-second'];
    const sessions = handles.map((handle) => makeSession(handle, NOW + 60_000));
    render(<SessionsSection sessions={sessions} userId="u-1" />);

    expect(screen.getAllByText('shared-prefix-01…')).toHaveLength(2);
    for (const handle of handles) {
      const row = screen.getByTitle(handle).closest('tr');
      if (!row) throw new Error('Missing session row');
      const revoke = within(row).getByRole('button', { name: 'Revoke' });
      expect(revoke.closest('form')).toHaveFormValues({ sessionHandle: handle });
    }
    expect(screen.getByRole('button', { name: 'Revoke all' }).closest('form')).toHaveFormValues({
      userId: 'u-1',
    });
  });

  it('uses the time each row is read when a session crosses an expiry boundary', () => {
    const twoDays = 48 * 60 * 60 * 1000;
    const sessions = [twoDays, twoDays, 2].map((remaining, index) => ({
      ...makeSession(`handle-${index}`, NOW + remaining),
      get expiry() {
        nowSpy.mockReturnValue(NOW + index);
        return NOW + remaining;
      },
    }));

    render(<SessionsSection sessions={sessions} userId="u-1" />);
    const rows = screen.getAllByRole('row').slice(1);
    expect(rows.map((row) => within(row).getAllByRole('cell')[3].textContent)).toEqual([
      '2 days',
      '47 hr',
      'expired',
    ]);
  });
});
