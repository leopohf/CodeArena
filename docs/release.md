# Releasing CodeArena

Builds are **not code-signed yet** (user's decision). This page says how to cut
a release, what unsigned means for students, and exactly what to add when
signing is wanted.

## Cutting a release

1. Bump `version` in `crates/app/Cargo.toml`.
2. Commit, then tag and push the tag:
   ```sh
   git tag v0.2.0
   git push origin v0.2.0
   ```
3. `.github/workflows/release.yml` builds on macOS (Apple silicon and Intel),
   Windows and Linux and attaches the installers to a **draft** GitHub release:
   `.dmg`, `.msi` and `-setup.exe`, `.deb` and `.AppImage`. Each job's summary
   lists the installer and binary sizes.
4. Check the draft (download one installer per platform and start it), write
   the notes, publish.

The workflow can also be started by hand (Actions › Release › Run workflow) to
test packaging without a tag: the installers are kept as artifacts of the run.

## Packaging on your machine

```sh
cargo install cargo-packager --version 0.11.8 --locked
cargo build --release -p codearena-app
cargo packager --release -p codearena-app --formats app
```

The result is in `target/release/bundle`. A packaged app uses the real settings
and history; `cargo run -p codearena-app` keeps its own, in
`app.codearena.desktop.preview`, so it never touches them. To try a package
without touching them either, start the executable inside it with another `HOME`.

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

`cargo-packager` signs while it packages:

- **macOS** (Developer ID + notarisation): `signing-identity` in
  `[package.metadata.packager.macos]` of `crates/app/Cargo.toml`, and the
  certificate and the Apple credentials as repository secrets passed to the
  packaging step as environment variables.
- **Windows** (Authenticode): `certificate-thumbprint`, `digest-algorithm` and
  `timestamp-url` in `[package.metadata.packager.windows]`, or `sign-command`
  for Azure Trusted Signing.

The names of the variables are in the documentation of `cargo-packager`.

### Changing the identifier

`app.codearena.desktop` names the app's configuration and data folders and its
keychain entries. Changing it makes the OS treat the app as a new one: students
would start with empty settings and history.
