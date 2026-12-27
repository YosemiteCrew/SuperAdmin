jest.mock('@/app/lib/native', () => {
  const native = jest.requireActual<typeof import('@/app/lib/native')>('@/app/lib/native');
  return { ...native, businessLoadConfig: jest.fn(native.businessLoadConfig) };
});

jest.mock('next/cache', () => ({ revalidatePath: jest.fn() }));

const cookieHeader = { value: 'sAccessToken=abc' };
jest.mock('next/headers', () => ({
  headers: async () => ({ get: (name: string) => (name === 'cookie' ? cookieHeader.value : null) }),
}));

jest.mock('@/app/config/apiEnvironment', () => {
  const actual = jest.requireActual('@/app/config/apiEnvironment');
  return {
    ...actual,
    apiBaseUrl: (env: string) =>
      env === 'development' ? 'https://devapi.example.com' : 'https://api.example.com',
  };
});

const updateOrganizationMock = jest.fn();
const getOrganizationMock = jest.fn();
jest.mock('@/app/features/organizations/services/organizationsService', () => ({
  getOrganization: (...args: unknown[]) => getOrganizationMock(...args),
  updateOrganization: (...args: unknown[]) => updateOrganizationMock(...args),
}));

const recordAuditEventMock = jest.fn();
jest.mock('@/app/features/audit/store', () => ({
  recordAuditEvent: (...args: unknown[]) => recordAuditEventMock(...args),
}));

const requireSuperAdminMock = jest.fn();
jest.mock('@/app/config/backend', () => ({
  requireSuperAdmin: (...args: unknown[]) => requireSuperAdminMock(...args),
}));

function makeForm(entries: Record<string, string | undefined>): FormData {
  const fd = new FormData();
  for (const [k, v] of Object.entries(entries)) {
    if (v !== undefined) fd.append(k, v);
  }
  return fd;
}

const ACTIONS = '@/app/(routes)/(dashboard)/organizations/actions';

beforeEach(() => {
  requireSuperAdminMock.mockReset();
  requireSuperAdminMock.mockResolvedValue({ userId: 'admin-1' });
  updateOrganizationMock.mockReset();
  updateOrganizationMock.mockResolvedValue(undefined);
  getOrganizationMock.mockReset();
  getOrganizationMock.mockResolvedValue({ id: 'o1', name: 'Acme Vet' });
  recordAuditEventMock.mockReset();
});

