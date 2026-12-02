import type { Environment } from '../types'

/**
 * Keep a restored selection while environments are still hydrating, then
 * validate it against the authoritative local environment list.
 */
export function resolveActiveEnvironmentId(
  activeEnvironmentId: string | null,
  environments: Environment[],
  environmentsLoaded: boolean
): string | null {
  if (!environmentsLoaded) return activeEnvironmentId
  return environments.some(environment => environment.id === activeEnvironmentId)
    ? activeEnvironmentId
    : null
}
