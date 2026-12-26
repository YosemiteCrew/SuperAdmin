import 'server-only';

import { serverEnv } from '@/app/config/env.server';
import { socialConfigMissing, socialConfigReady } from '@/app/lib/native';

import { parseKey, SecretKeyError } from './secrets';

/** Credentials for one network, plus the shared key that seals its tokens. */
export interface TikTokConfig {
  clientKey: string;
  clientSecret: string;
  redirectUri: string;
  tokenKey: Buffer;
}

export interface InstagramConfig {
  appId: string;
  appSecret: string;
  redirectUri: string;
  tokenKey: Buffer;
}

/** Retained for callers that only need the sealing key. */
export type SocialConfig = TikTokConfig;

type Fields = [string | null, string | null, string | null];
type Inputs = [...Fields, string | null];

function ready(inputs: Inputs): inputs is [string, string, string, string] {
  const [first, second, redirect, key] = inputs;
  return socialConfigReady([Boolean(first), Boolean(second), Boolean(redirect)], Boolean(key));
}

// Diagnostics check the shared setting even when other fields are absent.
function inspectKey(value: string | null): value is string {
  return socialConfigReady(null, Boolean(value));
}

function keyProblem(): string | null {
  if (!inspectKey(serverEnv.socialTokenKey)) return '';
  try {
    parseKey(serverEnv.socialTokenKey);
    return null;
  } catch (error) {
    return error instanceof SecretKeyError ? `: ${error.message}` : '';
  }
}

function collectMissing(
  network: 'tiktok' | 'instagram',
  [first, second, redirect]: Fields
): string[] {
  const problem = keyProblem();
  const missing = socialConfigMissing(
    network,
    [Boolean(first), Boolean(second), Boolean(redirect)],
    problem === null
  );
  if (problem) missing[missing.length - 1] += problem;
  return missing;
}

export function missingTikTokEnv(): string[] {
  return collectMissing('tiktok', [
    serverEnv.tiktokClientKey,
    serverEnv.tiktokClientSecret,
    serverEnv.tiktokRedirectUri,
  ]);
}

export function missingInstagramEnv(): string[] {
  return collectMissing('instagram', [
    serverEnv.instagramAppId,
    serverEnv.instagramAppSecret,
    serverEnv.instagramRedirectUri,
  ]);
}

export function getTikTokConfig(): TikTokConfig | null {
  const inputs: Inputs = [
    serverEnv.tiktokClientKey,
    serverEnv.tiktokClientSecret,
    serverEnv.tiktokRedirectUri,
    serverEnv.socialTokenKey,
  ];
  if (!ready(inputs)) return null;
  const [clientKey, clientSecret, redirectUri, key] = inputs;
  try {
    return { clientKey, clientSecret, redirectUri, tokenKey: parseKey(key) };
  } catch {
    return null;
  }
}

export function getInstagramConfig(): InstagramConfig | null {
  const inputs: Inputs = [
    serverEnv.instagramAppId,
    serverEnv.instagramAppSecret,
    serverEnv.instagramRedirectUri,
    serverEnv.socialTokenKey,
  ];
  if (!ready(inputs)) return null;
  const [appId, appSecret, redirectUri, key] = inputs;
  try {
    return { appId, appSecret, redirectUri, tokenKey: parseKey(key) };
  } catch {
    return null;
  }
}
