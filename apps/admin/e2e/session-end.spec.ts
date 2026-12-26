import { randomUUID } from 'node:crypto';

import { expect, test, type APIRequestContext, type Page } from '@playwright/test';

import { endSession, sendPastThrottle, throttleWaitMs } from './support/auth';

/**
 * Proves that ending a session ends it on the server, with an account that
 * exists only for this run. It needs the core the local build talks to, so it
 * runs against a local build and is skipped against a deployed panel.
 */

const LOOPBACK = /^https?:\/\/(127\.0\.0\.1|localhost|\[::1\])(:|\/|$)/;
const coreUri = process.env.SUPERTOKENS_CONNECTION_URI?.trim() ?? '';
const coreKey = process.env.SUPERTOKENS_API_KEY?.trim() ?? '';
const panelUrl = process.env.E2E_BASE_URL?.trim() || 'http://localhost:3000';
const isLocalRun = LOOPBACK.test(coreUri) && LOOPBACK.test(panelUrl) && coreKey !== '';

// The account's password is typed into a request body here.
test.use({ trace: 'off', screenshot: 'off', video: 'off' });

const coreHeaders = { 'api-key': coreKey, 'cdi-version': '5.1' };

const createAccount = async (request: APIRequestContext) => {
  const email = `session-end-${randomUUID()}@example.com`;
  // Random per run and never stored: mixed case and digits to satisfy the sign-up rules.
  const password = [randomUUID(), randomUUID().toUpperCase()].join('-');
  const response = await request.post(`${coreUri}/recipe/signup`, {
    headers: coreHeaders,
    data: { email, password },
  });
  const body = (await response.json()) as { user?: { id?: string } };
  expect(body.user?.id, 'the test account was created').toBeTruthy();
  return { email, password, userId: body.user?.id ?? '' };
};

const sessionCount = async (request: APIRequestContext, userId: string) => {
  const response = await request.get(`${coreUri}/recipe/session/user`, {
    headers: coreHeaders,
    params: { userId },
  });
  const body = (await response.json()) as { sessionHandles?: string[] };
  return body.sessionHandles?.length ?? -1;
};

/** The password step only, which is where a session first exists. */
const passwordStep = async (page: Page, email: string, password: string) => {
  const response = await page.request.post('/api/auth/signin', {
    headers: { rid: 'emailpassword', 'st-auth-mode': 'cookie' },
    data: {
      formFields: [
        { id: 'email', value: email },
        { id: 'password', value: password },
      ],
    },
  });
  expect(response.status(), 'password step').toBe(200);
};

test.describe('ending a session', () => {
  test.skip(!isLocalRun, 'needs the local build and its local core');

  test('ends a session left by a test that stopped before the code step', async ({
    page,
    request,
  }) => {
    const account = await createAccount(request);
    await passwordStep(page, account.email, account.password);
    expect(await sessionCount(request, account.userId)).toBe(1);

    await endSession(page);

    expect(await sessionCount(request, account.userId)).toBe(0);
  });

  test('ends a session whose access cookie is already gone', async ({ page, request }) => {
    const account = await createAccount(request);
    await passwordStep(page, account.email, account.password);
    await page.context().clearCookies({ name: 'sAccessToken' });
    expect(await sessionCount(request, account.userId)).toBe(1);

    await endSession(page);

    expect(await sessionCount(request, account.userId)).toBe(0);
  });

  test('does nothing when no session was opened', async ({ page }) => {
    await endSession(page);

    expect(page.url()).toBe('about:blank');
  });
});

test.describe('a throttled sign-out', () => {
  const answer = (status: number, retryAfter?: string) => ({
    status: () => status,
    headers: (): Record<string, string> => (retryAfter ? { 'retry-after': retryAfter } : {}),
  });

  test('waits as long as it is told to, then sends again', async () => {
    const answers = [answer(429, '7'), answer(200)];
    const waits: number[] = [];
    let sent = 0;

    const final = await sendPastThrottle(
      async () => answers[sent++],
      async (ms) => {
        waits.push(ms);
      }
    );

    expect(final.status()).toBe(200);
    expect(sent).toBe(2);
    expect(waits).toEqual([7000]);
  });

  test('stops after a bounded number of attempts', async () => {
    let sent = 0;

    const final = await sendPastThrottle(
      async () => {
        sent += 1;
        return answer(429, '1');
      },
      async () => {}
    );

    expect(final.status()).toBe(429);
    expect(sent).toBe(3);
  });

  test('sends once when it is not throttled', async () => {
    let sent = 0;

    await sendPastThrottle(async () => {
      sent += 1;
      return answer(200);
    });

    expect(sent).toBe(1);
  });

  test('bounds the wait and survives a missing or unreadable header', () => {
    expect(throttleWaitMs('30')).toBe(30_000);
    expect(throttleWaitMs('600')).toBe(65_000);
    expect(throttleWaitMs(undefined)).toBe(1000);
    expect(throttleWaitMs('soon')).toBe(1000);
    expect(throttleWaitMs('0')).toBe(1000);
  });
});
