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
| DevTools | ✅ Works | Tried December 27, 2026: opening it. Only tried with a mock account: the window of their own, requests first, with bodies and whole addresses, laid out like Chrome's, overrides, hiding noise, all headers, JSON that opens and closes, showing private values, copying as cURL and as fetch, the page of elements, marking the selected one on the window, also at 150% scale, and picking one by pointing at it |
| DontRoundMyTimestamps | ⬜ Not tried | Written December 29, 2026 |
| ForceOwnerCrown | ✅ Works | Tried December 26, 2026 |
| HideMedia | ✅ Works | Tried December 25, 2026 |
| iLoveSpam | ⬜ Not tried | Written December 29, 2026 |
| MessageLogger | ✅ Works | Tried December 25, 2026, but for what is not tried below. |
| MutedServersActivityBadge | ✅ Works | Tried December 27, 2026 |
| NoBlockedMessages | ✅ Works | Tried December 27, 2026. Hiding unread `"NEW"` and date dividers on hidden blocked/ignored rows: fixed December 29, 2026, and not tried since |
| NoF1 | ⬜ Not tried | Written December 29, 2026. Takes effect on restart |
| NoMaskedUrlPaste | ✅ Works | Tried December 26, 2026 |
| NoMiddleClickPaste | ⬜ Not tried | Written December 29, 2026. Linux only |
| NoTypingAnimation | ✅ Works | Tried December 26, 2026 |
| PlatformIndicators | ✅ Works | Tried December 26, 2026, on Discord 2.0.102227: after names in messages, and in profiles inside Discord's box, with tooltips. The phone-shaped status in any color was wrong for people who are idle or on do not disturb: fixed December 26, 2026, and not tried since. Not told of by itself: your own while invisible. Missing: the member list, and the account popout at the bottom left |
| ReadAllNotificationsButton | ✅ Works | Tried December 25, 2026. Its new gray look has not been tried |
| SilentMessageToggle | ⬜ Not tried | Written December 29, 2026 |
| SilentTyping | ⬜ Not tried | Written December 29, 2026. Missing: `/silenttype` slash command and chatbox right-click context menu |
| StreamerModeOnStream | ⬜ Not tried | Written December 29, 2026 |
| Translate | ✅ Works | Tried December 25, 2026. Missing: the chat bar button opening its window, turning green, and shift or right click |
| Unindent | ⬜ Not tried | Written December 29, 2026. Applies to outgoing messages and edits |
| UnlockedAvatarZoom | ⬜ Not tried | Written December 29, 2026. Uses a dropdown (`2x`–`16x`) in settings instead of a slider |
| UnsuppressEmbeds | ⬜ Not tried | Written December 29, 2026. Missing: client-side `MANAGE_MESSAGES` permission check |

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
| Toggle Deleted Highlight | ✅ Works | Tried December 26, 2026 |
| Clear Message Log | ✅ Works | Tried December 26, 2026 |
| Edit history window | ⬜ Not tried | Written December 26, 2026. Shows the text without its formatting |
| Collapse Deleted | ⬜ Not tried | Written December 26, 2026. Off by default. Messages already on screen follow once Discord restarts |
| Gray images on deleted messages | ⬜ Not tried | Written December 26, 2026. Missing: the color coming back when hovered, emojis, and images in embeds that have text |

## Electron / web only

These plugins rely on Chromium, Electron, React, or the HTML DOM and do not apply to native GPUI Discord Phoenix:

| Plugin | Why it does not apply |
| --- | --- |
| CrashHandler | Recovers React ErrorBoundary crashes in the Electron renderer; Phoenix has no React tree (native crash recovery is handled by WaveyCord's built-in crash guard) |
| F8Break | Triggers a JavaScript `debugger;` breakpoint in Chromium DevTools; Phoenix has no JS runtime |
| NoDevtoolsWarning | Disables the Chromium DevTools console "HOLD UP" banner and token-hiding script; Phoenix has no Chromium DevTools console |
| ReactErrorDecoder | Decodes minified React error codes; Phoenix renders with GPUI, not React |
| ThemeAttributes | Adds HTML `data-*` attributes to DOM elements for CSS themes; Phoenix has no HTML DOM or CSS |
