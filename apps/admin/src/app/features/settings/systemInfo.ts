import { systemInfoRows } from '@/app/lib/native';

export interface SystemInfoRow {
  label: string;
  value: string;
}

/** Returns just the host of a connection URI, or a dash if it can't be parsed. */
export function maskCoreHost(uri: string | undefined): string {
  if (!uri) return '—';
  try {
    return new URL(uri).host || '—';
  } catch {
    return '—';
  }
}

export interface SystemInfoInput {
  nodeEnv: string | undefined;
  buildSha: string | undefined;
  apiConfigured: boolean;
  coreHost: string;
}

/** Builds the read-only rows shown in the Settings → System card. */
export function buildSystemInfo({
  nodeEnv = '',
  buildSha = '',
  apiConfigured,
  coreHost,
}: SystemInfoInput): SystemInfoRow[] {
  const rows = systemInfoRows(Boolean(nodeEnv), Boolean(buildSha), Boolean(apiConfigured));
  return rows.map((row) => {
    const { label } = row;
    switch (row.source) {
      case 'environment':
        return { label, value: nodeEnv };
      case 'build':
        return { label, value: buildSha.slice(0, row.value) };
      case 'host':
        return { label, value: coreHost };
      case 'text':
        return { label, value: row.value };
    }
  });
}
