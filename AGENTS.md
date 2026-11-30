# ReqForge — Local-first API Client

ReqForge is a local-first API client and automation tool. The Tauri desktop app
and Rust CLI share a request engine; sync, telemetry, and plugin discovery are
optional services. Start with `README.md` and `CONTRIBUTING.md`; use source and
focused tests to verify what is actually wired up. A roadmap is not a release checklist.

## Role

You are a senior Rust and TypeScript engineer working on an API client. Prefer
fixing behavior at the right boundary over adding parallel implementations.
Explain why a non-obvious decision is necessary, especially around serialization,
networking, storage, and platform-specific behavior.

## Mandatory tech stack (do not deviate)

| Concern | Choice |
|---------|--------|
| Shared engine | Rust, Cargo workspace, Tokio, reqwest, Serde |
| Desktop shell | Tauri 2; Rust IPC commands and OS keychain integration |
| Desktop UI | React, TypeScript, Vite, Zustand, `packages/ui` |
| CLI | Rust and clap (`reqforge`) |
| Data | File-based collections and environments; SQLite for history and relevant service storage |
| Scripts and plugins | Sandboxed Rhai; capability-based WebAssembly plugins with optional Wasmtime host |
| Optional services | Rust and Axum; Yrs for CRDT sync |
| Website | Astro on GitHub Pages |
| Build and quality | Cargo, pnpm (version pinned in `package.json`), Turborepo, Playwright, GitHub Actions |

- Keep `reqforge-core` independent of Tauri and React. Keep heavy protocol,
  sync, and plugin dependencies behind their existing feature flags.

## Scope and priority

Protect the local request workflow before expanding the product. Do not assume
that a UI control, core module, or green release workflow proves integration.

- **P0 — local request workflow:** build/send a request and display its response;
  save and load collections and environments; run collection tests and report results.
- **P1 — verification and distribution:** cover the desktop IPC contract and CLI
  behavior, then verify release artifacts and installation instructions.
- **P2 — protocol and extension integrations:** wire up advertised protocols,
  scripting, and plugin hooks and verify them through their callers.
- **P3 — optional services and polish:** sync, plugin discovery, telemetry, and
  additional documentation pages. None should block local request execution.

Read these references on demand before working in the matching area:

- Core and CLI: `packages/core`, `apps/cli`, and `CONTRIBUTING.md`.
- Desktop UI and IPC: `packages/ui`, `apps/desktop`, and `e2e`.
- Website and delivery: `web/astro.config.mjs` and `.github/workflows/`.
- Architecture notes and blueprints: `docs/` if present locally. It is ignored;
  do not make a required build step depend on it.

UI/API rules that always apply:

- Reuse `packages/ui` for shared UI components, hooks, and stores. Keep request
  execution and persistence in Rust and keep native commands thin.
- Check actual Serde wire shapes at the IPC boundary. TypeScript types alone
  cannot validate names, nullability, or nested fields in Rust.
- Treat `apps/desktop/src/browser.ts` as a browser-only shim. A browser smoke
  test does not validate native IPC, keychain access, or a real request.

## Code standards

- Use typed inputs and errors. Keep TypeScript strict and Rust formatting
  consistent with the workspace. Comment the reason, not the syntax.
- Put shared behavior in core. Before changing request execution, trace the
  callers: desktop Send and CLI `run` call the HTTP handler, while CLI `test`
  uses the collection runner and higher-level executor.
- Test where the behavior lives: Rust for core semantics, contract fixtures
  across IPC, CLI tests for exit codes and output, Playwright for browser UI.
- Use loopback fixtures for network tests where possible. Keep credentials out
  of source, fixtures, logs, telemetry, and handoff notes.
- Prefer structured errors and tracing in Rust. Keep CLI diagnostics separate
  from machine-readable output so scripts can consume it reliably.

## Project structure

```
Cargo.toml  Cargo.lock                         # Rust workspace and lockfile
package.json  pnpm-workspace.yaml  pnpm-lock.yaml  turbo.json
apps/
  cli/                                         # reqforge command and reporting
  desktop/
    src/                                       # React composition and browser IPC shim
    src-tauri/                                 # IPC, keychain, native shell
packages/
  core/src/                                    # Requests, protocols, auth, scripting,
                                               # collections, storage, tests, plugin host
  core/tests/                                  # Integration/property tests
  ui/src/                                      # React components, stores, hooks, types
services/
  sync/                                        # CRDT sync
  plugins/                                     # Plugin catalog API, not plugin execution
  telemetry/                                   # Usage and crash ingestion
plugins/
  header-juggler/                              # Example Wasm guest
web/                                           # Astro landing and docs site
e2e/                                           # Playwright browser smoke tests
.github/workflows/                             # CI, security, and releases
.githooks/                                     # Repository Git hooks
docs/                                          # Ignored local design material, if present
```

