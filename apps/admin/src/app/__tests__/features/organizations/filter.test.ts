import {
  filterOrganizations,
  organizationCounts,
  parseOrgFilter,
} from '@/app/features/organizations/filter';
import type { SuperAdminOrganization } from '@/app/features/organizations/types';

function org(over: Partial<SuperAdminOrganization>): SuperAdminOrganization {
  return {
    id: 'o',
    name: 'Biz',
    type: 'HOSPITAL',
    isVerified: false,
    isActive: true,
    memberCount: 1,
    createdAt: '2026-01-01',
    ...over,
  };
}

const ORGS: SuperAdminOrganization[] = [
  org({ id: 'p1', name: 'Acme Vet', isVerified: false, isActive: true }), // pending
  org({ id: 'v1', name: 'Bright Paws', isVerified: true, isActive: true }), // verified
  org({ id: 's1', name: 'Acme Grooming', isVerified: true, isActive: false }), // suspended
];

describe('parseOrgFilter', () => {
  it('accepts known filters', () => {
    expect(parseOrgFilter('pending')).toBe('pending');
    expect(parseOrgFilter('verified')).toBe('verified');
    expect(parseOrgFilter('suspended')).toBe('suspended');
    expect(parseOrgFilter('all')).toBe('all');
  });

  it('falls back to all for unknown or missing values', () => {
    expect(parseOrgFilter('bogus')).toBe('all');
    expect(parseOrgFilter(undefined)).toBe('all');
  });
});

describe('filterOrganizations', () => {
  it('returns everything for the all filter and no search', () => {
    expect(filterOrganizations(ORGS, { state: 'all' })).toHaveLength(3);
  });

  it('filters by verification state', () => {
    expect(filterOrganizations(ORGS, { state: 'pending' }).map((o) => o.id)).toEqual(['p1']);
    expect(filterOrganizations(ORGS, { state: 'verified' }).map((o) => o.id)).toEqual(['v1']);
    expect(filterOrganizations(ORGS, { state: 'suspended' }).map((o) => o.id)).toEqual(['s1']);
  });

  it('filters by case-insensitive name search', () => {
    expect(filterOrganizations(ORGS, { search: 'acme' }).map((o) => o.id)).toEqual(['p1', 's1']);
  });

  it('distinguishes partial emoji searches from replacement characters', () => {
    const smile = org({ name: 'Birch 😁' });
    const text = org({ name: 'Birch �' });
    const rows = [text, smile];
    expect(filterOrganizations(rows, { search: '\ud83d' })).toEqual([smile]);
    expect(filterOrganizations(rows, { search: '\ude01' })).toEqual([smile]);
    expect(filterOrganizations(rows, { search: '�' })).toEqual([text]);
  });

  it('keeps names with incomplete characters searchable in the original order', () => {
    const first = org({ name: 'PINE\ud800' });
    const second = org({ name: 'pine\ud801' });
    const both = [second, first];
    expect(filterOrganizations(both, { search: 'Pine' })).toEqual(both);
    expect(filterOrganizations(both, { search: ' pine\ud800 ' })).toEqual([first]);
    expect(filterOrganizations(both, { search: '\ud801' })).toEqual([second]);
  });

  it('keeps object identity and repeated matches after Unicode case conversion', () => {
    const repeated = org({ name: 'İstanbul' });
    const decomposed = org({ name: 'i\u0307zmir' });
    const rows = [repeated, org({ name: 'Isparta' }), decomposed, repeated];
    const found = filterOrganizations(rows, { search: '\ufeffİ\u00a0' });
    expect(found).toHaveLength(3);
    expect(found[0]).toBe(repeated);
    expect(found[1]).toBe(decomposed);
    expect(found[2]).toBe(repeated);
    expect(rows).toHaveLength(4);
  });

  it('reads names only for a nonempty search and stops at a failed read', () => {
    const failure = new Error('Name missing');
    const readName = jest.fn(() => 'Birch');
    const first = org({ isActive: false });
    const last = org({});
    Object.defineProperty(first, 'name', {
      get() {
        throw failure;
      },
    });
    Object.defineProperty(last, 'name', { get: readName });
    const rows = [first, last];
    expect(filterOrganizations(rows, { state: 'pending', search: '\uFEFF ' })[0]).toBe(last);
    expect(() => filterOrganizations(rows, { state: 'pending', search: 'birch' })).toThrow(failure);
    expect(readName).not.toHaveBeenCalled();
  });

  it('carries the same status precedence through counts and filtering', () => {
    const row = org({});
    Object.defineProperties(row, {
      isActive: { value: 0 },
      isVerified: { value: 'yes' },
    });
    const active = org({});
    Object.defineProperties(active, {
      isActive: { value: 1 },
      isVerified: { value: '' },
    });
    const rows = [row, active];
    expect(organizationCounts(rows)).toEqual({ all: 2, verified: 0, pending: 1, suspended: 1 });
    expect(filterOrganizations(rows, { state: 'pending' })).toEqual([active]);
    expect(filterOrganizations(rows, { state: 'suspended' })).toEqual([row]);
  });

  it('combines state and search', () => {
    expect(
      filterOrganizations(ORGS, { state: 'suspended', search: 'acme' }).map((o) => o.id)
    ).toEqual(['s1']);
  });

  it('ignores surrounding whitespace in the search term', () => {
    expect(filterOrganizations(ORGS, { search: '  bright  ' }).map((o) => o.id)).toEqual(['v1']);
  });
});

describe('organizationCounts', () => {
  it('counts each state plus a total', () => {
    expect(organizationCounts(ORGS)).toEqual({ all: 3, pending: 1, verified: 1, suspended: 1 });
  });

  it('counts by status without needing to read the name', () => {
    const row = org({ isActive: false, isVerified: true });
    Object.defineProperty(row, 'name', {
      get() {
        throw new Error('Name unavailable');
      },
    });
    expect(organizationCounts([row])).toEqual({ all: 1, pending: 0, verified: 0, suspended: 1 });
  });

  it('returns zeroes for an empty list', () => {
    expect(organizationCounts([])).toEqual({ all: 0, pending: 0, verified: 0, suspended: 0 });
  });
});
