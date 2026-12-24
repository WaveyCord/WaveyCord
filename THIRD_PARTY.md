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
by Waveycord. `src/api/http` sends requests with Discord's own request function, as the
signed-in account. It keeps no copy of Discord's requests or of the account's token.

The plugin list in `src/plugins` takes the names, descriptions and author credits of
its plugins from [Vencord](https://github.com/Vendicated/Vencord), Copyright (c)
Vendicated and contributors, GPL-3.0-or-later. None of their code is included:
HideMedia and CoreUtils (Experiments in Vencord) are written natively, and the others are not written yet.
The layout of the plugin page is modelled on Vencord's Plugins page.
