import 'server-only';

import UserMetadataNode from 'supertokens-node/recipe/usermetadata';
import type { JSONObject } from 'supertokens-node/types';

import { ensureSuperTokensInit } from '@/app/config/backend';
import { logger } from '@/app/lib/logger';
import {
  socialDurationMs,
  socialKeepAfterFailure,
  socialRenewal,
  socialReplace,
  socialStored,
  socialValid,
} from '@/app/lib/native';

import type { InstagramConfig, TikTokConfig } from './config';
import { refreshLongLived } from './instagram';
import { seal, unseal } from './secrets';
import { refreshAccessToken } from './tiktok';
import type {
  InstagramConnection,
  InstagramConnectionSummary,
  TikTokConnection,
  TikTokConnectionSummary,
} from './types';

// Like the audit log, the connection lives in SuperTokens UserMetadata under a
// reserved non-user id — UserMetadata does not require the id to belong to a real
// user, which keeps the panel free of a second datastore. The value is a sealed
// blob, never readable JSON: see secrets.ts for why.
const SOCIAL_STORE_ID = 'superadmin:social-poster';
const TIKTOK_KEY = 'tiktok';
const INSTAGRAM_KEY = 'instagram';

type Provider = typeof TIKTOK_KEY | typeof INSTAGRAM_KEY;

function isConnection(key: 'tiktok', value: unknown): value is TikTokConnection;
function isConnection(key: 'instagram', value: unknown): value is InstagramConnection;
function isConnection(key: Provider, value: unknown): boolean {
  if (typeof value !== 'object' || value === null) return false;
  const fields = value as Record<string, unknown>;
  return socialValid(key, (name) => typeof fields[name]);
}

function durationMs(seconds: number): number {
  // Keep multiplication's numeric coercion and errors for malformed responses.
  return socialDurationMs(seconds * 1);
}

function rotated(
  key: Provider,
  field: 'accessToken' | 'refreshToken' | 'scope',
  value: string,
  previous: () => string
): string {
  return socialReplace(key, field, Boolean(value)) ? value : previous();
}

async function readStored(key: string): Promise<unknown> {
  ensureSuperTokensInit();
  const { metadata } = await UserMetadataNode.getUserMetadata(SOCIAL_STORE_ID);
  return metadata[key];
}

async function readSealed(key: string): Promise<string | null> {
  const raw = await readStored(key);
  const length = typeof raw === 'string' ? raw.length : 0;
  return socialStored(false, raw == null, length) ? (raw as string) : null;
}

async function writeSealed(key: string, sealed: string | null): Promise<void> {
  ensureSuperTokensInit();
  // updateUserMetadata merges at the root, so writing this one key leaves any
  // other key in this store untouched - which is exactly what keeps the TikTok
  // and Instagram connections from clobbering each other. null clears it.
  await UserMetadataNode.updateUserMetadata(SOCIAL_STORE_ID, {
    [key]: sealed,
  } as unknown as JSONObject);
}

/** The stored connection, or null when absent, unsealable or malformed. */
export async function readConnection(config: TikTokConfig): Promise<TikTokConnection | null> {
  try {
    const sealed = await readSealed(TIKTOK_KEY);
    if (!sealed) return null;
    const plaintext = unseal(sealed, config.tokenKey);
    if (!plaintext) {
      // Almost always means SOCIAL_TOKEN_KEY was rotated or changed. There is no
      // recovery beyond reconnecting, so surface it rather than failing silently.
      logger.warn('Stored TikTok connection could not be decrypted; reconnect required');
      return null;
    }
    const parsed: unknown = JSON.parse(plaintext);
    return isConnection(TIKTOK_KEY, parsed) ? parsed : null;
  } catch (error) {
    logger.error('Failed to read TikTok connection', {
      error: error instanceof Error ? error.message : String(error),
    });
    return null;
  }
}

export async function writeConnection(
  config: TikTokConfig,
  connection: TikTokConnection
): Promise<void> {
  await writeSealed(TIKTOK_KEY, seal(JSON.stringify(connection), config.tokenKey));
}

async function clearSealed(key: string): Promise<boolean> {
  const raw = await readStored(key);
  if (!socialStored(true, raw == null, 0)) return false;
  await writeSealed(key, null);
  return true;
}

export async function clearConnection(): Promise<boolean> {
  return clearSealed(TIKTOK_KEY);
}

/**
 * Strips the secrets so the connection can cross into a client component. Built
 * field-by-field rather than by omitting keys, so a field added to
 * TikTokConnection later has to be named here before it can ever be serialised
 * to the browser.
 */
export function toSummary(connection: TikTokConnection): TikTokConnectionSummary {
  return {
    openId: connection.openId,
    displayName: connection.displayName,
    scope: connection.scope,
    expiresAt: connection.expiresAt,
    refreshExpiresAt: connection.refreshExpiresAt,
    connectedAt: connection.connectedAt,
    connectedByEmail: connection.connectedByEmail,
  };
}

