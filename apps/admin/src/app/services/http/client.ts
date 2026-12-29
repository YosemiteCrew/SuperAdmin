import { config } from '@/app/config';
import { platformErrorPrefix, platformRequest } from '@/app/lib/native';

type RequestConfig = {
  headers?: Record<string, string>;
  signal?: AbortSignal;
  /**
   * Overrides the default platform backend for this one call, so a caller can
   * target a specific environment. Omit to use `config.api.baseUrl`.
   */
  baseUrl?: string;
};

async function request<T>(
  verb: Parameters<typeof platformRequest>[0],
  url: string,
  body?: unknown,
  requestConfig?: RequestConfig
): Promise<{ data: T; status: number }> {
  const controller = new AbortController();
  const timer = setTimeout(() => controller.abort(), config.api.timeout);

  try {
    const override = requestConfig?.baseUrl;
    const plan = platformRequest(verb, override != null, body !== undefined);
    const baseUrl = plan.useDefault ? config.api.baseUrl : override;
    const response = await fetch(`${baseUrl}${url}`, {
      method: plan.method,
      headers: {
        'Content-Type': plan.contentType,
        ...requestConfig?.headers,
      },
      body: plan.serialize ? JSON.stringify(body) : undefined,
      signal: requestConfig?.signal ?? controller.signal,
    });

    const error = platformErrorPrefix(Boolean(response.ok));
    if (error !== undefined) {
      throw new Error(`${error}${response.status}`);
    }

    const data: T = await response.json();
    return { data, status: response.status };
  } finally {
    clearTimeout(timer);
  }
}

export const httpClient = {
  get: <T>(url: string, cfg?: RequestConfig) => request<T>('get', url, undefined, cfg),
  post: <T>(url: string, body?: unknown, cfg?: RequestConfig) => request<T>('post', url, body, cfg),
  put: <T>(url: string, body?: unknown, cfg?: RequestConfig) => request<T>('put', url, body, cfg),
  patch: <T>(url: string, body?: unknown, cfg?: RequestConfig) =>
    request<T>('patch', url, body, cfg),
  delete: <T>(url: string, cfg?: RequestConfig) => request<T>('delete', url, undefined, cfg),
};
