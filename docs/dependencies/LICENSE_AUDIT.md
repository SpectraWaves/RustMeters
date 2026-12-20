# Dependency and license audit — preliminary
Assumption: distribution model undecided, potentially proprietary. This is engineering triage, not legal clearance or a complete SBOM. Verify exact downloaded crate LICENSE files, notices, SPDX, default/optional/transitive and bundled native code before release.
| Project/version | Public evidence | Status |
|---|---|---|
| CPAL 0.18.2 | Apache-2.0 in manifest | observed |
| RealFFT 3.5.1 | MIT in docs | observed |
| WGPU 30.0.0 | MIT OR Apache-2.0 in manifest | observed |
| egui-winit 0.38.1 | MIT/Apache labels in crate docs | observed, exact expression verify |
| ebur128 0.1.11 | MIT in docs | observed |
| wasapi 0.28.0 | 0.24.0 manifest MIT; verify chosen version | pending |
| RustFFT, rtrb, winit, egui, egui-wgpu, bytemuck, biquad | exact version SPDX and license not fully audited | pending |
| optional crates and transitive dependencies | not resolved | pending |
| Sonic Visualiser | repository states GPL v2 or later | study/reference only |
| CAVA, Spek, LSP Plugins | exact revision licenses to verify | study/reference only |
| MiniMeters | third-party commercial product; no verified full source license | feature research only; no code/assets |

## Policy proposal
- Allow-list permissive licenses (MIT, Apache-2.0, BSD variants, ISC, Zlib) subject to required notices and actual review. Any other/restricted/nonstandard license or exceptions: manual assessment. Do not assume MIT means no attribution obligations.
- GPL/AGPL/LGPL/MPL components require review of integration/distribution obligations before adoption; reference-only study is not permission to copy.
- No unlicensed fonts, icons, colormaps, third-party graphics, samples or plugin SDKs. Track origins/terms.
- Maintain THIRD_PARTY_NOTICES, license copies, SPDX SBOM and exact Cargo.lock. Review target-specific features and C/C++/SDK runtime licenses.
- Run cargo deny check licenses/advisories/bans/sources and cargo audit in CI after scaffold/lockfile; resolve warnings before shipping. Record date, command, tool versions, reviewer, evidence paths, decision.

## Sources
https://docs.rs/crate/cpal/0.18.2/source/Cargo.toml.orig
https://docs.rs/crate/realfft/3.5.1
https://docs.rs/crate/wgpu/30.0.0/source/Cargo.toml
https://docs.rs/crate/egui-winit/0.38.1
https://docs.rs/crate/ebur128/0.1.11
https://docs.rs/crate/wasapi/0.24.0/source/Cargo.toml.orig
https://github.com/sonic-visualiser/sonic-visualiser
https://spdx.org/licenses/
https://embarkstudios.github.io/cargo-deny/
