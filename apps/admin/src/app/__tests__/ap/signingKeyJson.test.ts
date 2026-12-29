/**
 * @jest-environment node
 */
jest.mock('@/app/config/env.server', () => ({
  serverEnv: {
    get apSigningKey() {
      return mockKey();
    },
    get apSigningKeyId() {
      return mockId();
    },
  },
}));
jest.mock('@/app/features/ap/sign', () => ({ buildSigningKeyJwks: jest.fn() }));

import { GET } from '@/app/api/ap/signing-key.json/route';
import { buildSigningKeyJwks } from '@/app/features/ap/sign';

const mockKey = jest.fn();
const mockId = jest.fn();
const exportPublic = jest.mocked(buildSigningKeyJwks);

beforeEach(() => {
  jest.resetAllMocks();
});

it.each([undefined, null, ''])('returns an uncached 503 when the key is %p', async (key) => {
  mockKey.mockReturnValue(key);
  const response = await GET();
  expect(response.status).toBe(503);
  expect(await response.json()).toEqual({ error: 'AP signing not configured' });
  expect(response.headers.has('Cache-Control')).toBe(false);
  expect(mockKey).toHaveBeenCalledTimes(1);
  expect(mockId).not.toHaveBeenCalled();
  expect(exportPublic).not.toHaveBeenCalled();
});

it('exports the current public set once per request, including after rotation', async () => {
  for (const id of ['first', 'second']) {
    mockKey.mockReturnValueOnce('fixture');
    mockId.mockReturnValueOnce(id);
    const jwks = { keys: [{ kid: id, use: 'sig', alg: 'RS256' }] };
    exportPublic.mockReturnValueOnce(jwks);
    const response = await GET();
    expect(exportPublic).toHaveBeenLastCalledWith('fixture', id);
    expect(response.status).toBe(200);
    expect(response.headers.get('Cache-Control')).toBe(
      'public, max-age=86400, stale-while-revalidate=3600'
    );
    expect(await response.json()).toEqual(jwks);
  }
  expect(mockKey).toHaveBeenCalledTimes(2);
  expect(mockId).toHaveBeenCalledTimes(2);
  expect(exportPublic).toHaveBeenCalledTimes(2);
});

it('propagates a provider error for a nonempty invalid key without retry', async () => {
  mockKey.mockReturnValue(' ');
  mockId.mockReturnValue('fixture-id');
  const error = new Error('invalid fixture');
  exportPublic.mockImplementation(() => {
    throw error;
  });
  await expect(GET()).rejects.toBe(error);
  expect(exportPublic).toHaveBeenCalledTimes(1);
  expect(exportPublic).toHaveBeenCalledWith(' ', 'fixture-id');
});
