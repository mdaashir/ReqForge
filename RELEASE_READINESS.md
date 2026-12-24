# Release readiness: v0.2.1

This repository is preparing v0.2.1. This document tracks readiness only; it does not assert that assets have been built, staged, or published.

## Version and tag

- v0.2.0 is an existing historical tag pointing to an older commit. Do not move or overwrite it.
- A v0.2.1 tag already exists and predates the updater fixes below. A tag build runs the tagged code, so move that tag (nothing was published from it) or release a new version.
- The app, CLI, core, UI, E2E, Tauri and shipped WASM plugin manifests are aligned at `0.2.1`.
- Optional self-hosted service manifests retain independent `0.2.0` versions.

## Safe workflow modes

- Manual workflow dispatch defaults to `publish: false`: it builds and validates packages but does not upload release artifacts, push Docker images, deploy Pages, publish crates.io packages, or create a GitHub Release.
- A version-tag run builds and stages required assets and creates a draft release only after artifact validation.
- External publication (Docker push, Pages deployment and crates.io publishing) requires a deliberate tag run with `publish: true`.
- Desktop artifact upload must fail if bundles are absent. A successful build is not evidence that artifacts were staged or published.

## Tauri updater signing gate

Updater signing configuration has been prepared for v0.2.1:

- The updater endpoint targets this repository and `tauri.conf.json` contains the public key matching the locally generated signer key.
- `bundle.createUpdaterArtifacts` is `true`: the Windows and Linux installers are signed as they are, and macOS also gets a signed `.app.tar.gz`. No legacy `v1Compatible` archives are built.
- Repository Actions secrets `TAURI_SIGNING_PRIVATE_KEY` and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` are configured. Secret values are never printed or committed.
- The private key is stored outside the repository under the maintainer's user profile; its password is locally protected. Never copy either into the worktree or logs.
- The tagged release workflow checks for both secrets and a non-placeholder public key before building desktop bundles. `scripts/stage-desktop-assets.mjs` then requires every expected installer and signature, writes `latest.json`, and only those files are attached to the draft.
- The desktop app registers the updater plugin, but nothing in the UI calls it yet, so installed copies do not check for updates. Do not advertise auto-update until that is wired up and tested.

Before publishing, run the tagged build with `publish: false`, inspect the installers, signatures and `latest.json`, and validate signatures. Delete an older draft before restaging, because assets whose names are no longer produced stay attached. The signing keypair was tested against a temporary local payload; this is not a substitute for validating generated release bundles.

Mac notarization and Windows code-signing credentials are not configured. Treat those platform installers as unsigned unless separately verified. The `CARGO_REGISTRY_TOKEN` Actions secret is also absent, so crates.io publication is currently blocked and the gated job will fail clearly if requested.

Inspect every CLI, desktop and WASM asset attached to the draft before publishing.

## Publication verification

After an authorized publish run, verify separately:

- GitHub Release is published (not draft) and contains the expected versioned assets.
- Updater manifest and signatures are present and valid.
- Docker image tags, crates.io version and GitHub Pages deployment succeeded.

Do not equate a successful build job, a draft release, or a Pages deployment with a fully published desktop/CLI release.
