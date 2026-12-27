import { render } from '@testing-library/react';
import { IoBusinessOutline, IoCutOutline, IoHomeOutline, IoMedkitOutline } from 'react-icons/io5';

import { OrganizationAvatar } from '@/app/(routes)/(dashboard)/organizations/OrganizationAvatar';
import { organizationVisual } from '@/app/(routes)/(dashboard)/organizations/organizationVisual';
import type { BusinessType } from '@/app/features/organizations/types';

const TYPES: BusinessType[] = ['HOSPITAL', 'GROOMER', 'BOARDER', 'BREEDER'];

describe('organizationVisual', () => {
  it('resolves each business icon once and reuses the neutral chip for new types', () => {
    const expected = {
      HOSPITAL: IoMedkitOutline,
      GROOMER: IoCutOutline,
      BOARDER: IoHomeOutline,
      BREEDER: IoBusinessOutline,
    };
    for (const type of TYPES) {
      const chip = organizationVisual(type);
      expect(chip.Icon).toBe(expected[type]);
      expect(organizationVisual(type)).toBe(chip);
    }
    const fallback = organizationVisual('OTHER' as BusinessType);
    expect(fallback.Icon).toBe(IoBusinessOutline);
    expect(organizationVisual('UNKNOWN' as BusinessType)).toBe(fallback);
  });

  it('uses the neutral icon for unknown types that share a name with an object property', () => {
    const fallback = organizationVisual('UNKNOWN' as BusinessType);
    for (const name of Object.getOwnPropertyNames(Object.prototype)) {
      expect(organizationVisual(name as BusinessType)).toBe(fallback);
    }
  });

  it('rejects an unrecognized icon before rendering a directory', () => {
    const catalog = jest.requireActual<typeof import('@/app/features/organizations/visuals.json')>(
      '@/app/features/organizations/visuals.json'
    );
    jest.isolateModules(() => {
      jest.doMock('@/app/features/organizations/visuals.json', () => ({
        ...catalog,
        fallback: { ...catalog.fallback, icon: 'Missing' },
      }));
      try {
        expect(() =>
          jest.requireActual('@/app/(routes)/(dashboard)/organizations/organizationVisual')
        ).toThrow('Unknown organization icon: Missing');
      } finally {
        jest.dontMock('@/app/features/organizations/visuals.json');
      }
    });
  });

  it.each(TYPES)('returns theme-token colours for %s', (type) => {
    const visual = organizationVisual(type);
    expect(visual.background).toContain('var(--');
    expect(visual.color).toContain('var(--');
    expect(visual.Icon).toBeDefined();
  });

  it('falls back to neutral tokens for an unknown type', () => {
    const visual = organizationVisual('MYSTERY' as BusinessType);
    expect(visual.background).toBe('var(--screen-2)');
    expect(visual.color).toBe('var(--ink-faint)');
  });
});

describe('OrganizationAvatar', () => {
  it('renders a decorative chip at the default size', () => {
    const { container } = render(<OrganizationAvatar type="HOSPITAL" />);
    const chip = container.querySelector('span[aria-hidden]');
    expect(chip).toHaveStyle({ width: '36px', height: '36px' });
    expect(container.querySelector('svg')).toBeInTheDocument();
  });

  it('uses the larger radius at header size', () => {
    const { container } = render(<OrganizationAvatar type="GROOMER" size={46} />);
    const chip = container.querySelector('span[aria-hidden]');
    expect(chip).toHaveStyle({ width: '46px', borderRadius: '14px' });
  });
});
