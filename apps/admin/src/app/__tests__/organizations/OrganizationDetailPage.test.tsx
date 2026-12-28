import { render, screen } from '@testing-library/react';

const getOrganization = jest.fn();
const listOrganizationMembers = jest.fn();
const getOrgNotes = jest.fn();

jest.mock('@/app/features/organizations/corroboration', () => ({
  ...jest.requireActual('@/app/features/organizations/corroboration'),
  corroborateBusiness: jest.fn().mockResolvedValue({ level: 'corroborated', checks: [] }),
}));

jest.mock('@/app/config', () => ({
  config: {
    api: {
      baseUrls: {
        production: 'https://api.example.com',
        development: 'https://api-dev.example.com',
      },
    },
  },
}));
jest.mock('@/app/config/backend', () => ({
  ensureSuperTokensInit: jest.fn(),
  requireSuperAdmin: jest.fn().mockResolvedValue(undefined),
}));

jest.mock('next/headers', () => ({
  headers: jest.fn().mockResolvedValue({ get: () => '' }),
}));

jest.mock('@/app/features/organizations/services/organizationsService', () => ({
  getOrganization: (...args: unknown[]) => getOrganization(...args),
  listOrganizationMembers: (...args: unknown[]) => listOrganizationMembers(...args),
}));

jest.mock('@/app/features/organizations/notes', () => ({
  getOrgNotes: (...args: unknown[]) => getOrgNotes(...args),
}));

jest.mock('@/app/(routes)/(dashboard)/organizations/[id]/OrgNotes', () => ({
  OrgNotes: () => <div data-testid="org-notes" />,
}));

jest.mock('@/app/(routes)/(dashboard)/organizations/OrganizationRowActions', () => ({
  OrganizationRowActions: () => <div data-testid="row-actions" />,
}));

import OrganizationDetailPage, {
  generateMetadata,
} from '@/app/(routes)/(dashboard)/organizations/[id]/page';

const ORG = {
  id: 'org-1',
  name: 'Acme Vet',
  type: 'HOSPITAL' as const,
  isVerified: true,
  isActive: true,
  memberCount: 2,
  createdAt: '2026-01-01T00:00:00.000Z',
};

const renderPage = async (env?: string | string[]) =>
  render(
    await OrganizationDetailPage({
      params: Promise.resolve({ id: 'org-1' }),
      searchParams: Promise.resolve({ env }),
    })
  );

