import { expect, test, type Page } from '@playwright/test';
import { totp } from './totp';

/**
 * Sign-in plumbing for the specs that use a real credential.
 *
 * Every super admin is required to hold a TOTP device, so reaching the dashboard
 * takes three secrets, not two. That means CI holds both factors for an account
 * the panel grants a single, ungranulated `superadmin` role to - there is no
 * lesser role to fall back on. Treat these values accordingly: never echo them,
 * never let an artifact capture them.
 */

/**
 * `/auth`, not `/sign-in`. Ten places in the app redirect here - proxy.ts,
 * the dashboard layout, requireSuperAdmin, the forbidden page - and `/sign-in`
 * appears nowhere in the source. The existing smoke spec asserted `/sign-in`
 * and was simply wrong; nothing caught it because no workflow ran it.
 */
export const SIGN_IN_PATH = '/auth';

/** Where the panel can legitimately land a signed-in super admin. */
export const DASHBOARD_ROUTE_PATTERN = /^\/(dashboard|users|organizations|admins)(\/|$|\?)/;

type RequiredName = 'SA_E2E_EMAIL' | 'SA_E2E_PASSWORD' | 'SA_E2E_TOTP_SECRET';

export const getRequiredEnv = (name: RequiredName): string => {
  const value = process.env[name]?.trim();
  test.skip(!value, `${name} is required to run this spec`);
  return value ?? '';
};

const STEP_SECONDS = 30;

/**
 * A code generated in the last breath of its window is frequently rejected: the
 * form submit, the network hop and the core's own check land in the next step.
 * Waiting for a fresh window costs a few seconds and removes a flake that would
 * otherwise be blamed on the app.
 */
export const freshTotp = async (secret: string): Promise<string> => {
  const secondsIntoStep = Math.floor(Date.now() / 1000) % STEP_SECONDS;
  const remaining = STEP_SECONDS - secondsIntoStep;
  if (remaining < 5) {
    await new Promise((resolve) => setTimeout(resolve, remaining * 1000 + 500));
  }
  return totp(secret);
};

/** Fills and submits the SuperTokens email/password form. */
export const submitSignIn = async (page: Page, email: string, password: string) => {
  // The sign-in form is this app's own, not the prebuilt UI, and its
  // FloatingField sets id/type/autoComplete but NO name attribute - so
  // `input[name="email"]`, copied from the sibling repo, matches nothing here.
  const emailInput = page.locator('#auth-signin-email');
  const passwordInput = page.locator('#auth-signin-password');

  await expect(emailInput).toBeVisible({ timeout: 30_000 });
  await emailInput.fill(email);
  await passwordInput.fill(password);

  await page.getByRole('button', { name: /^sign in$/i }).click();
};

/**
 * Completes the mandatory TOTP challenge.
 *
 * The prebuilt UI renders one code field; locating it by its own input rather
 * than a label keeps this working across the copy changes SuperTokens makes
 * between releases. If the field never appears the failure names what was on
 * screen, because "timed out waiting for a selector" on an auth screen is
 * indistinguishable from a genuine auth outage.
 */
export const submitTotp = async (page: Page, secret: string) => {
  // The MFA screens ARE the prebuilt UI (TOTPPreBuiltUI), which renders the
  // code field as id="totp" with autocomplete="one-time-code".
  const codeField = page.locator('#totp, input[autocomplete="one-time-code"]').first();

  try {
    await expect(codeField).toBeVisible({ timeout: 30_000 });
  } catch {
    const heading = await page
      .locator('h1, h2, h3')
      .first()
      .textContent()
      .catch(() => null);
    throw new Error(
      `No TOTP field appeared at ${new URL(page.url()).pathname}. ` +
        `Heading on screen: ${heading ?? '(none)'}. ` +
        `If the account has no enrolled device this is an enrolment screen, not a code screen.`
    );
  }

  await codeField.fill(await freshTotp(secret));
  await page.getByRole('button', { name: /continue|verify|submit/i }).click();
};

export const waitForRouteAwayFrom = async (page: Page, fromPath: string) => {
  await expect.poll(() => new URL(page.url()).pathname, { timeout: 60_000 }).not.toBe(fromPath);
};

const SESSION_HEADERS = { rid: 'session', 'st-auth-mode': 'cookie' };

/** The auth endpoints share one request budget per minute, so no wait is longer. */
const MAX_THROTTLE_WAIT_MS = 65_000;

/** How long a throttled answer asks the caller to wait, bounded. */
export const throttleWaitMs = (retryAfter: string | undefined): number => {
  const seconds = Number(retryAfter);
  const asked = Number.isFinite(seconds) && seconds > 0 ? seconds * 1000 : 1000;
  return Math.min(asked, MAX_THROTTLE_WAIT_MS);
};

type Answer = { status(): number; headers(): Record<string, string> };

const sleep = (ms: number) => new Promise<void>((resolve) => setTimeout(resolve, ms));

/**
 * Sends again after each throttled answer, a bounded number of times.
 *
 * A test that fails while sign-in is being throttled still has a session to end,
 * and the request that ends it meets the same throttle. Giving up there would
 * leave exactly the session this cleanup exists for.
 */
export const sendPastThrottle = async <T extends Answer>(
  send: () => Promise<T>,
  wait: (ms: number) => Promise<void> = sleep,
  attempts = 3
): Promise<T> => {
  let answer = await send();
  for (let attempt = 1; attempt < attempts && answer.status() === 429; attempt += 1) {
    await wait(throttleWaitMs(answer.headers()['retry-after']));
    answer = await send();
  }
  return answer;
};

/**
 * Ends the session a spec opened, on the server as well as in the browser.
 *
 * A browser context that is thrown away takes its cookies with it and leaves
 * the session itself alive until it expires. Every signed-in spec ends here so
 * a run leaves nothing behind. It runs after a failed test too, including one
 * that stopped between the password and the code, where a session already
 * exists.
 */
export const endSession = async (page: Page) => {
  const cookies = await page.context().cookies();
  const refresh = cookies.find((cookie) => cookie.name === 'sRefreshToken');
  const hasAccess = cookies.some((cookie) => cookie.name === 'sAccessToken');
  if (!refresh && !hasAccess) return;

  if (!hasAccess) {
    // Only the renewing half is left. Renew first, so there is a session for
    // sign-out to end rather than nothing it recognises.
    await sendPastThrottle(() =>
      page.request.post('/api/auth/session/refresh', { headers: SESSION_HEADERS })
    );
  }

  const response = await sendPastThrottle(() =>
    page.request.post('/api/auth/signout', { headers: SESSION_HEADERS })
  );
  expect(response.status(), 'sign-out response').toBe(200);
  expect(await response.json(), 'sign-out result').toEqual({ status: 'OK' });

  // Cleared cookies say nothing about the server. Presenting the old session
  // again and having it refused does.
  if (refresh) {
    const replay = await sendPastThrottle(() =>
      page.request.post('/api/auth/session/refresh', {
        headers: { ...SESSION_HEADERS, cookie: `sRefreshToken=${refresh.value}` },
      })
    );
    expect(replay.status(), 'a session that was ended must not renew').toBe(401);
  }

  await page.goto('/dashboard', { waitUntil: 'domcontentloaded' });
  await expect.poll(() => new URL(page.url()).pathname, { timeout: 30_000 }).toBe(SIGN_IN_PATH);
};
