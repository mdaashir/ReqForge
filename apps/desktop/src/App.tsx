import { useEffect, useState } from 'react'
import { invoke } from '@tauri-apps/api/core'
import { saveRequestToCollection } from '@reqforge/ui/lib/collectionRequest'
import {
  UrlBar,
  ResponseViewer,
  Tabs,
  TabsList,
  TabsTrigger,
  TabsContent,
  CollectionTree,
  EnvironmentManager,
  EnvironmentSelector,
  AuthEditor,
  KeyValueEditor,
  BodyEditor,
  TestEditor,
  GrpcEditor,
  useRequest,
  useEnvironmentStore,
  useSettingsStore,
  useUIStore,
  useKeyboard,
  type AuthConfig,
  type KeyValue,
  type RequestBody,
  type GrpcMethod,
  type Collection,
  type Environment,
  findCollectionRequest,
} from '@reqforge/ui'
import './App.css'

interface AppInfo {
  name: string
  version: string
}

function App() {
  const {
    request,
    response,
    loading,
    error,
    sendRequest,
    updateRequest,
    selectCollectionRequest,
    clearCollectionContext,
    setRequest,
    undo,
    redo,
  } = useRequest()
  const { sidebarOpen } = useUIStore()
  const verifySsl = useSettingsStore((state) => state.verifySsl)
  const updateSetting = useSettingsStore((state) => state.update)
  const {
    environments,
    activeEnvironmentId,
    addEnvironment,
    setEnvironments,
    setActiveEnvironment,
  } = useEnvironmentStore()

  const [appInfo, setAppInfo] = useState<AppInfo | null>(null)
  const [grpcMode, setGrpcMode] = useState(false)
  const [grpcMethods, setGrpcMethods] = useState<GrpcMethod[]>([])
  const [environmentManagerOpen, setEnvironmentManagerOpen] = useState(false)

  // Default demo collections for initial display or browser mode
  const mockCollections: Collection[] = [
    {
      id: 'demo-1',
      name: 'Demo API',
      description: 'Example collection',
      headers: [],
      variables: [],
      items: [
        {
          id: 'req-1',
          type: 'request' as const,
          name: 'Get Users',
          request: {
            id: 'req-1',
            name: 'Get Users',
            method: 'GET' as const,
            url: 'https://jsonplaceholder.typicode.com/users',
            headers: [],
            params: [],
            body: { mode: 'none' as const, content: '' },
          },
        },
        {
          id: 'req-2',
          type: 'request' as const,
          name: 'Get Posts',
          request: {
            id: 'req-2',
            name: 'Get Posts',
            method: 'GET' as const,
            url: 'https://jsonplaceholder.typicode.com/posts',
            headers: [],
            params: [],
            body: { mode: 'none' as const, content: '' },
          },
        },
      ],
      createdAt: Date.now(),
      updatedAt: Date.now(),
    },
  ]

  const [collections, setCollections] = useState<Collection[]>(mockCollections)
  const [selectedCollectionRequest, setSelectedCollectionRequest] = useState<{
    collectionId: string
    requestId: string
  } | null>(null)
  const [savingRequest, setSavingRequest] = useState(false)
  const [saveRequestError, setSaveRequestError] = useState<string | null>(null)

  const saveSelectedRequest = async () => {
    if (!selectedCollectionRequest) return

    const updated = saveRequestToCollection(
      collections,
      selectedCollectionRequest.collectionId,
      selectedCollectionRequest.requestId,
      request
    )
    if (!updated) return

    setSavingRequest(true)
    setSaveRequestError(null)
    try {
      await invoke('save_collection', { collection: updated.collection })
      setCollections(updated.collections)
    } catch (err) {
      setSaveRequestError(err instanceof Error ? err.message : String(err))
    } finally {
      setSavingRequest(false)
    }
  }

  const reloadEnvironments = async () => {
    const envNames = await invoke<string[]>('list_environments')
    const loadedEnvs = await Promise.all(
      (envNames ?? []).map((name) => invoke<Environment>('load_environment', { name }))
    )
    const valid = loadedEnvs.filter((e): e is Environment => Boolean(e && e.name))
    setEnvironments(valid)
  }

  useEffect(() => {
    const loadAppData = async () => {
      try {
        const [name, version] = await Promise.all([
          invoke<string>('get_app_name'),
          invoke<string>('get_app_version'),
        ])
        setAppInfo({ name, version })
      } catch (err) {
        console.error('Failed to load app info:', err)
      }

      // Load collections from Tauri if available
      try {
        const loaded = await invoke<Collection[]>('list_collections')
        setCollections(loaded ?? [])
      } catch (err) {
        console.warn('Could not load collections from Tauri, using default collections:', err)
      }

      // Load environments from Tauri if available
      try {
        await reloadEnvironments()
      } catch (err) {
        console.warn('Could not load environments from Tauri:', err)
      }
    }
    loadAppData()
  }, [setEnvironments])

  // Undo/redo keyboard shortcuts.
  useKeyboard(
    [
      {
        key: 'z',
        ctrl: true,
        shift: false,
        handler: () => undo(),
      },
      {
        key: 'z',
        ctrl: true,
        shift: true,
        handler: () => redo(),
      },
    ],
    true
  )

  const handleAuthChange = (auth: AuthConfig | undefined) => {
    updateRequest({ auth })
  }

  if (environmentManagerOpen) {
    return (
      <div className="app">
        <EnvironmentManager
          onClose={() => setEnvironmentManagerOpen(false)}
          onSave={reloadEnvironments}
        />
      </div>
    )
  }

  return (
    <div className="app">
      <header className="app-header">
        <h1>{appInfo?.name || 'ReqForge'}</h1>
        <span className="version">v{appInfo?.version || '0.1.0'}</span>
        <div className="ml-auto">
          <EnvironmentSelector
            environments={environments}
            activeEnvironmentId={activeEnvironmentId}
            onSelectEnvironment={setActiveEnvironment}
            onEditEnvironment={() => setEnvironmentManagerOpen(true)}
            onCreateEnvironment={async (name: string) => {
              const newEnv: Environment = {
                id: crypto.randomUUID(),
                name,
                variables: [],
                created_at: new Date().toISOString(),
                updated_at: new Date().toISOString(),
              }
              addEnvironment(newEnv)
              try {
                await invoke('save_environment', { env: newEnv })
              } catch (err) {
                console.error('Failed to persist new environment:', err)
              }
            }}
          />
        </div>
      </header>

      <div className="app-body">
        {sidebarOpen && (
          <aside className="app-sidebar">
            <CollectionTree
              collections={collections}
              onSelectRequest={(collectionId: string, requestId: string) => {
                const collection = collections.find((c) => c.id === collectionId)
                const found = collection && findCollectionRequest(collection.items, requestId)
                if (found) {
                  setSelectedCollectionRequest({ collectionId, requestId })
                  setSaveRequestError(null)
                  selectCollectionRequest(found.request, {
                    auth: collection?.auth,
                    headers: collection?.headers ?? [],
                    variables: collection?.variables ?? [],
                  })
                }
              }}
              onReorder={(collectionId: string, newItems) => {
                const updated = collections.map((c) =>
                  c.id === collectionId ? { ...c, items: newItems } : c
                )
                setCollections(updated)
                const c = updated.find((col) => col.id === collectionId)
                if (c) {
                  invoke('save_collection', { collection: c }).catch((err) =>
                    console.error('Failed to save reordered collection:', err)
                  )
                }
              }}
            />
          </aside>
        )}

        <main className="app-main">
          <div className="flex items-center justify-end mb-2 gap-4">
            <label className="flex items-center gap-2 text-xs text-gray-600 dark:text-gray-400">
              <input
                type="checkbox"
                checked={verifySsl}
                onChange={(event) => updateSetting('verifySsl', event.target.checked)}
                aria-label="Verify SSL certificates"
                data-testid="verify-ssl-setting"
              />
              Verify SSL certificates
            </label>
            <button
              type="button"
              onClick={() => {
                clearCollectionContext()
                setRequest({
                  id: crypto.randomUUID(),
                  name: 'Untitled Request',
                  method: 'GET',
                  url: '',
                  headers: [],
                  params: [],
                  body: { mode: 'none', content: '' },
                })
              }}
              className="text-xs px-2 py-1 rounded text-gray-600 dark:text-gray-400 hover:bg-gray-100 dark:hover:bg-gray-800"
              data-testid="new-request"
            >
              New Request
            </button>
            <button
              onClick={() => setGrpcMode(!grpcMode)}
              className="text-xs px-2 py-1 rounded text-gray-600 dark:text-gray-400 hover:bg-gray-100 dark:hover:bg-gray-800"
              data-testid="toggle-grpc"
            >
              {grpcMode ? 'Switch to REST' : 'Switch to gRPC'}
            </button>
          </div>

          {grpcMode ? (
            <GrpcEditor
              endpoint={request.url}
              selectedMethod={undefined}
              body={request.body.content}
              headers={request.headers}
              methods={grpcMethods}
              loading={loading}
              onEndpointChange={(url: string) => updateRequest({ url })}
              onMethodSelect={(method: string) => updateRequest({ url: method })}
              onBodyChange={(body: string) => updateRequest({ body: { ...request.body, content: body } })}
              onHeadersChange={(headers: KeyValue[]) => updateRequest({ headers })}
              onProtoLoaded={setGrpcMethods}
              onSend={sendRequest}
              className="mb-3"
            />
          ) : (
          <>
          <UrlBar
            method={request.method}
            url={request.url}
            onMethodChange={(method: string) => updateRequest({ method })}
            onUrlChange={(url: string) => updateRequest({ url })}
            onSend={sendRequest}
            loading={loading}
            className="mb-3"
          />

          <div className="flex items-center justify-end mb-2 gap-2">
            {saveRequestError && (
              <span role="alert" className="text-sm text-red-600 dark:text-red-400">
                {saveRequestError}
              </span>
            )}
            {selectedCollectionRequest && (
              <button
                type="button"
                onClick={saveSelectedRequest}
                disabled={savingRequest}
                className="text-xs px-2 py-1 rounded text-gray-600 dark:text-gray-400 hover:bg-gray-100 dark:hover:bg-gray-800 disabled:opacity-50"
                data-testid="save-collection-request"
              >
                {savingRequest ? 'Saving…' : 'Save to collection'}
              </button>
            )}
          </div>

          <Tabs defaultValue="params">
            <TabsList>
              <TabsTrigger value="params">Params</TabsTrigger>
              <TabsTrigger value="headers">Headers</TabsTrigger>
              <TabsTrigger value="body">Body</TabsTrigger>
              <TabsTrigger value="auth">Auth</TabsTrigger>
              <TabsTrigger value="tests">Tests</TabsTrigger>
            </TabsList>

            <TabsContent value="params">
              <KeyValueEditor
                items={request.params}
                onChange={(params: KeyValue[]) => updateRequest({ params })}
                keyPlaceholder="Parameter name"
                valuePlaceholder="Value"
              />
            </TabsContent>

            <TabsContent value="headers">
              <KeyValueEditor
                items={request.headers}
                onChange={(headers: KeyValue[]) => updateRequest({ headers })}
                keyPlaceholder="Header name"
                valuePlaceholder="Header value"
              />
            </TabsContent>

            <TabsContent value="body">
              <BodyEditor
                body={request.body}
                onChange={(body: RequestBody) => updateRequest({ body })}
              />
            </TabsContent>

            <TabsContent value="auth">
              <AuthEditor auth={request.auth} onChange={handleAuthChange} />
            </TabsContent>

            <TabsContent value="tests">
              <TestEditor response={response} />
            </TabsContent>
          </Tabs>
          </>)}

          <div className="mt-4">
            <ResponseViewer response={response} loading={loading} error={error} />
          </div>
        </main>
      </div>
    </div>
  )
}

export default App