/**
 * A connection whose access token is valid right now, refreshing and persisting
 * it first if it is close to expiry. Returns null when there is no connection or
 * the refresh token itself has expired — both mean the admin must reconnect.
 */
export async function getUsableConnection(
  config: TikTokConfig,
  now = Date.now()
): Promise<TikTokConnection | null> {
  const connection = await readConnection(config);
  if (!connection) return null;
  const plan = socialRenewal(
    TIKTOK_KEY,
    connection.expiresAt - now,
    (deadline) => connection[deadline] <= now
  );
  if (plan === 'keep') return connection;
  if (plan === 'reconnect') {
    logger.warn('TikTok refresh token has expired; reconnect required');
    return null;
  }

  try {
    const tokens = await refreshAccessToken({
      clientKey: config.clientKey,
      clientSecret: config.clientSecret,
      refreshToken: connection.refreshToken,
    });
    const refreshed: TikTokConnection = {
      ...connection,
      accessToken: rotated(
        TIKTOK_KEY,
        'accessToken',
        tokens.accessToken,
        () => connection.accessToken
      ),
      // TikTok rotates the refresh token on every refresh; keeping the old one
      // would strand the connection at the next renewal.
      refreshToken: rotated(
        TIKTOK_KEY,
        'refreshToken',
        tokens.refreshToken,
        () => connection.refreshToken
      ),
      expiresAt: now + durationMs(tokens.expiresIn),
      refreshExpiresAt: now + durationMs(tokens.refreshExpiresIn),
      scope: rotated(TIKTOK_KEY, 'scope', tokens.scope, () => connection.scope),
    };
    await writeConnection(config, refreshed);
    return refreshed;
  } catch (error) {
    logger.error('Failed to refresh the TikTok access token', {
      error: error instanceof Error ? error.message : String(error),
    });
    return socialKeepAfterFailure(TIKTOK_KEY) ? connection : null;
  }
}

/** The stored Instagram connection, or null when absent, unsealable or malformed. */
export async function readInstagramConnection(
  config: InstagramConfig
): Promise<InstagramConnection | null> {
  try {
    const sealed = await readSealed(INSTAGRAM_KEY);
    if (!sealed) return null;
    const plaintext = unseal(sealed, config.tokenKey);
    if (!plaintext) {
      logger.warn('Stored Instagram connection could not be decrypted; reconnect required');
      return null;
    }
    const parsed: unknown = JSON.parse(plaintext);
    return isConnection(INSTAGRAM_KEY, parsed) ? parsed : null;
  } catch (error) {
    logger.error('Failed to read Instagram connection', {
      error: error instanceof Error ? error.message : String(error),
    });
    return null;
  }
}

export async function writeInstagramConnection(
  config: InstagramConfig,
  connection: InstagramConnection
): Promise<void> {
  await writeSealed(INSTAGRAM_KEY, seal(JSON.stringify(connection), config.tokenKey));
}

export async function clearInstagramConnection(): Promise<boolean> {
  return clearSealed(INSTAGRAM_KEY);
}

/** Built field-by-field so a new secret cannot reach the browser by accident. */
export function toInstagramSummary(connection: InstagramConnection): InstagramConnectionSummary {
  return {
    userId: connection.userId,
    username: connection.username,
    expiresAt: connection.expiresAt,
    connectedAt: connection.connectedAt,
    connectedByEmail: connection.connectedByEmail,
  };
}

/**
 * An Instagram token that is valid right now. Unlike TikTok there is no refresh
 * token: a long-lived token renews ITSELF while still valid, so once it lapses
 * there is nothing to renew from and the admin has to reconnect. That is why the
 * margin here is a week rather than five minutes.
 */
export async function getUsableInstagramConnection(
  config: InstagramConfig,
  now = Date.now()
): Promise<InstagramConnection | null> {
  const connection = await readInstagramConnection(config);
  if (!connection) return null;
  const plan = socialRenewal(
    INSTAGRAM_KEY,
    connection.expiresAt - now,
    (deadline) => connection[deadline] <= now
  );
  if (plan === 'keep') return connection;
  if (plan === 'reconnect') {
    logger.warn('Instagram token has expired; reconnect required');
    return null;
  }

  try {
    const tokens = await refreshLongLived(connection.accessToken);
    const refreshed: InstagramConnection = {
      ...connection,
      accessToken: rotated(
        INSTAGRAM_KEY,
        'accessToken',
        tokens.accessToken,
        () => connection.accessToken
      ),
      expiresAt: now + durationMs(tokens.expiresIn),
    };
    await writeInstagramConnection(config, refreshed);
    return refreshed;
  } catch (error) {
    logger.error('Failed to refresh the Instagram access token', {
      error: error instanceof Error ? error.message : String(error),
    });
    // The existing token is still valid for up to the margin, so the caller can
    // keep posting today even though renewal failed.
    return socialKeepAfterFailure(INSTAGRAM_KEY) ? connection : null;
  }
}
