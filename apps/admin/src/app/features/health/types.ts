export type ServiceStatus = 'ok' | 'error';

export interface HealthCheck {
  status: ServiceStatus;
  latencyMs: number;
  error?: string;
}

export interface MemorySnapshot {
  rssmb: number;
  heapUsedMb: number;
  heapTotalMb: number;
}

export interface ContactIntakeHealth {
  keyConfigured: boolean;
  newestSubmissionAt: Date | null | 'unavailable';
}

export interface ConsentIntakeHealth {
  keyConfigured: boolean;
}

export interface SystemHealth {
  supertokens: HealthCheck;
  contactIntake: ContactIntakeHealth;
  consentIntake: ConsentIntakeHealth;
  totalUsers: number;
  adminCount: number;
  memory: MemorySnapshot;
  uptimeSec: number;
  nodeVersion: string;
  env: string;
  buildSha: string;
}