describe('verifyOrganizationAction', () => {
  it('uses the same request for the original record and the update', async () => {
    const { verifyOrganizationAction } = await import(ACTIONS);
    const previous = cookieHeader.value;
    try {
      cookieHeader.value = 'first';
      getOrganizationMock.mockImplementationOnce(async () => {
        cookieHeader.value = 'second';
        return { id: 'o2', name: 'Test' };
      });
      await verifyOrganizationAction(makeForm({ organizationId: 'o2', env: 'development' }));
    } finally {
      cookieHeader.value = previous;
    }
    const options = getOrganizationMock.mock.calls[0][1];
    expect(options).toEqual({
      headers: { cookie: 'first' },
      baseUrl: 'https://devapi.example.com',
    });
    expect(updateOrganizationMock.mock.calls[0][2]).toBe(options);
  });

  it('stops before reading or changing the organization if request setup fails', async () => {
    const { verifyOrganizationAction } = await import(ACTIONS);
    const { businessLoadConfig } = await import('@/app/lib/native');
    const failure = new Error('Request setup unavailable');
    jest.mocked(businessLoadConfig).mockImplementationOnce(() => {
      throw failure;
    });
    await expect(verifyOrganizationAction(makeForm({ organizationId: 'o1' }))).rejects.toBe(
      failure
    );
    expect(getOrganizationMock).not.toHaveBeenCalled();
    expect(updateOrganizationMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });

  it('verifies the business and revalidates', async () => {
    const { verifyOrganizationAction } = await import(ACTIONS);
    const { revalidatePath } = jest.requireMock('next/cache') as { revalidatePath: jest.Mock };
    await verifyOrganizationAction(
      makeForm({ organizationId: 'o1', organizationName: 'Acme Vet' })
    );
    expect(updateOrganizationMock).toHaveBeenCalledWith(
      'o1',
      { isVerified: true },
      {
        headers: { cookie: 'sAccessToken=abc' },
        baseUrl: 'https://api.example.com',
      }
    );
    expect(recordAuditEventMock).toHaveBeenCalledWith(
      expect.objectContaining({ action: 'org.verify', targetId: 'o1', targetLabel: 'Acme Vet' })
    );
    expect(revalidatePath).toHaveBeenCalledWith('/organizations');
    // The approvals queue and the dashboard count read the same state.
    expect(revalidatePath).toHaveBeenCalledWith('/approvals');
    expect(revalidatePath).toHaveBeenCalledWith('/dashboard');
  });

  it('skips when the organizationId is missing', async () => {
    const { verifyOrganizationAction } = await import(ACTIONS);
    await verifyOrganizationAction(makeForm({}));
    expect(updateOrganizationMock).not.toHaveBeenCalled();
  });

  it('does nothing when the caller is not a super admin', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    const { verifyOrganizationAction } = await import(ACTIONS);
    await expect(verifyOrganizationAction(makeForm({ organizationId: 'o1' }))).rejects.toThrow(
      'NEXT_REDIRECT'
    );
    expect(updateOrganizationMock).not.toHaveBeenCalled();
  });

  it('does not update or audit a business that is already verified', async () => {
    getOrganizationMock.mockResolvedValueOnce({
      id: 'o1',
      name: 'Acme Vet',
      isVerified: true,
      isActive: true,
    });
    const { verifyOrganizationAction } = await import(ACTIONS);

    await verifyOrganizationAction(makeForm({ organizationId: 'o1' }));

    expect(updateOrganizationMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });
});

describe('suspendOrganizationAction', () => {
  it('sets the business inactive', async () => {
    const { suspendOrganizationAction } = await import(ACTIONS);
    await suspendOrganizationAction(makeForm({ organizationId: 'o2' }));
    expect(updateOrganizationMock).toHaveBeenCalledWith(
      'o2',
      { isActive: false },
      {
        headers: { cookie: 'sAccessToken=abc' },
        baseUrl: 'https://api.example.com',
      }
    );
  });

  it('does not update or audit a business that is already suspended', async () => {
    getOrganizationMock.mockResolvedValueOnce({
      id: 'o2',
      name: 'Acme Vet',
      isVerified: true,
      isActive: false,
    });
    const { suspendOrganizationAction } = await import(ACTIONS);

    await suspendOrganizationAction(makeForm({ organizationId: 'o2' }));

    expect(updateOrganizationMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });
});

describe('reactivateOrganizationAction', () => {
  it('sets the business active', async () => {
    const { reactivateOrganizationAction } = await import(ACTIONS);
    await reactivateOrganizationAction(makeForm({ organizationId: 'o3' }));
    expect(updateOrganizationMock).toHaveBeenCalledWith(
      'o3',
      { isActive: true },
      {
        headers: { cookie: 'sAccessToken=abc' },
        baseUrl: 'https://api.example.com',
      }
    );
  });

  it('does not update or audit a business that is already active', async () => {
    getOrganizationMock.mockResolvedValueOnce({
      id: 'o3',
      name: 'Acme Vet',
      isVerified: true,
      isActive: true,
    });
    const { reactivateOrganizationAction } = await import(ACTIONS);

    await reactivateOrganizationAction(makeForm({ organizationId: 'o3' }));

    expect(updateOrganizationMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });
});

describe('environment routing', () => {
  it('sends the mutation to the development backend when the row came from dev', async () => {
    const { verifyOrganizationAction } = await import(ACTIONS);
    await verifyOrganizationAction(
      makeForm({ organizationId: 'o9', organizationName: 'Dev Vet', env: 'development' })
    );
    expect(updateOrganizationMock).toHaveBeenCalledWith(
      'o9',
      { isVerified: true },
      { headers: { cookie: 'sAccessToken=abc' }, baseUrl: 'https://devapi.example.com' }
    );
  });

  it('marks a non-production action in the audit label', async () => {
    getOrganizationMock.mockResolvedValueOnce({ id: 'o9', name: 'Dev Vet' });
    const { verifyOrganizationAction } = await import(ACTIONS);
    await verifyOrganizationAction(
      makeForm({ organizationId: 'o9', organizationName: 'Dev Vet', env: 'development' })
    );
    // Otherwise the audit log would read as if a real business had been made
    // visible to pet parents.
    expect(recordAuditEventMock).toHaveBeenCalledWith(
      expect.objectContaining({ targetLabel: 'Dev Vet [Development]' })
    );
  });

  it('uses the backend name when browser input omits it', async () => {
    getOrganizationMock.mockResolvedValueOnce({ id: 'o9', name: 'Server Vet' });
    const { verifyOrganizationAction } = await import(ACTIONS);
    await verifyOrganizationAction(makeForm({ organizationId: 'o9', env: 'development' }));
    expect(recordAuditEventMock).toHaveBeenCalledWith(
      expect.objectContaining({ targetLabel: 'Server Vet [Development]' })
    );
  });

  it('does not let browser input spoof the organization audit label', async () => {
    getOrganizationMock.mockResolvedValueOnce({ id: 'o1', name: 'Authoritative Vet' });
    const { verifyOrganizationAction } = await import(ACTIONS);
    await verifyOrganizationAction(
      makeForm({ organizationId: 'o1', organizationName: 'Different Vet', env: 'production' })
    );
    expect(recordAuditEventMock).toHaveBeenCalledWith(
      expect.objectContaining({ targetId: 'o1', targetLabel: 'Authoritative Vet' })
    );
  });

  it('leaves the production label untouched', async () => {
    const { verifyOrganizationAction } = await import(ACTIONS);
    await verifyOrganizationAction(
      makeForm({ organizationId: 'o1', organizationName: 'Acme Vet', env: 'production' })
    );
    expect(recordAuditEventMock).toHaveBeenCalledWith(
      expect.objectContaining({ targetLabel: 'Acme Vet' })
    );
  });

  it('treats an unrecognised env as production', async () => {
    const { verifyOrganizationAction } = await import(ACTIONS);
    await verifyOrganizationAction(
      makeForm({ organizationId: 'o1', organizationName: 'Acme Vet', env: 'staging' })
    );
    expect(updateOrganizationMock).toHaveBeenCalledWith(
      'o1',
      { isVerified: true },
      { headers: { cookie: 'sAccessToken=abc' }, baseUrl: 'https://api.example.com' }
    );
  });
});

describe.each([
  'verifyOrganizationAction',
  'suspendOrganizationAction',
  'reactivateOrganizationAction',
] as const)('%s without a super-admin session', (name) => {
  it('is refused before the business is read, changed or audited', async () => {
    requireSuperAdminMock.mockRejectedValueOnce(new Error('NEXT_REDIRECT'));
    const actions = (await import(ACTIONS)) as Record<typeof name, (f: FormData) => Promise<void>>;
    await expect(actions[name](makeForm({ organizationId: 'o1' }))).rejects.toThrow(
      'NEXT_REDIRECT'
    );
    expect(getOrganizationMock).not.toHaveBeenCalled();
    expect(updateOrganizationMock).not.toHaveBeenCalled();
    expect(recordAuditEventMock).not.toHaveBeenCalled();
  });
});
