import { render, screen } from '@testing-library/react';

import { acceptInviteAction } from '@/app/(routes)/accept-invite/actions';
import AcceptInvitePage from '@/app/(routes)/accept-invite/page';

const read = jest.fn();
const update = jest.fn();
const grant = jest.fn();
const audit = jest.fn();
const redirect = jest.fn();
const address = 'member@example.test';

jest.mock('server-only', () => ({}));
jest.mock('next/navigation', () => ({ redirect: (to: string) => redirect(to) }));
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  getAuthenticatedSession: async () => ({ userId: 'member', mfaComplete: true }),
  isDisabledOrUnknown: async () => false,
}));
jest.mock('supertokens-node', () => ({
  __esModule: true,
  default: { getUser: async () => ({ emails: [address] }) },
}));
jest.mock('supertokens-node/recipe/usermetadata', () => ({}));
jest.mock('supertokens-node/recipe/totp', () => ({}));
jest.mock('supertokens-node/recipe/userroles', () => ({
  __esModule: true,
  default: { addRoleToUser: (...args: unknown[]) => grant(...args) },
}));
jest.mock('@/app/features/audit/store', () => ({
  recordAuditEvent: (entry: unknown) => audit(entry),
}));
jest.mock('@superadmin/database', () => ({
  prisma: {
    inviteImport: { findUnique: async () => ({ id: 'invites' }) },
    invite: { findMany: () => read(), updateMany: (input: unknown) => update(input) },
  },
}));

const now = Date.UTC(2026, 3, 5, 6, 7, 8);

function entry(expiresAt: number) {
  return {
    id: 'invitation',
    token: 'sample',
    email: address,
    createdBy: 'creator',
    createdByEmail: 'creator@example.test',
    createdAt: new Date(now - 1000),
    expiresAt: new Date(expiresAt),
    usedAt: null,
    usedBy: null,
    usedByEmail: null,
    revokedAt: null,
    revokedBy: null,
  };
}

async function openLink() {
  render(await AcceptInvitePage({ searchParams: Promise.resolve({ token: 'sample' }) }));
}

function submission() {
  const button = screen.getByRole('button', { name: 'Accept invitation' });
  return new FormData(button.closest('form')!);
}

function expectNoEffects() {
  expect(grant).not.toHaveBeenCalled();
  expect(audit).not.toHaveBeenCalled();
  expect(redirect).not.toHaveBeenCalled();
}

