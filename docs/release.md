# Releasing CodeArena

Builds are **not code-signed yet** (user's decision). This page says how to cut
a release, what unsigned means for students, and exactly what to add when
signing is wanted.

## Cutting a release

1. Bump the version in the three places that carry it:
   `src-tauri/tauri.conf.json` (`version`), `src-tauri/Cargo.toml`
   (`[package] version`) and `package.json` (`version`).
2. Commit, then tag and push the tag:
   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```
3. `.github/workflows/release.yml` builds on macOS (Apple silicon and Intel),
   Windows and Linux and attaches the installers to a **draft** GitHub release:
   `.dmg` (and `.app` in a `.tar.gz`), `.msi` and `-setup.exe`, `.deb` and
   `.AppImage`. Each job's summary lists the installer and binary sizes.
4. Check the draft (download one installer per platform and start it), write
   the notes, publish.

The workflow can also be started by hand (Actions › Release › Run workflow) to
test packaging without a tag; it then creates a draft named after the branch.

## Unsigned builds: what students see

- **macOS:** "CodeArena no se puede abrir porque Apple no puede comprobar si
  contiene software malicioso." Open it with right-click › Abrir › Abrir (once),
  or remove the quarantine flag:
  `xattr -dr com.apple.quarantine /Applications/CodeArena.app`.
- **Windows:** SmartScreen shows "Windows protegió su PC". Choose
  "Más información" › "Ejecutar de todas formas".
- **Linux:** no warning. Make the AppImage executable
  (`chmod +x CodeArena_*.AppImage`) or install the `.deb`.

## Adding signing later

### macOS (Developer ID + notarisation)

Repository secrets read by `tauri-action`:

| Secret | Value |
|---|---|
| `APPLE_CERTIFICATE` | The Developer ID Application certificate exported as `.p12`, base64-encoded |
| `APPLE_CERTIFICATE_PASSWORD` | Password of that `.p12` |
| `APPLE_SIGNING_IDENTITY` | e.g. `Developer ID Application: Name (TEAMID)` |
| `APPLE_ID` | Apple ID used for notarisation |
| `APPLE_PASSWORD` | An app-specific password for that Apple ID |
| `APPLE_TEAM_ID` | The 10-character team id |

Then pass them as `env:` to the `tauri-action` step (the comment there lists
them) and set `bundle.macOS.signingIdentity` in `src-tauri/tauri.conf.json`
(currently `null`), or leave it `null` and rely on `APPLE_SIGNING_IDENTITY`.

### Windows (Authenticode)

Either a certificate in the runner's store (`bundle.windows.certificateThumbprint`,
`digestAlgorithm`, `timestampUrl` in `tauri.conf.json`, currently empty) or
Azure Trusted Signing through `bundle.windows.signCommand`. Both are described
in the Tauri 2 guide "Windows Code Signing".

### Changing the identifier

`app.codearena.desktop` names the app's configuration and data folders and its
keychain entries. Changing it makes the OS treat the app as a new one: students
would start with empty settings and history.
