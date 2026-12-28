import { VERIFICATION_META, verificationState } from '@/app/features/organizations/verification';

describe('verificationState', () => {
  it('reports suspended when inactive, regardless of the verification flag', () => {
    expect(verificationState({ isVerified: true, isActive: false })).toBe('suspended');
    expect(verificationState({ isVerified: false, isActive: false })).toBe('suspended');
  });

  it('reports verified when active and verified', () => {
    expect(verificationState({ isVerified: true, isActive: true })).toBe('verified');
  });

  it('reports pending when active but not yet verified', () => {
    expect(verificationState({ isVerified: false, isActive: true })).toBe('pending');
  });
});

describe('VERIFICATION_META', () => {
  it('keeps badge order and status colors for active and inactive organizations', () => {
    expect(Object.keys(VERIFICATION_META)).toEqual(['pending', 'verified', 'suspended']);
    for (const [isActive, isVerified, label, background] of [
      [true, false, 'Pending verification', '--warn-bg'],
      [true, true, 'Verified', '--avatar-green-bg'],
      [false, true, 'Suspended', '--danger-bg'],
      [false, false, 'Suspended', '--danger-bg'],
    ] as const) {
      const status = verificationState({ isActive, isVerified });
      const badge = VERIFICATION_META[status];
      expect(badge.label).toBe(label);
      expect(badge.badgeClass).toContain(background);
    }
  });

  it('provides a label and badge class for every state', () => {
    expect(VERIFICATION_META.pending.label).toMatch(/pending/i);
    expect(VERIFICATION_META.verified.label).toMatch(/verified/i);
    expect(VERIFICATION_META.suspended.label).toMatch(/suspended/i);
    for (const meta of Object.values(VERIFICATION_META)) {
      expect(meta.badgeClass.length).toBeGreaterThan(0);
    }
  });
});