describe('Invitation redemption', () => {
  beforeEach(() => {
    jest.useFakeTimers({ now });
    read.mockReset();
    update.mockReset();
    grant.mockReset().mockResolvedValue({ status: 'OK' });
    audit.mockReset();
    redirect.mockReset();
  });

  afterEach(() => {
    jest.useRealTimers();
  });

  it('shows a plain notice when the link has no matching invitation', async () => {
    read.mockResolvedValue([]);
    await openLink();

    expect(screen.getByText('Invite not found')).not.toHaveClass('capitalize');
    expect(screen.getByText('This link is invalid or has already been used.')).toBeInTheDocument();
    expect(screen.queryByRole('button')).not.toBeInTheDocument();
    expect(read).toHaveBeenCalledTimes(1);
    expect(update).not.toHaveBeenCalled();
    expectNoEffects();
  });

  it.each([
    [
      'expired',
      { expiresAt: new Date(now - 1) },
      'This invite link has expired. Ask a super-admin to generate a new one.',
    ],
    ['used', { usedAt: new Date(now) }, 'This invite has already been accepted.'],
    ['revoked', { revokedAt: new Date(now) }, 'This invite link has been revoked.'],
  ] as const)(
    'shows only the %s notice without the invitation details',
    async (title, state, message) => {
      read.mockResolvedValue([{ ...entry(now), ...state }]);
      await openLink();
      expect(screen.getByText(title)).toHaveClass('capitalize');
      expect(screen.getByText(message)).toBeVisible();
      expect(screen.queryByText(address)).not.toBeInTheDocument();
      expect(screen.queryByText('creator@example.test')).not.toBeInTheDocument();
      expect(document.querySelector('form,input,time')).toBeNull();
      expect(read).toHaveBeenCalledTimes(1);
      expect(update).not.toHaveBeenCalled();
      expectNoEffects();
    }
  );

  it('keeps the sender, recipient and deadline in order before acceptance', async () => {
    read.mockResolvedValue([entry(now + 1)]);
    await openLink();
    const card = screen.getByRole('heading', { name: "You're invited" }).parentElement!;
    expect(Array.from(card.children, (el) => el.tagName)).toEqual(['H1', 'P', 'P', 'FORM']);
    expect(Array.from(card.querySelectorAll('strong'), (el) => el.textContent)).toEqual([
      'creator@example.test',
      address,
    ]);
    expect(card.children[1]).toHaveTextContent(
      'creator@example.test has invited member@example.test to become a Super Admin.'
    );
    expect(card.children[2]).toHaveTextContent(/^This link expires .+\.$/);
    expect(
      screen.getByText(
        'Sign in with the invited email address. Accepting grants super-admin privileges to that account.'
      )
    ).toBeVisible();
    expect(submission().get('token')).toBe('sample');
    expect(update).not.toHaveBeenCalled();
    expectNoEffects();
  });

  it('displays the exact deadline but accepts only a strictly later expiry', async () => {
    read.mockResolvedValue([entry(now)]);
    update.mockResolvedValue({ count: 0 });
    await openLink();

    expect(screen.getByText("You're invited")).toBeInTheDocument();
    expect(document.querySelector('time')).toHaveAttribute('datetime', new Date(now).toISOString());
    await expect(acceptInviteAction(submission())).resolves.toEqual({
      error: 'The invite status changed. Try again.',
    });
    expect(update).toHaveBeenCalledWith({
      where: {
        token: { equals: 'sample' },
        usedAt: null,
        revokedAt: null,
        expiresAt: { gt: new Date(now) },
      },
      data: { usedAt: new Date(now), usedBy: 'member', usedByEmail: address },
    });
    expect(read).toHaveBeenCalledTimes(3);
    expectNoEffects();
  });

  it('rechecks the deadline if the link expires after rendering', async () => {
    read.mockResolvedValue([entry(now + 1)]);
    await openLink();
    const form = submission();
    jest.setSystemTime(now + 2);

    await expect(acceptInviteAction(form)).resolves.toEqual({
      error: 'This invite link has expired. Ask a super-admin to generate a new one.',
    });
    expect(update).not.toHaveBeenCalled();
    expectNoEffects();
  });

  it('keeps revoked links closed even when a prior acceptance was recorded', async () => {
    read.mockResolvedValue([
      { ...entry(now - 1), revokedAt: new Date(now), usedAt: new Date(now) },
    ]);
    await openLink();

    expect(screen.getByText('This invite link has been revoked.')).toBeInTheDocument();
    expect(screen.queryByRole('button')).not.toBeInTheDocument();
    expect(screen.queryByText(address)).not.toBeInTheDocument();
    expect(update).not.toHaveBeenCalled();
    expectNoEffects();
  });

  it('accepts just one of two submissions that read the same pending link', async () => {
    const pending = entry(now + 1);
    read.mockResolvedValue([pending]);
    await openLink();
    let claimed = false;
    update.mockImplementation(() => {
      if (claimed) return { count: 0 };
      claimed = true;
      read.mockResolvedValue([{ ...pending, usedAt: new Date(now), usedBy: 'member' }]);
      return { count: 1 };
    });

    const results = await Promise.all([
      acceptInviteAction(submission()),
      acceptInviteAction(submission()),
    ]);

    expect(results).toContainEqual({ error: 'This invite has already been used.' });
    expect(update).toHaveBeenCalledTimes(2);
    expect(grant).toHaveBeenCalledTimes(1);
    expect(audit).toHaveBeenCalledTimes(1);
    expect(audit).toHaveBeenCalledWith({
      action: 'invite.use',
      actorId: 'member',
      targetType: 'invite',
      targetId: 'invitation',
    });
    expect(redirect).toHaveBeenCalledTimes(1);
    expect(redirect).toHaveBeenCalledWith('/dashboard');
  });
});
