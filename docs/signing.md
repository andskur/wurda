# Data Release Signing

Wurda signs every data pack and release manifest with minisign (Ed25519). Automated tests never use or hold the production private key.

Related specs and tasks:
- Architecture: [docs/architecture.md](architecture.md)
- Linear: `SF-353` (signing keys), `SF-383` (signed releases and manifest), `SF-388` (CLI `sign` and `verify`)

## Generating the Production Key Pair (Andrew Only)

Run `minisign` on a trusted offline or personal machine controlled by Andrew:

```sh
minisign -G -p wurda-release.pub -s wurda-release.key
```

Store `wurda-release.key` offline (for example, in a hardware-backed password manager or encrypted offline backup) protected by a strong passphrase. Never commit `wurda-release.key` to any repository, never upload it to GitHub Actions secrets, and never allow an agent or CI runner to access it.

After generating the key pair:

1. Commit the public key string from `wurda-release.pub` into the SDK (`wurda`) configuration/constants so clients verify packs against it by default.
2. Record the key fingerprint and creation date in `Wurda HQ`.

## Release Signing Flow

Data releases run in two stages so CI never holds a private key:

1. CI in `wurda-lexicon-data` builds the data packs, exports, and unsigned release manifest from the pinned Wiktionary extract and curated layer, then creates a draft GitHub release.
2. Andrew downloads the release assets locally and verifies their integrity before signing anything:
   - Run `wurda verify` first to check pack hashes against the downloaded manifest so a corrupted download is never signed.
   - Sign each pack and the manifest locally with `wurda sign` (which refuses to run when the `CI` environment variable is set; raw `minisign -S -s wurda-release.key -m ...` can serve as a fallback until `SF-388` lands).
3. Attach the `.minisig` signature files and signed manifest to the draft release, re-verify the complete signed release, and publish it on GitHub.

## Key Rotation (`next_key`)

Each release manifest includes the schema version, data version, minimum SDK version, pack entries (name, URL, size, SHA-256, and signature), and an optional `next_key` field naming a replacement public key:

1. Generate the replacement key pair offline using `minisign -G`.
2. Publish at least one release manifest signed by the current key that sets `next_key` to the replacement public key.
3. Update the embedded public key in the next SDK release, then sign subsequent data releases with the replacement key once older clients have rotated or met the minimum SDK version.

## Throwaway Keys for Automated Tests

Code that implements signing and verification (`SF-383`, `SF-388`) tests round-trip pack signing and verification using throwaway Ed25519/minisign keys:

- Generate the test key pair inside the test (in memory or a temporary directory) and discard it when the test exits.
- Label any test key metadata or trusted comment explicitly as a test key (for example, `wurda-test-key-do-not-trust`).
- Never commit static private test keys or placeholder secrets, and never accept a test key in default SDK verification.
