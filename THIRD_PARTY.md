# Third-party code

Waveycord uses the `phoenix-hook` and `phoenix-sigs` crates from
[sunbird-tools/sunbird](https://github.com/sunbird-tools/sunbird), pinned to
`bce75ed94b862a1ddd5fa1db0b7343bd4e681302`, under EUPL-1.2.

The native GPUI ABI bindings in `src/ui.rs`, and the settings render hook
signatures in `src/patches/settings.rs`, are adapted from that project's
`crates/runtime-desktop/src/gpui.rs` and `settings.rs`, and the corresponding
locator modules. The message row, toolbar, context menu, modal and press listener bindings in
`src/api` and `src/ui.rs` are adapted from
its `accessories.rs`, `context_menu.rs`, `message.rs`, `message_toolbar.rs`, `modal.rs` and
`redraw.rs`. The transport and gateway bindings in `src/api/http` and `src/api/flux.rs` are
adapted from its `discord.rs`, `discord/outgoing.rs`, `observers.rs` and `gateway_send.rs`. Adapted code was modified for Waveycord on December 24, 2026.

Copyright remains with the respective Sunbird contributors. The original EUPL
terms are reproduced in `LICENSES/EUPL-1.2.txt`. Waveycord as a combined work is
distributed under GPL-3.0-only, retaining the repository's license and using the
EUPL-1.2 compatibility clause for GPLv3. The dependencies retain their own
licenses; their sources are available at the pinned revisions through Cargo.
No Sunbird plugins, network proxy, or account staff-flag impersonation are enabled
by Waveycord. `src/api/http` keeps the headers of Discord's own API requests,
including the account's token, in memory only, to send requests as that account.

The HideMedia catalogue entry takes its name, description and author credits
(Ven and c0nnorgg) from the HideMedia plugin of
[Vencord](https://github.com/Vendicated/Vencord), Copyright (c) Vendicated and
contributors, GPL-3.0-or-later. Its behaviour is reimplemented natively. The layout
of the plugin page is modelled on Vencord's Plugins page.