describe('OrganizationDetailPage members section', () => {
  beforeEach(() => {
    jest.clearAllMocks();
    getOrganization.mockResolvedValue(ORG);
    getOrgNotes.mockResolvedValue([]);
  });

  it('shows an unavailable organization without reading notes or members', async () => {
    getOrganization.mockRejectedValueOnce(new Error('Unavailable'));
    await renderPage('development');
    expect(screen.getByText(/Couldn't load this organization/)).toBeInTheDocument();
    expect(screen.getByRole('link', { name: '← Back to organizations' })).toHaveAttribute(
      'href',
      '/organizations?env=development'
    );
    expect(getOrgNotes).not.toHaveBeenCalled();
    expect(listOrganizationMembers).not.toHaveBeenCalled();
  });

  it('keeps sample selection and the selected environment when linking to checks', async () => {
    listOrganizationMembers.mockResolvedValueOnce([]);
    render(
      await OrganizationDetailPage({
        params: Promise.resolve({ id: 'demo-1' }),
        searchParams: Promise.resolve({ demo: '1', env: 'development' }),
      })
    );
    expect(getOrganization).not.toHaveBeenCalled();
    expect(screen.getByRole('link', { name: 'Run pre-verification checks' })).toHaveAttribute(
      'href',
      '/organizations/demo-1?checks=1&demo=1&env=development'
    );
  });

  it('renders selected checks, the address and a rounded rating', async () => {
    const { corroborateBusiness } = await import('@/app/features/organizations/corroboration');
    const org = {
      ...ORG,
      averageRating: 4.26,
      ratingCount: 12,
      address: { addressLine: 'River Road', city: '   ', state: 'North', country: 'NZ' },
    };
    getOrganization.mockResolvedValueOnce(org);
    listOrganizationMembers.mockResolvedValueOnce([]);
    render(
      await OrganizationDetailPage({
        params: Promise.resolve({ id: ORG.id }),
        searchParams: Promise.resolve({ checks: '1' }),
      })
    );
    expect(corroborateBusiness).toHaveBeenCalledWith(org);
    expect(screen.getByText('River Road, North, NZ')).toBeInTheDocument();
    expect(screen.getByText('4.3 ★ (12)')).toBeInTheDocument();
    expect(
      screen.queryByRole('link', { name: 'Run pre-verification checks' })
    ).not.toBeInTheDocument();
  });

  it('keeps a blank address and unrated score distinct from a review', async () => {
    getOrganization.mockResolvedValueOnce({
      ...ORG,
      address: { addressLine: '  ' },
      averageRating: 4,
      ratingCount: 0,
    });
    listOrganizationMembers.mockResolvedValueOnce([]);
    await renderPage();
    expect(screen.getByText('Address').nextElementSibling).toHaveTextContent('—');
    expect(screen.getByText('Rating').nextElementSibling).toHaveTextContent('No ratings yet');
  });

  it('keeps the original request when reading members after the detail lookup', async () => {
    const { headers } = jest.requireMock('next/headers') as { headers: jest.Mock };
    const get = jest.fn().mockReturnValue('request-a');
    headers.mockResolvedValueOnce({ get });
    let first: string | undefined;
    getOrganization.mockImplementationOnce(async (_id, config) => {
      first = config.headers.cookie;
      config.headers.cookie = 'changed';
      return ORG;
    });
    listOrganizationMembers.mockResolvedValueOnce([]);
    await renderPage('development');
    expect(first).toBe('request-a');
    expect(get).toHaveBeenCalledTimes(1);
    expect(listOrganizationMembers).toHaveBeenCalledWith('org-1', {
      headers: { cookie: 'request-a' },
      baseUrl: 'https://api-dev.example.com',
    });
  });

  it('uses the organization title fallback when the name cannot be read', async () => {
    const { headers } = jest.requireMock('next/headers') as { headers: jest.Mock };
    headers.mockResolvedValueOnce({ get: () => null });
    getOrganization.mockRejectedValueOnce(new Error('Unavailable'));
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'missing' }),
        searchParams: Promise.resolve({}),
      })
    ).resolves.toEqual({ title: 'Organization' });
    expect(getOrganization).toHaveBeenCalledWith('missing', {
      headers: { cookie: '' },
      baseUrl: 'https://api.example.com',
    });
  });

  it('shows the update date separately when the creation date is unknown', async () => {
    const updatedAt = '2026-07-14T00:15:00Z';
    getOrganization.mockResolvedValueOnce({ ...ORG, createdAt: 'invalid', updatedAt });
    listOrganizationMembers.mockResolvedValueOnce([]);
    await renderPage();

    const day = new Intl.DateTimeFormat('en-US', { dateStyle: 'medium' }).format(
      new Date(updatedAt)
    );
    expect(screen.getByText('Created').nextElementSibling).toHaveTextContent('—');
    expect(screen.getByText('Last updated').nextElementSibling).toHaveTextContent(day);
  });

  it('lists the members alongside the count', async () => {
    listOrganizationMembers.mockResolvedValue([
      { userId: 'user-1', roleCode: 'doctor', since: '2026-07-01T09:00:00.000Z' },
    ]);

    await renderPage();

    expect(screen.getByRole('link', { name: 'user-1' })).toHaveAttribute('href', '/users/user-1');
  });

  it('keeps the rest of the page when the members endpoint is not deployed yet', async () => {
    // The panel and the backend ship separately, so the first deploy of this
    // page will meet a backend with no members route. A rejection here must not
    // take the organisation record down with it.
    listOrganizationMembers.mockRejectedValue(new Error('404 Not Found'));

    await renderPage();

    expect(screen.getByText('Acme Vet')).toBeInTheDocument();
    expect(screen.getByText(/Couldn't load the member list/i)).toBeInTheDocument();
  });

  it('keeps the selected backend environment on the activity link', async () => {
    listOrganizationMembers.mockResolvedValue([]);
    await renderPage('development');
    expect(screen.getByRole('link', { name: 'Activity →' })).toHaveAttribute(
      'href',
      '/organizations/org-1/activity?env=development'
    );
  });

  it('rejects a repeated environment parameter', async () => {
    listOrganizationMembers.mockResolvedValue([]);
    await renderPage(['development', 'production']);

    expect(getOrganization).toHaveBeenCalledWith(
      'org-1',
      expect.objectContaining({ baseUrl: 'https://api.example.com' })
    );
    expect(screen.getByRole('link', { name: 'Activity →' })).toHaveAttribute(
      'href',
      '/organizations/org-1/activity'
    );
  });
});

