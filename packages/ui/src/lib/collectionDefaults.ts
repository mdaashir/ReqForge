import type { AuthConfig, Collection, KeyValue, Request } from '../types'

export interface ResolvedCollectionDefaults {
  auth?: AuthConfig
  headers: KeyValue[]
  variables: Record<string, string>
}

export function resolveCollectionDefaults(
  collection: Pick<Collection, 'auth' | 'headers' | 'variables'> | null,
  requestAuth: AuthConfig | undefined,
  environmentVariables: Record<string, string>
): ResolvedCollectionDefaults {
  const variables: Record<string, string> = {}
  for (const variable of collection?.variables ?? []) {
    if (variable.enabled) variables[variable.key] = variable.value
  }
  Object.assign(variables, environmentVariables)

  return {
    auth: requestAuth ?? collection?.auth,
    headers: (collection?.headers ?? []).filter(header => header.enabled),
    variables,
  }
}

export function mergeCollectionHeaders(
  collectionHeaders: KeyValue[],
  requestHeaders: KeyValue[]
): KeyValue[] {
  const requestKeys = new Set(requestHeaders.map(header => header.key.toLowerCase()))
  const defaults = collectionHeaders.filter(
    header => header.enabled && !requestKeys.has(header.key.toLowerCase())
  )
  return [...defaults, ...requestHeaders]
}

export interface CoreAuthPayload {
  auth_type: AuthConfig['type']
  config: Record<string, string>
}

export function resolveRequestAuth(
  request: Pick<Request, 'auth'>,
  collectionDefaults: Pick<ResolvedCollectionDefaults, 'auth'> | null
): CoreAuthPayload | null {
  const auth = request.auth ?? collectionDefaults?.auth
  return auth ? { auth_type: auth.type, config: auth.config } : null
}
