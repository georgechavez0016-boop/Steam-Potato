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

## One-time setup: the signing key (George)

The key is made on your own PC so the private half never leaves it.
`tauri.conf.json` holds a `REPLACE_ME` placeholder until then, and the app
skips update checks while it does.

1. Install Node.js LTS from nodejs.org if it isn't there.
2. In PowerShell run:
   `npx @tauri-apps/cli signer generate -w "$HOME\.tauri\steamed-potato.key"`
   and pick a password when asked.
3. On GitHub: the repo > Settings > Secrets and variables > Actions >
   New repository secret. Add `TAURI_SIGNING_PRIVATE_KEY` with the whole text of
   `steamed-potato.key`, and `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` with the password.
4. Save the key file and password in your password manager too.
5. Put the one line from `steamed-potato.key.pub` into `tauri.conf.json` at
   `plugins.updater.pubkey` (or paste it to Claude to do it). The public key
   isn't secret.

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