describe('generateMetadata', () => {
  it('does not read a private organization before authorization', async () => {
    const { requireSuperAdmin } = jest.requireMock('@/app/config/backend') as {
      requireSuperAdmin: jest.Mock;
    };
    requireSuperAdmin.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({}),
      })
    ).rejects.toThrow('NEXT_REDIRECT');
    expect(getOrganization).not.toHaveBeenCalled();
  });

  it('loads title data through the selected authenticated backend', async () => {
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({ env: 'development' }),
      })
    ).resolves.toEqual({ title: 'Acme Vet' });
    expect(getOrganization).toHaveBeenCalledWith('org-1', {
      headers: { cookie: '' },
      baseUrl: 'https://api-dev.example.com',
    });
  });

  it('rejects a repeated metadata environment parameter', async () => {
    await expect(
      generateMetadata({
        params: Promise.resolve({ id: 'org-1' }),
        searchParams: Promise.resolve({ env: ['development', 'production'] }),
      })
    ).resolves.toEqual({ title: 'Acme Vet' });
    expect(getOrganization).toHaveBeenCalledWith('org-1', {
      headers: { cookie: '' },
      baseUrl: 'https://api.example.com',
    });
  });

  it('keeps identity, contact and certificate values paired with their labels', async () => {
    getOrganization.mockResolvedValueOnce({
      ...ORG,
      id: 'clinic/β',
      subType: 'FAMILY',
      taxId: '  AB-01  ',
      DUNSNumber: '007',
      website: '  ',
      phoneNo: '000',
      address: { city: 'München', country: 'DE' },
      healthAndSafetyCertNo: 'H-1',
      animalWelfareComplianceCertNo: 'A-2',
      fireAndEmergencyCertNo: 'F-3',
    });
    listOrganizationMembers.mockResolvedValueOnce([]);
    const { container } = await renderPage('development');
    const fields = Array.from(container.querySelectorAll('dt'), (term) => [
      term.textContent,
      term.nextElementSibling?.textContent,
    ]);
    expect(fields.slice(0, 12)).toEqual([
      ['Type', 'HOSPITAL'],
      ['Sub-type', 'FAMILY'],
      ['Tax ID', '  AB-01  '],
      ['DUNS number', '007'],
      ['Phone', '000'],
      ['Website', '—'],
      ['Address', 'München, DE'],
      ['Health & safety cert', 'H-1'],
      ['Animal welfare cert', 'A-2'],
      ['Fire & emergency cert', 'F-3'],
      ['Members', '2'],
      ['Rating', 'No ratings yet'],
    ]);
    expect(screen.getByRole('link', { name: 'Activity →' })).toHaveAttribute(
      'href',
      '/organizations/clinic%2F%CE%B2/activity?env=development'
    );
    expect(screen.getByRole('link', { name: 'Run pre-verification checks' })).toHaveAttribute(
      'href',
      '/organizations/clinic%2F%CE%B2?checks=1&env=development'
    );
    expect(screen.getByTestId('org-notes').closest('section')).toHaveTextContent('Internal notes');
    expect(screen.getByTestId('row-actions').closest('header')).toHaveTextContent('Acme Vet');
  });

  it('does not request verification or read supporting data after a denied page request', async () => {
    const { requireSuperAdmin } = jest.requireMock('@/app/config/backend') as {
      requireSuperAdmin: jest.Mock;
    };
    const { corroborateBusiness } = await import('@/app/features/organizations/corroboration');
    const failure = new Error('NEXT_REDIRECT');
    requireSuperAdmin.mockRejectedValueOnce(failure);
    const readId = jest.fn(() => ORG.id);
    await expect(
      OrganizationDetailPage({
        params: Promise.resolve({
          get id() {
            return readId();
          },
        }),
        searchParams: Promise.resolve({ checks: '1' }),
      })
    ).rejects.toBe(failure);
    expect(requireSuperAdmin).toHaveBeenCalledWith('page');
    expect(readId).not.toHaveBeenCalled();
    expect(getOrganization).not.toHaveBeenCalled();
    expect(corroborateBusiness).not.toHaveBeenCalled();
    expect(getOrgNotes).not.toHaveBeenCalled();
    expect(listOrganizationMembers).not.toHaveBeenCalled();
  });

  it('propagates unavailable notes while reading members on the same request', async () => {
    const failure = new Error('Notes unavailable');
    getOrgNotes.mockRejectedValueOnce(failure);
    listOrganizationMembers.mockResolvedValueOnce([]);
    await expect(renderPage()).rejects.toBe(failure);
    expect(getOrgNotes).toHaveBeenCalledWith(ORG.id);
    expect(listOrganizationMembers).toHaveBeenCalledWith(ORG.id, expect.any(Object));
  });
});
