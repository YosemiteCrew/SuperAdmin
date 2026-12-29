import 'server-only';
import { createHash } from 'node:crypto';

import {
  buildPlausibilityState as nativeBuildPlausibilityState,
  getStatusDetail as nativeGetStatusDetail,
  mapProbabilityToStatus as nativeMapProbabilityToStatus,
  organizationEvaluation,
  websiteProbability,
  parsePlausibilityAnswer as nativeParsePlausibilityAnswer,
} from '@/app/lib/native';

/**
 * One answer as the System One API returns it. The fields present depend on the
 * question's primitive (`noul` carries a probability, `score` a position on the
 * level number line), so every field is read defensively and an unusable answer
 * is treated as no answer at all.
 */
interface TypeSafeAnswer {
  type?: string;
  noul?: unknown;
  score?: unknown;
  probabilities?: unknown;
}

interface TypeSafeResponse {
  model: string;
  answers: Record<string, TypeSafeAnswer>;
  usage: { input_tokens: number; output_tokens: number };
}

interface CorroborationState {
  businessName: string;
  finalUrl: string;
  pageText: string;
}

const TYPE_SAFE_API_URL = 'https://api.typesafe.ai/v1/systemone';
const evaluation = organizationEvaluation();
export const WEBSITE_CACHE_TTL_SECONDS = evaluation.cacheSeconds;

/** Input and output tokens and the round trip that produced one judgment. */
export interface JudgmentUsage {
  inputTokens: number;
  outputTokens: number;
  latencyMs: number;
}

/**
 * The single outbound path for every judgment. Fails open: a missing key, a
 * non-OK response, a timeout or a transport error all return `null`, and each
 * caller then degrades to the behaviour it had before its judgment existed.
 */
async function postQuestion(
  { id, question }: typeof evaluation.website,
  state: unknown
): Promise<{ answer: TypeSafeAnswer | undefined; usage: JudgmentUsage } | null> {
  const apiKey = process.env.TYPE_SAFE_API_KEY;
  if (!apiKey) {
    return null;
  }

  const body = {
    model: evaluation.model,
    state: state,
    questions: { [id]: question },
  };

  const controller = new AbortController();
  const timeoutId = setTimeout(() => controller.abort(), evaluation.timeoutMs);
  const startedAt = Date.now();

  try {
    const response = await fetch(TYPE_SAFE_API_URL, {
      method: 'POST',
      headers: {
        'Content-Type': 'application/json',
        Authorization: `Bearer ${apiKey}`,
      },
      body: JSON.stringify(body),
      signal: controller.signal,
    });

    if (!response.ok) {
      return null;
    }

    const data: TypeSafeResponse = await response.json();
    return {
      answer: data.answers?.[id],
      usage: {
        inputTokens: typeof data.usage?.input_tokens === 'number' ? data.usage.input_tokens : 0,
        outputTokens: typeof data.usage?.output_tokens === 'number' ? data.usage.output_tokens : 0,
        latencyMs: Date.now() - startedAt,
      },
    };
  } catch {
    return null;
  } finally {
    clearTimeout(timeoutId);
  }
}

async function callTypeSafe(state: CorroborationState): Promise<number | null> {
  const result = await postQuestion(evaluation.website, state);
  const answer = result?.answer;
  return answer?.type === 'noul' ? websiteProbability(answer.noul) : null;
}

function normaliseWebsiteUrl(raw: string): string {
  try {
    const url = new URL(raw);
    url.hash = '';
    if (url.pathname === '/') url.pathname = '';
    return url.toString();
  } catch {
    return raw.trim();
  }
}

async function requestOfficialSite(state: CorroborationState): Promise<number> {
  const probability = await callTypeSafe(state);
  if (probability === null) throw new Error('website judgment unavailable');
  return probability;
}

export async function judgeOfficialSite(
  businessName: string,
  finalUrl: string,
  pageText: string
): Promise<number | null> {
  if (!process.env.TYPE_SAFE_API_KEY) return null;

  const truncatedText = pageText.slice(0, evaluation.websiteLimit);
  const state: CorroborationState = {
    businessName,
    finalUrl,
    pageText: truncatedText,
  };

  try {
    const { unstable_cache } = await import('next/cache');
    const readCached = unstable_cache(
      () => requestOfficialSite(state),
      [
        'organization-official-website',
        normaliseWebsiteUrl(finalUrl),
        businessName.trim().toLowerCase(),
      ],
      { revalidate: WEBSITE_CACHE_TTL_SECONDS }
    );
    return await readCached();
  } catch {
    return null;
  }
}

