# What works

A plugin works once someone has tried it in a running Discord. Passing the tests is not
enough. Update this table whenever a plugin is tried or changed.

- ✅ **Works**: tried in Discord, and it does what it should
- 🟡 **Partly**: some of it works, see the notes
- 🔧 **Fixed, try again**: it failed, and the fix has not been tried yet
- ❌ **Broken**: it cannot work as it is, see the notes
- ⬜ **Not tried**: written, but nobody has said that it works

| Plugin | Status | Notes |
| --- | --- | --- |
| AlwaysTrust | ✅ Works | Tried December 25, 2026 |
| AnonymiseFileNames | ✅ Works | Tried December 25, 2026, its settings too |
| ClearURLs | ✅ Works | Tried December 25, 2026 |
| CoreUtils | ✅ Works | Tried December 25, 2026. Not tried: the warning at the top of Experiments. Missing: the setting that puts Discord's developer menu in the toolbar |
| GifProviderSwitcher | ❌ Broken | Discord's server ignores the provider and always gives Klipy's GIFs, seen December 26, 2026 |
| HideMedia | ✅ Works | Tried December 25, 2026 |
| MessageLogger | ✅ Works | Tried December 25, 2026, but for what is missing below |
| PlatformIndicators | 🟡 Partly | Works: after names in messages and before the badges in profiles, tried December 25, 2026. The badges are inside Discord's box. Not tried: the phone-shaped status in any color, and your own while invisible. Tried on Discord 2.0.102227, December 26, 2026: the badge and its tooltip show in a profile; the tooltip's place was off, and the fix for that is not tried. Missing: the member list, and the account popout at the bottom left |
| ReadAllNotificationsButton | ✅ Works | Tried December 25, 2026. Its new gray look has not been tried |
| Translate | ✅ Works | Tried December 25, 2026. Missing: the chat bar button opening its window, turning green, and shift or right click |

## Icons

Vencord's exact icons show after names and next to translations. The toolbar over a
message, the menus and the chat bar have Discord's closest ones instead, which works: on December 25,
2026 Discord crashed right after that toolbar got ours, and why is not known yet. If it
crashes like that again, `~/.config/waveycord-mod/last-crash.txt` has where.

## MessageLogger

| Part | Status | Notes |
| --- | --- | --- |
| Keeps your own deleted messages | ✅ Works | Tried December 25, 2026 |
| Keeps what others delete | ⬜ Not tried | |
| Logs edits | ✅ Works | Tried December 25, 2026 |
| Edits above the message, with formatting | ✅ Works | Tried December 25, 2026 |
| Red text | ✅ Works | Tried December 25, 2026 |
| Red overlay | ⬜ Not tried | |
| No hover buttons on deleted messages | ✅ Works | Tried December 25, 2026 |
| Remove Message History, deleted | ✅ Works | Tried December 25, 2026 |
| Remove Message History, edited | ✅ Works | Tried December 25, 2026 |
| Toggle Deleted Highlight | ⬜ Not tried | |
| Clear Message Log | 🔧 Fixed, try again | Removes messages in the same way |
| Edit history window | Missing | |
| Collapse Deleted | Missing | |
| Gray images on deleted messages | Missing | |
