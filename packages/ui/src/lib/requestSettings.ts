import type { Request } from '../types'

export interface ResolvedRequestSettings {
  timeout_ms: number
  follow_redirects: boolean
  verify_ssl: boolean
}

export interface DefaultRequestSettings {
  defaultTimeoutMs: number
  followRedirects: boolean
  verifySsl: boolean
}

/** Prefer request-specific settings while inheriting unset values from defaults. */
export function resolveRequestSettings(
  request: Pick<Request, 'timeout' | 'followRedirects' | 'verifySSL'>,
  defaults: DefaultRequestSettings
): ResolvedRequestSettings {
  return {
    timeout_ms: request.timeout ?? defaults.defaultTimeoutMs,
    follow_redirects: request.followRedirects ?? defaults.followRedirects,
    verify_ssl: request.verifySSL ?? defaults.verifySsl,
  }
}
