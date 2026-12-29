import { requestSignals } from '@/app/lib/native';

import type { RequestType } from '@/app/features/dataRequests/types';

/**
 * A deterministic reading of one contact submission: the kinds of data-subject
 * request its wording resembles, and the phrases that produced that reading.
 *
 * Every entry is advisory. Nothing here creates a DataRequest, starts the
 * statutory clock, or changes what is stored about the sender - it only puts a
 * marker in front of an operator, who decides. The phrases are returned so the
 * marker can show its own evidence rather than asking to be trusted.
 */
export interface DataRequestSignal {
  type: RequestType;
  /** What matched, as the sender wrote it (lowercased, whitespace collapsed). */
  phrases: string[];
}

export function detectDataRequestSignal(
  input: Readonly<{ subject?: string | null; message?: string | null }>
): DataRequestSignal[] {
  return requestSignals(input.subject ?? '', input.message ?? '');
}
