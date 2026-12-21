# Releasing

Releases are built by GitHub Actions ([`.github/workflows/release.yml`](../.github/workflows/release.yml))
on a Windows runner. Nothing is built by hand.

## Make a release

1. Bump `"version"` in `src-tauri/tauri.conf.json` (and `version` in
   `src-tauri/Cargo.toml` to match), for example `0.2.0`. Merge that to the
   branch you release from.
2. Tag that commit `v` + the version and push the tag:
   `git tag v0.2.0 && git push origin v0.2.0`
   (or on GitHub: Releases > Draft a new release > choose a new tag `v0.2.0`
   > Publish; the workflow then adds the files to it).
3. Wait about 15 to 25 minutes. The workflow publishes a release named
   "Steamed Potato v0.2.0" with:
   - `Steamed.Potato_0.2.0_x64-setup.exe`, the installer people download;
   - `...setup.exe.sig` and `latest.json`, which installed copies read to
     update themselves (only when the updater signing key secret is set).

The workflow stops with an error if the tag and the version in
`tauri.conf.json` don't match, so a release never carries the wrong version.

## Test build without a release

Actions tab > **Release** > **Run workflow**. The installer is attached to the
run under **Artifacts** (a zip holding the setup .exe). Nothing is published.

## Secrets

| Secret | What it's for |
| --- | --- |
| `TAURI_SIGNING_PRIVATE_KEY` | Signs update files so installed copies trust them (not Windows code signing). |
| `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` | The password for that key. |

Without them the workflow still builds the installer and warns that the
release has no update files.

## What the installer does

- Installs for the current Windows user to `%LOCALAPPDATA%\Steamed Potato`,
  with no admin prompt, and adds a Start menu shortcut and an entry in
  Settings > Apps.
- Installs the WebView2 runtime if the PC doesn't have it.
- Closes a running Steamed Potato before it installs or uninstalls.
- Start at sign-in stays the app's own job: it writes the HKCU Run value
  `Steamed Potato` each time it starts (turn it off in the app's Settings or
  Windows' Startup apps). The installer never makes a scheduled task.
- Uninstalling removes the app and that Run value. Settings
  (`%APPDATA%\SteamedPotato`) and the log, Discord sign-in and site icons
  (`%LOCALAPPDATA%\SteamedPotato`) are kept, unless the user ticks
  **Delete the application data** on the uninstall page. Updates never touch
  them.

The app isn't code-signed yet, so Windows SmartScreen shows "Windows protected
your PC" the first time: **More info** > **Run anyway**.
