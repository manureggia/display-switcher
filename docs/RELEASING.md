# Publishing a release

Releases are built by GitHub Actions (`.github/workflows/release.yml`) when a tag `vX.Y.Z` is
pushed. It produces a signed NSIS installer and `latest.json`, the file the in-app updater reads.

## One-time setup

1. **Create the GitHub repository** (empty, no README) and push:
   ```
   git remote add origin https://github.com/<user>/<repo>.git
   git push -u origin main
   ```
2. **Put your repository in the updater URL**: in `app/src-tauri/tauri.conf.json` replace
   `OWNER/REPO` in `plugins.updater.endpoints`.
3. **Generate the update-signing key pair** (needs the Tauri CLI: `cargo install tauri-cli --version "^2" --locked`):
   ```
   cargo tauri signer generate -w %USERPROFILE%\.tauri\display-switcher.key
   ```
   Choose a password. The command prints the **public key**: paste it into
   `plugins.updater.pubkey` in `tauri.conf.json` and commit.
   Keep the `.key` file (the **private key**) and its password somewhere safe, outside the
   repository. If you lose it, installed copies can no longer be updated automatically.
4. **Add two repository secrets** (GitHub → Settings → Secrets and variables → Actions):
   - `TAURI_SIGNING_PRIVATE_KEY`: the full content of the `.key` file
   - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password
5. Settings → Actions → General → Workflow permissions: **Read and write**.

## Every release

1. Update the version in **both** `Cargo.toml` (`[workspace.package]`) and
   `app/src-tauri/tauri.conf.json`, and the entry in `CHANGELOG.md`. The workflow refuses to
   run if tag and versions differ.
2. Commit, tag and push:
   ```
   git commit -am "chore: release 0.1.0"
   git tag v0.1.0
   git push origin main --tags
   ```
3. Wait for the **Release** workflow (first run ~15 min). It creates a **draft** release.
4. Open the draft on GitHub, check the assets (`…-setup.exe`, `…-setup.exe.sig`, `latest.json`),
   edit the notes, and press **Publish release**. Only published releases are seen by the updater.

## Local test build

```
set TAURI_SIGNING_PRIVATE_KEY=%USERPROFILE%\.tauri\display-switcher.key
set TAURI_SIGNING_PRIVATE_KEY_PASSWORD=...
cd app
cargo tauri build
```
`TAURI_SIGNING_PRIVATE_KEY` accepts the path to the key file or its content. The build fails
while `plugins.updater.pubkey` is still empty. The installer and its `.sig` signature are
written to `target\release\bundle\nsis\` (close the running app first if it was started from
`target\release`).