export function mapProbabilityToStatus(
  probability: number,
  passThreshold: number = evaluation.pass,
  warnThreshold: number = evaluation.warn
): 'pass' | 'warn' | 'fail' {
  return nativeMapProbabilityToStatus(
    probability,
    passThreshold,
    warnThreshold,
    (threshold) => probability >= threshold
  );
}

export function getStatusDetail(status: 'pass' | 'warn' | 'fail'): string {
  return nativeGetStatusDetail(status);
}

export const CORROBORATION_THRESHOLDS = {
  PASS: evaluation.pass,
  WARN: evaluation.warn,
} as const;

/**
 * Plausibility levels, weakest first. The index in this array is the level
 * number the API scores against, so the order is part of the contract.
 */
export const PLAUSIBILITY_LEVELS = evaluation.levels;

export type PlausibilityLevel = (typeof PLAUSIBILITY_LEVELS)[number];

/**
 * The only fields the plausibility judgment is allowed to see.
 *
 * `taxId`, `phoneNo`, `address.addressLine`, `address.postalCode`,
 * `DUNSNumber`, ratings, member data and everything about the operator are
 * deliberately absent. A sole trader's tax identifier and street address are
 * personal data; the exclusion is the design, not an oversight, and
 * `plausibility payload` in the tests asserts it.
 */
export interface PlausibilityState {
  name: string;
  type: string | null;
  subType: string | null;
  website: string | null;
  city: string | null;
  country: string | null;
  healthAndSafetyCertNo: string | null;
  animalWelfareComplianceCertNo: string | null;
  fireAndEmergencyCertNo: string | null;
}

export interface PlausibilityJudgment {
  level: PlausibilityLevel;
  /** The probability the API gave the level that was chosen. */
  probability: number;
  usage: JudgmentUsage;
}

/** How long a judgment stays valid for an unchanged record. */
export const PLAUSIBILITY_CACHE_TTL_SECONDS = evaluation.cacheSeconds;

function trim(value: string | undefined): string | undefined {
  return value?.trim();
}

/** Builds the plausibility payload: exactly the nine identity fields, no more. */
export function buildPlausibilityState(org: {
  name: string;
  type?: string;
  subType?: string;
  website?: string;
  address?: { city?: string; country?: string };
  healthAndSafetyCertNo?: string;
  animalWelfareComplianceCertNo?: string;
  fireAndEmergencyCertNo?: string;
}): PlausibilityState {
  return nativeBuildPlausibilityState(
    org.name,
    (key) => trim(org[key]),
    (key) => trim(org.address?.[key])
  );
}

/**
 * Reads a score answer as a discrete level. `score` is a position on the level
 * number line and can land between levels, so it rounds to the nearest; the
 * probability reported alongside is that level's own probability.
 */
export function parsePlausibilityAnswer(
  answer: TypeSafeAnswer | undefined
): { level: PlausibilityLevel; probability: number } | null {
  return nativeParsePlausibilityAnswer(
    answer?.score,
    PLAUSIBILITY_LEVELS,
    () => answer?.probabilities
  );
}

async function requestDetailPlausibility(state: PlausibilityState): Promise<PlausibilityJudgment> {
  const result = await postQuestion(evaluation.detail, state);
  if (!result) throw new Error('plausibility judgment unavailable');
  const parsed = parsePlausibilityAnswer(result.answer);
  if (!parsed) throw new Error('plausibility judgment unavailable');
  return { ...parsed, usage: result.usage };
}

/**
 * Judges whether an organization's submitted details read as a real business or
 * as filler. Returns `null` on every failure path: unconfigured key, timeout,
 * transport error, or unusable answer; the caller then reports exactly the
 * checks and the level it reported before this judgment existed.
 */
export async function judgeDetailPlausibility(
  orgId: string,
  state: PlausibilityState
): Promise<PlausibilityJudgment | null> {
  if (!process.env.TYPE_SAFE_API_KEY) return null;

  try {
    const { unstable_cache } = await import('next/cache');
    const stateHash = createHash('sha256').update(JSON.stringify(state)).digest('hex');
    const readCached = unstable_cache(
      () => requestDetailPlausibility(state),
      ['organization-detail-plausibility', orgId, stateHash],
      { revalidate: PLAUSIBILITY_CACHE_TTL_SECONDS }
    );
    return await readCached();
  } catch {
    return null;
  }
}
