# Third-party code

Waveycord uses the `phoenix-hook` and `phoenix-sigs` crates from
[sunbird-tools/sunbird](https://github.com/sunbird-tools/sunbird), pinned to
`bce75ed94b862a1ddd5fa1db0b7343bd4e681302`, under EUPL-1.2.

The native GPUI ABI bindings in `src/ui.rs`, and the settings render hook
signatures in `src/patches/settings.rs`, are adapted from that project's
`crates/runtime-desktop/src/gpui.rs` and `settings.rs`, and the corresponding
locator modules. Adapted code was modified for Waveycord on December 24, 2026.

Copyright remains with the respective Sunbird contributors. The original EUPL
terms are reproduced in `LICENSES/EUPL-1.2.txt`. Waveycord as a combined work is
distributed under GPL-3.0-only, retaining the repository's license and using the
EUPL-1.2 compatibility clause for GPLv3. The dependencies retain their own
licenses; their sources are available at the pinned revisions through Cargo.
No Sunbird plugins, network proxy, credential handling, or account staff-flag
impersonation are enabled by Waveycord.
