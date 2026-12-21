# Auto updates

Steamed Potato checks GitHub for a new version 90 seconds after it starts and
then every 6 hours (Settings > About > Check for updates turns this off).

- It reads `latest.json` from the newest GitHub Release:
  `https://github.com/georgechavez0016-boop/steam-potato/releases/latest/download/latest.json`
- It only installs a setup file whose minisign signature matches the public key
  in `src-tauri/tauri.conf.json` (`plugins.updater.pubkey`). The app has no
  Windows code signature, so this check is what stops a swapped download.
- A found update waits until the menu is open, then asks: **A** Update now,
  **B** Later (asks again at the next check), or Skip this version.
- Update now downloads, runs the NSIS setup in passive mode (small progress
  bar, no questions), and the setup starts the new version.

## Releasing

The release workflow needs two repository secrets (Settings > Secrets and
variables > Actions):

- `TAURI_SIGNING_PRIVATE_KEY`: the private key matching the public key above
- `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`: its password

Each release needs the setup `.exe`, its `.exe.sig` and `latest.json`
(tauri-action with `includeUpdaterJson: true` makes them). Tag it `v{version}`
with the version in `tauri.conf.json`, and publish it as a normal release, not a
draft or pre-release, so `/releases/latest` points at it.

Anonymous downloads only work from a **public** repository. While the repo is
private the check finds nothing and logs "No release found".

Keep a copy of the private key somewhere safe. If it's lost, installed copies
can't update to builds signed with a new key; users would install once by hand.
