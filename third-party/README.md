# Desktop Dependency Notice Supplements

Distribution is [Cargo only](../docs/releasing.md#cargo-distribution).
PR #257 removed the portable ZIP and its verifier.
The retained [inventory script](../scripts/write-desktop-notices.ps1) copies
license and notice files from the locked Windows dependency graph for review.
Cargo excludes `third-party/` and `scripts/` from the published `rproj` crate.

Some published crates omit license files kept at their upstream workspace
root. `supplements.json` identifies the exact crate versions, published Git
commits from `.cargo_vcs_info.json`, immutable
upstream URLs and SHA-256 hashes of the added text under `licenses/`. A later
upstream notice correction has a separate `notice_commit` and explanation;
the generated inventory preserves both commits in `supplement_provenance`.

These are verbatim upstream files, not replacement licenses. GPUI Kit's Apache
notice is also included for its assets package alongside the published Lucide
notice. No custom fonts or Charmed Icons are bundled in this alpha.

`simd_helpers` 0.1.0 is supplemented from [upstream's license-only correction](https://github.com/lu-zero/simd_helpers/commit/82040194cd05affb060bf94d6f19f82a771d07fb).
The published commit `ca1a2f84aa386d758e98f8a609d990263932fb85` is its sole
parent; that correction adds only `LICENSE`, preserving all code and the MIT
declaration. The notice was added after publication; it is not presented as a
file from the published archive.

## November 19, 2026 verification

The three cached crate archives match their SHA-256 checksums in Cargo.lock.
The finished Windows ZIP now has two reviewed omissions across 590 packages.

| Crate | Published archive SHA-256 | Evidence and packaged disposition |
| --- | --- | --- |
| mac 0.1.1 | `c41e0c4fef86961ac6d6f8a82609f55f31b05e4fce149ac5710e439df7619ba4` | This older archive omits Git metadata. All 12 file paths and blob hashes match the [upstream release tree](https://github.com/reem/rust-mac/tree/66afc663b68a65633ea165c742b5a9c6734581c2), still the default branch head. The [license request](https://github.com/reem/rust-mac/issues/14) remains open. Preserve the manifest and README and report the omission. |
| seahash 4.1.0 | `1c107b6f4780854c8b126e228ea8869f4d7b71260f962fefb57b996b8959ba6b` | The archive records Git revision `94b632a`. A fresh fetch from the canonical GitLab repository confirmed that revision is the first parent of [upstream merge !8](https://gitlab.redox-os.org/redox-os/seahash/-/commit/74c02182146d1edd7c91a9e6eddefc7390682a70). Its only tree change adds LICENSE. Preserve that later file verbatim as a supplement. [Mirror of the same merge](https://github.com/aleksa2808/seahash/commit/74c02182146d1edd7c91a9e6eddefc7390682a70). |
| windows-permissions 0.2.4 | `9e2ccdc3c6bf4d4a094e031b63fadd08d8e42abd259940eb8aa5fdc09d4bf9be` | The archive identifies the [release tree](https://github.com/danieldulaney/windows-permissions-rs/tree/8740e4efbd88dd01046ad9c169894f3a52eb6e2c), still the default branch head. Neither that tree nor the reviewed upstream issue/PR history supplied a notice for this version. Preserve the manifest and README and report the omission. |

The former verifier checked each recorded notice hash and both fallbacks in the
finished ZIP and compared omissions in `dependencies.json` and `THIRD-PARTY.md`.

## December 19, 2026 Verification

The Windows metadata inventory includes both AccessKit generations. The published
archives for `accesskit 0.25.2`, `accesskit_consumer 0.39.3`,
`accesskit_windows 0.35.3` and `taffy 0.16.1` match their registry checksums.
At each archive's recorded Git revision, the upstream license files match the
existing supplements byte for byte. The AccessKit entries share local copies and
record their own revision and upstream URLs. The Taffy entry follows the current
locked version.

### Pending Notices

Fresh crates.io downloads for both omissions match the November checksums above,
the registry index and `Cargo.lock`. Both release trees remain the default branch
heads. The archives, trees and issue histories lack standalone notice text.

- `mac 0.1.1` → All 12 paths and Git blob hashes still match without Git metadata.
  GPUI Base pulls it in through HTML and XML parsing. Follow
  [request #14](https://github.com/reem/rust-mac/issues/14).
- `windows-permissions 0.2.4` → This direct Windows dependency records its Git
  revision. All 48 source files match after using `Cargo.toml.orig`, excluding
  Cargo's generated metadata and normalizing CRLF to LF for comparison only.
  Follow [request #21](https://github.com/danieldulaney/windows-permissions-rs/issues/21).

The Windows inventory preserves both published manifests and READMEs byte for
byte and reports both omissions. Retire a fallback when the version leaves the
graph or upstream provides verifiable text covering that exact release. Review
each new omission separately. Notice completeness remains unverified.

### Maintenance Warnings

With `notify-rust 4.19.0`, CLI-only and core graphs avoid all five unmaintained
crates. The locked Desktop graph still reaches them through `gpui-kit 1.0.0`.
These RustSec advisories have no patched versions. Recheck with
`cargo tree --locked -p rproj --target all -e normal,build -i <crate>` and the
Windows target when the following dependencies change...

- [`paste 1.0.15`](https://rustsec.org/advisories/RUSTSEC-2024-0436.html) →
  Both `gpui-component` and the `image`, `exr`, `pulp` chain must replace this
  procedural macro.
- [`ttf-parser 0.25.1`](https://rustsec.org/advisories/RUSTSEC-2026-0192.html) →
  GPUI depends on it directly on Windows. The WGPU renderer also uses it
  directly and through `cosmic-text` and `fontdb` on other targets.
- [`zbus_names 4.3.4`](https://rustsec.org/advisories/RUSTSEC-2026-0371.html),
  [`zvariant 5.15.1`](https://rustsec.org/advisories/RUSTSEC-2026-0370.html) and
  [`zvariant_derive 5.15.1`](https://rustsec.org/advisories/RUSTSEC-2026-0372.html) →
  Linux portals (`ashpd 0.13`) and accessibility (`accesskit_unix` and AT-SPI)
  still use the old D-Bus stack. Recheck when both paths migrate to `zbus 6`
  and drop the standalone crates. Windows reaches none of these three.

## Updating Supplements

When dependencies change, re-inspect the selected graph and upstream release
identity before adding supplements. Do not copy a newer license onto an older
release without recording that distinction. The inventory script verifies supplement
hashes and does not fetch notices from the network.
