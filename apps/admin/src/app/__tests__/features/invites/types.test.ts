import { inviteStatus, type InviteRecord } from '@/app/features/invites/types';

function makeInvite(overrides: Partial<InviteRecord> = {}): InviteRecord {
  return {
    id: 'i1',
    token: 'tok1',
    email: 'a@b.com',
    createdBy: 'u1',
    createdByEmail: 'a@b.com',
    createdAt: Date.now() - 1000,
    expiresAt: Date.now() + 24 * 60 * 60 * 1000,
    ...overrides,
  };
}

describe('inviteStatus', () => {
  afterEach(() => {
    jest.restoreAllMocks();
  });

  it('returns pending for a fresh invite', () => {
    expect(inviteStatus(makeInvite())).toBe('pending');
  });

  it('returns revoked when revokedAt is set', () => {
    expect(inviteStatus(makeInvite({ revokedAt: Date.now() }))).toBe('revoked');
  });

  it('returns used when usedAt is set', () => {
    expect(inviteStatus(makeInvite({ usedAt: Date.now() }))).toBe('used');
  });

  it('returns expired when expiresAt is in the past', () => {
    expect(inviteStatus(makeInvite({ expiresAt: Date.now() - 1 }))).toBe('expired');
  });

  it('prefers revoked over used', () => {
    expect(inviteStatus(makeInvite({ revokedAt: Date.now(), usedAt: Date.now() }))).toBe('revoked');
  });

  it('leaves a link pending until the first millisecond after expiry', () => {
    const invite = makeInvite({ expiresAt: 999 });
    const clock = jest.spyOn(Date, 'now').mockReturnValueOnce(999).mockReturnValueOnce(1000);
    expect([inviteStatus(invite), inviteStatus(invite)]).toEqual(['pending', 'expired']);
    expect(clock).toHaveBeenCalledTimes(2);
  });

  it('does not read past a revocation or previous use', () => {
    const invite = makeInvite({ usedAt: 42 });
    const used = jest.fn(() => invite.usedAt);
    const expiry = jest.fn(() => invite.expiresAt);
    const link = Object.defineProperties(
      { ...invite },
      {
        usedAt: { get: used },
        expiresAt: { get: expiry },
      }
    );
    const clock = jest.spyOn(Date, 'now');
    link.revokedAt = 43;
    expect(inviteStatus(link)).toBe('revoked');
    expect(used).not.toHaveBeenCalled();
    delete link.revokedAt;
    expect(inviteStatus(link)).toBe('used');
    expect(used).toHaveBeenCalledTimes(1);
    expect(expiry).not.toHaveBeenCalled();
    expect(clock).not.toHaveBeenCalled();
  });

  it('checks the clock first when zero and invalid markers leave a link open', () => {
    const invite = makeInvite({ revokedAt: 0, usedAt: Number.NaN });
    const expiry = jest.fn(() => Number.NaN);
    Object.defineProperty(invite, 'expiresAt', { get: expiry });
    const clock = jest.spyOn(Date, 'now');
    expect(inviteStatus(invite)).toBe('pending');
    expect(expiry).toHaveBeenCalledTimes(1);
    expect(clock.mock.invocationCallOrder[0]).toBeLessThan(expiry.mock.invocationCallOrder[0]);
  });

  it('propagates a failed read without returning a pending status', () => {
    const invite = makeInvite();
    const failure = new Error('Cannot read use time');
    Object.defineProperty(invite, 'usedAt', {
      get() {
        throw failure;
      },
    });
    expect(() => inviteStatus(invite)).toThrow(failure);
  });
});
