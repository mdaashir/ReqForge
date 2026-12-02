import { useCallback } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useRequestStore, type CollectionRequestDefaults } from '../stores/requestStore'
import { useEnvironmentStore } from '../stores/environmentStore'
import { useSettingsStore } from '../stores/settingsStore'
import { resolveRequestSettings } from '../lib/requestSettings'
import { mergeCollectionHeaders, resolveCollectionDefaults, resolveRequestAuth } from '../lib/collectionDefaults'
import type { ApiResponse, Request } from '../types'

interface SendResult {
  success: boolean
  response?: ApiResponse
  error?: string
}

function resolveTemplate(template: string, variables: Record<string, string>): string {
  if (!template) return template
  return template.replace(/\{\{\s*([^}]+?)\s*\}\}/g, (_, key) => {
    const trimmed = key.trim()
    return variables[trimmed] !== undefined ? variables[trimmed] : `{{${key}}}`
  })
}

/**
 * Hook for sending HTTP requests through the Tauri IPC bridge to the Rust backend.
 *
 * Manages loading state, errors, and response data via the requestStore.
 */
export function useRequest() {
  const {
    request,
    response,
    loading,
    error,
    setRequest,
    setCollectionRequest,
    setCollectionDefaults,
    setResponse,
    setLoading,
    setError,
    reset,
    undo,
    redo,
    canUndo,
    canRedo,
  } = useRequestStore()

  const sendRequest = useCallback(async (): Promise<SendResult> => {
    if (!request.url) {
      const errMsg = 'URL is required'
      setError(errMsg)
      return { success: false, error: errMsg }
    }

    setLoading(true)
    setError(null)

    try {
      const requestState = useRequestStore.getState()
      const collectionDefaults = requestState.collectionDefaults
      const activeEnv = useEnvironmentStore.getState().getActiveEnvironment()
      const environmentVariables: Record<string, string> = {}
      for (const variable of activeEnv?.variables ?? []) {
        if (variable.enabled) environmentVariables[variable.key] = variable.value
      }
      const defaults = resolveCollectionDefaults(
        collectionDefaults,
        request.auth,
        environmentVariables
      )

      const requestSettings = useSettingsStore.getState()
      const requestHeaders = mergeCollectionHeaders(defaults.headers, request.headers)
      const resolvedUrl = resolveTemplate(request.url, defaults.variables)
      const resolvedHeaders = requestHeaders.map(h => ({
        ...h,
        key: resolveTemplate(h.key, defaults.variables),
        value: resolveTemplate(h.value, defaults.variables),
      }))
      const resolvedParams = request.params.map(p => ({
        ...p,
        key: resolveTemplate(p.key, defaults.variables),
        value: resolveTemplate(p.value, defaults.variables),
      }))
      const resolvedBody = {
        ...request.body,
        content: resolveTemplate(request.body.content, defaults.variables),
      }

      const resolvedAuth = resolveRequestAuth(request, defaults)
      const payloadRequest = {
        ...request,
        url: resolvedUrl,
        headers: resolvedHeaders,
        params: resolvedParams,
        body: resolvedBody,
        auth: resolvedAuth,
        settings: resolveRequestSettings(request, requestSettings),
      }
      const result = await invoke<ApiResponse>('send_request', { request: payloadRequest })
      setResponse(result)

      // Best-effort history recording (don't block on failure)
      try {
        await invoke('record_history', {
          entry: {
            id: crypto.randomUUID(),
            timestamp: Math.floor(Date.now() / 1000),
            method: request.method,
            url: resolvedUrl,
            status: result.status,
            statusText: result.statusText,
            durationMs: result.timing.totalMs,
            sizeBytes: result.size.total,
            request: payloadRequest,
            response: result,
          },
        })
      } catch (historyErr) {
        console.warn('History recording failed:', historyErr)
      }

      return { success: true, response: result }
    } catch (err) {
      const errorMessage = err instanceof Error ? err.message : String(err)
      setError(errorMessage)
      return { success: false, error: errorMessage }
    } finally {
      setLoading(false)
    }
  }, [request, setLoading, setError, setResponse])

  const updateRequest = useCallback(
    (updates: Partial<Request>) => {
      setRequest({ ...request, ...updates })
    },
    [request, setRequest]
  )

  const selectCollectionRequest = useCallback(
    (nextRequest: Request, defaults: CollectionRequestDefaults) => {
      setCollectionRequest(nextRequest, defaults)
    },
    [setCollectionRequest]
  )

  const clearCollectionContext = useCallback(() => {
    setCollectionDefaults(null)
  }, [setCollectionDefaults])

  return {
    request,
    response,
    loading,
    error,
    sendRequest,
    updateRequest,
    selectCollectionRequest,
    clearCollectionContext,
    reset,
    setRequest,
    undo,
    redo,
    canUndo,
    canRedo,
  }
}
