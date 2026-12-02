import { useCallback } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { useRequestStore } from '../stores/requestStore'
import { useEnvironmentStore } from '../stores/environmentStore'
import { useSettingsStore } from '../stores/settingsStore'
import { resolveRequestSettings } from '../lib/requestSettings'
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
      const activeEnv = useEnvironmentStore.getState().getActiveEnvironment()
      const envVars: Record<string, string> = {}
      if (activeEnv?.variables) {
        for (const v of activeEnv.variables) {
          if (v.enabled) {
            envVars[v.key] = v.value
          }
        }
      }

      const requestSettings = useSettingsStore.getState()
      const resolvedSettings = resolveRequestSettings(request, requestSettings)
      const resolvedUrl = resolveTemplate(request.url, envVars)
      const resolvedHeaders = request.headers.map(h => ({
        ...h,
        key: resolveTemplate(h.key, envVars),
        value: resolveTemplate(h.value, envVars),
      }))
      const resolvedParams = request.params.map(p => ({
        ...p,
        key: resolveTemplate(p.key, envVars),
        value: resolveTemplate(p.value, envVars),
      }))
      const resolvedBody = {
        ...request.body,
        content: resolveTemplate(request.body.content, envVars),
      }

      const payloadRequest = {
        ...request,
        url: resolvedUrl,
        headers: resolvedHeaders,
        params: resolvedParams,
        body: resolvedBody,
        settings: resolvedSettings,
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

  return {
    request,
    response,
    loading,
    error,
    sendRequest,
    updateRequest,
    reset,
    setRequest,
    undo,
    redo,
    canUndo,
    canRedo,
  }
}
