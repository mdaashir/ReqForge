// Vite turns `?worker` imports into Worker constructors. These are declared by name because
// this package does not depend on Vite's client types.
declare module 'monaco-editor/esm/vs/editor/editor.worker.js?worker' {
  const EditorWorker: new () => Worker
  export default EditorWorker
}

declare module 'monaco-editor/esm/vs/language/json/json.worker.js?worker' {
  const JsonWorker: new () => Worker
  export default JsonWorker
}
