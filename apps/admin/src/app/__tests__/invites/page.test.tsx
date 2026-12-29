import { render, screen, within } from '@testing-library/react';

import InvitesPage from '@/app/(routes)/(dashboard)/invites/page';

const requireAdmin = jest.fn();
const readMarker = jest.fn();
const listRows = jest.fn();
const revoke = jest.fn();

jest.mock('server-only', () => ({}));
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: (kind: string) => requireAdmin(kind),
}));
jest.mock('@superadmin/database', () => ({
  prisma: {
    inviteImport: { findUnique: () => readMarker() },
    invite: { findMany: (query: unknown) => listRows(query) },
  },
}));
jest.mock('supertokens-node/recipe/usermetadata', () => ({}));
jest.mock('@/app/(routes)/(dashboard)/invites/actions', () => ({
  createInviteAction: jest.fn(),
  revokeInviteAction: () => revoke(),
}));

const now = Date.UTC(2026, 5, 1, 12, 30);

function row(id: string) {
  return {
    id,
    token: `opaque-${id}`,
    email: `${id}@example.test`,
    createdBy: 'creator',
    createdByEmail: 'creator@example.test',
    createdAt: new Date(now - 1),
    expiresAt: new Date(now),
    usedAt: null,
    usedBy: null,
    usedByEmail: null,
    revokedAt: null,
    revokedBy: null,
  };
}

describe('InvitesPage', () => {
  beforeEach(() => {
    jest.spyOn(Date, 'now').mockReturnValue(now);
    requireAdmin.mockReset().mockResolvedValue({});
    readMarker.mockReset().mockResolvedValue({ id: 'invites' });
    listRows.mockReset().mockResolvedValue([]);
    revoke.mockReset();
  });

  afterEach(() => {
    jest.restoreAllMocks();
  });

  it('does not read invitations or the import marker on denial', async () => {
    requireAdmin.mockRejectedValueOnce(new Error('denied'));

    await expect(InvitesPage()).rejects.toThrow('denied');
    expect(requireAdmin).toHaveBeenCalledWith('page');
    expect(readMarker).not.toHaveBeenCalled();
    expect(listRows).not.toHaveBeenCalled();
  });

  it('shows the lifetime and retained count even before the first invitation', async () => {
    render(await InvitesPage());

    expect(screen.getByText('No invites yet.')).toBeInTheDocument();
    expect(screen.queryByRole('table')).not.toBeInTheDocument();
    expect(screen.getByText(/The link expires in 24 hours\./)).toBeInTheDocument();
    expect(screen.getByText(/The 50 most-recent invites are kept\./)).toBeInTheDocument();
    expect(listRows).toHaveBeenCalledTimes(1);
    expect(listRows).toHaveBeenCalledWith({
      orderBy: [{ createdAt: 'desc' }, { id: 'desc' }],
      take: 50,
    });
  });

  it('keeps only the invitation at the expiry boundary actionable', async () => {
    listRows.mockResolvedValue([
      row('current'),
      { ...row('past'), expiresAt: new Date(now - 1) },
      {
        ...row('taken'),
        usedAt: new Date(now),
        usedBy: 'prior',
        usedByEmail: 'prior@example.test',
      },
      { ...row('closed'), revokedAt: new Date(now), usedAt: new Date(now), usedBy: 'member' },
    ]);

    const { container } = render(await InvitesPage());
    const [, current, past, taken, closed] = screen.getAllByRole('row');

    expect(within(current).getByText('Pending')).toBeInTheDocument();
    expect(within(current).getByText('current@example.test')).toBeInTheDocument();
    expect(current.querySelector('time')).toHaveAttribute('datetime', new Date(now).toISOString());
    const button = screen.getByRole('button', { name: 'Revoke' });
    expect(current).toContainElement(button);
    expect(button.closest('form')).toHaveFormValues({ inviteId: 'current' });
    expect(within(past).getByText('Expired')).toBeInTheDocument();
    expect(within(past).getByText('·')).toBeInTheDocument();
    expect(within(taken).getByText('Used')).toBeInTheDocument();
    expect(within(taken).getByText('prior@example.test')).toBeInTheDocument();
    expect(within(closed).getByText('Revoked')).toBeInTheDocument();
    expect(within(closed).getByText('member')).toBeInTheDocument();
    expect(container.innerHTML).not.toContain('opaque-');
    expect(revoke).not.toHaveBeenCalled();
  });

  it('keeps the original order, dates and status colours in the five-column register', async () => {
    listRows.mockResolvedValue([
      row('pending'),
      { ...row('old'), expiresAt: new Date(now - 1) },
      { ...row('used'), usedAt: new Date(now), usedBy: 'previous', usedByEmail: '' },
      { ...row('stopped'), revokedAt: new Date(now), usedBy: 'previous' },
      { ...row('email'), usedAt: new Date(now), usedBy: 'other', usedByEmail: 'used@example.test' },
    ]);
    render(await InvitesPage());

    expect(screen.getByRole('heading', { level: 1 })).toHaveTextContent('Invites');
    expect(screen.getByRole('heading', { level: 2, name: 'All invites' })).toBeVisible();
    const table = screen.getByRole('table');
    expect(
      within(table)
        .getAllByRole('columnheader')
        .map((el) => el.textContent)
    ).toEqual(['Email', 'Created by', 'Expires', 'Status', 'Used by / Action']);
    const entries = within(table).getAllByRole('row').slice(1);
    expect(entries).toHaveLength(5);
    const expected = [
      ['pending', 'Pending', 'bg-[var(--avatar-green-bg)]', 'Revoke'],
      ['old', 'Expired', 'bg-[var(--warn-bg)]', '·'],
      ['used', 'Used', 'bg-[var(--inset)]', 'previous'],
      ['stopped', 'Revoked', 'bg-[var(--danger-bg)]', 'previous'],
      ['email', 'Used', 'bg-[var(--inset)]', 'used@example.test'],
    ];
    expected.forEach(([id, label, style, recipient], index) => {
      const cells = within(entries[index]).getAllByRole('cell');
      expect(cells).toHaveLength(5);
      expect(cells[0].textContent).toBe(id + '@example.test');
      expect(cells[1].textContent).toBe('creator@example.test');
      expect(cells[2].querySelector('time')).toHaveAttribute(
        'datetime',
        new Date(id === 'old' ? now - 1 : now).toISOString()
      );
      expect(within(cells[3]).getByText(label)).toHaveClass(style);
      expect(cells[4].textContent).toBe(recipient);
    });
    const button = within(table).getByRole('button', { name: 'Revoke' });
    expect(button).toHaveAttribute('type', 'submit');
    expect(button.getAttributeNames()).toEqual(['type', 'class']);
    expect(button.closest('form')).toHaveFormValues({ inviteId: 'pending' });
    expect(revoke).not.toHaveBeenCalled();
  });
});