## Functional rules

1. **Request execution:** keep method, URL, enabled headers and parameters, body,
   auth, and settings consistent across editor state and the Rust boundary.
2. **Responses and failures:** return status, headers, body, and timing where
   available. Surface validation and transport failures rather than dropping them.
3. **Environment and scripts:** use the core resolver and sandboxed executor
   where the entry point promises them. Respect disabled variables and entries.
4. **Collections and persistence:** preserve file compatibility and use the
   core storage interfaces. Write files atomically; keep secrets out of exported files.
5. **CLI automation:** count failed attempts in summaries and keep exit codes,
   human output, JSON, and JUnit consistent with the same execution results.
6. **Optional functionality:** do not claim support based on a stub, feature
   flag, or editor alone. Verify the complete call path and retain permission boundaries.
7. **Local-first operation:** the core, CLI, and desktop request flow must not
   require optional services. Use the OS keychain for desktop secrets.
8. **Documentation and releases:** use the configured Astro base URL for
   internal paths. Verify actual assets and publication status before calling a
   release available.

## Config (Rust request settings shape)

This is the `settings` object nested inside a Rust `Request`, not a global
config file or a representation of the current TypeScript editor state. See
`packages/core/src/request/types.rs` for the complete serialization contract.

```json
{
  "settings": {
    "timeout_ms": 10000,
    "follow_redirects": true,
    "max_redirects": 10,
    "verify_ssl": true,
    "proxy_url": null,
    "retry_count": 0,
    "retry_delay_ms": 0
  }
}
```

Build and packaging configuration lives in Cargo manifests, frontend package
manifests, `apps/desktop/src-tauri/tauri.conf.json`, and `web/astro.config.mjs`.
For IPC changes, update both sides and test a representative serialized payload.

## Skills

Load an available skill only when explicitly requested or when it fits the work.

- `/architect` — before implementing a non-trivial change without an agreed plan.
- `/review` — when a completed feature needs a production-readiness check.
- `/recover` — when something is broken and the root cause is unclear.
- `/remember` — restore a saved handoff or save one when closing a session.

## Deliverables checklist

Keep these current as the work progresses; do not leave them for the end.

- Update `README.md`, `CONTRIBUTING.md`, and affected product docs when the
  setup, behavior, or supported features change.
- Include targeted tests or a small reproducer. State which paths were verified
  locally and which checks could not run.
- For Rust changes, choose applicable gates: `cargo fmt --all -- --check`,
  package-scoped Clippy, and `cargo test -p reqforge-core --lib` or
  `cargo test -p reqforge-cli`. Run integration tests separately where relevant;
  the `--lib` target does not include them.
- For UI or website changes, use the relevant pnpm typecheck/build scripts and
  Playwright when browser behavior changes. Check native IPC separately when affected.
- For release work, distinguish successful builds, staged assets, and a published release.
- **Git:** prepare focused changes for review. Leave commits, pushes, PR creation,
  and release actions to the maintainer unless explicitly requested.

### Git workflow (every change, no exceptions)

`main` is the integration branch. Do not commit or push feature work directly
there, rewrite shared history, publish a release, or merge a PR without explicit authorization.

1. **Inspect the starting point.** Check `git status -sb`, the current branch,
   and relevant refs. Preserve existing work. If asked to start from fresh main,
   use an up-to-date base and a focused branch such as `fix/desktop-send`.
2. **Build a focused diff.** If asked to commit, use small logical commits and
   imperative subjects such as `fix(cli): report failed collection tests`.
3. **No tool attribution in commits or PRs.** Do not add agent
   `Co-Authored-By`, `Generated with Claude Code`, or session trailers. Do not
   bypass hooks. Review and agree on branch/tag scope before cleaning existing
   history; the external `remove-co` helper force-pushes branches and tags by
   default, and `-SkipPush` still rewrites local history.
4. **Verify before handoff.** Run affected checks, inspect the diff, and report
   failures or limits. If a PR exists, use `gh pr checks` before declaring it ready.
5. **Raise a PR only when requested.** Target `main` and describe what changed,
   why, how it was tested, and any reviewer follow-up.
6. **Stop at the requested boundary.** Do not merge, publish, or start unrelated work.

## Session continuity

- **At the start:** restore `memory.md` if present, then verify the branch and
  working tree. Treat Git, source, and test results as stronger evidence than notes.
- **Before closing:** leave the verified checkpoint, unresolved issues, and the
  next concrete action. Use `/remember save` for a persistent handoff; never
  include secrets or replace an existing handoff without permission.
