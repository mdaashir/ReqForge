import { create } from 'zustand'
import { persist } from 'zustand/middleware'
import type { Environment } from '../types'
import { resolveActiveEnvironmentId } from './environmentSelection'

interface EnvironmentState {
  environments: Environment[]
  activeEnvironmentId: string | null
  environmentsLoaded: boolean

  setEnvironments: (environments: Environment[]) => void
  addEnvironment: (environment: Environment) => void
  updateEnvironment: (id: string, updates: Partial<Environment>) => void
  removeEnvironment: (id: string) => void
  setActiveEnvironment: (id: string | null) => void
  getActiveEnvironment: () => Environment | undefined
  getVariable: (key: string) => string | undefined
  setVariable: (envId: string, key: string, value: string) => void
}

export const useEnvironmentStore = create<EnvironmentState>()(
  persist<EnvironmentState, [], [], Pick<EnvironmentState, 'activeEnvironmentId'>>(
    (set, get) => ({
      environments: [],
      activeEnvironmentId: null,
      environmentsLoaded: false,

      setEnvironments: (environments) =>
        set((state) => ({
          environments,
          environmentsLoaded: true,
          activeEnvironmentId: resolveActiveEnvironmentId(
            state.activeEnvironmentId,
            environments,
            true
          ),
        })),

      addEnvironment: (environment) =>
        set((state) => ({ environments: [...state.environments, environment] })),

      updateEnvironment: (id, updates) =>
        set((state) => ({
          environments: state.environments.map((env) =>
            env.id === id ? { ...env, ...updates } : env
          ),
        })),

      removeEnvironment: (id) =>
        set((state) => ({
          environments: state.environments.filter((env) => env.id !== id),
          activeEnvironmentId:
            state.activeEnvironmentId === id ? null : state.activeEnvironmentId,
        })),

      setActiveEnvironment: (id) =>
        set((state) => ({
          activeEnvironmentId: resolveActiveEnvironmentId(
            id,
            state.environments,
            state.environmentsLoaded
          ),
        })),

      getActiveEnvironment: () => {
        const { environments, activeEnvironmentId } = get()
        return environments.find((env) => env.id === activeEnvironmentId)
      },

      getVariable: (key) => {
        const env = get().getActiveEnvironment()
        if (!env) return undefined
        const variable = env.variables.find((v) => v.enabled && v.key === key)
        return variable?.value
      },

      setVariable: (envId, key, value) =>
        set((state) => ({
          environments: state.environments.map((env) =>
            env.id === envId
              ? {
                  ...env,
                  variables: env.variables.map((v) =>
                    v.key === key ? { ...v, value } : v
                  ),
                }
              : env
          ),
        })),
    }),
    {
      name: 'reqforge-environment-selection',
      version: 1,
      partialize: (state) => ({ activeEnvironmentId: state.activeEnvironmentId }),
    }
  )
)
