# Third-party code

All binary discovery, analysis, and hooking (`src/engine`), as well as HTTP
request handling (`src/api/http`), are Waveycord's own; Waveycord no longer
depends on the `phoenix-hook` or `phoenix-sigs` crates.

Native runtime bindings in `src/ui.rs`, `src/patches/settings.rs`, and
`src/api/{messages,menus,modal,flux}.rs` were originally adapted from
[sunbird-tools/sunbird](https://github.com/sunbird-tools/sunbird)
(`bce75ed94b862a1ddd5fa1db0b7343bd4e681302`, EUPL-1.2) — specifically its
`gpui.rs`, `settings.rs`, `accessories.rs`, `context_menu.rs`, `message.rs`,
`message_toolbar.rs`, `modal.rs`, `redraw.rs`, `discord.rs`, `observers.rs`,
and `gateway_send.rs` — and subsequently switched onto Waveycord's own engine on
December 24, 2026.

Copyright in those adapted bindings remains with the respective Sunbird
contributors. The original EUPL terms are reproduced in `LICENSES/EUPL-1.2.txt`.
Waveycord as a combined work is distributed under GPL-3.0-only, retaining the
repository's license and using the EUPL-1.2 compatibility clause for GPLv3.
No Sunbird plugins, network proxy, or account staff-flag impersonation are enabled
by Waveycord. `src/api/http` keeps copies of a few of Discord's own API requests,
including their headers and the account's token, in memory only, to send requests as that
account.

The HideMedia catalogue entry takes its name, description and author credits
(Ven and c0nnorgg) from the HideMedia plugin of
[Vencord](https://github.com/Vendicated/Vencord), Copyright (c) Vendicated and
contributors, GPL-3.0-or-later. Its behaviour is reimplemented natively. The layout
of the plugin page is modelled on Vencord's Plugins page.
