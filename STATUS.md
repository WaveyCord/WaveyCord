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
| AlwaysTrust | ⬜ Not tried | |
| AnonymiseFileNames | ✅ Works | Tried December 25, 2026, its settings too |
| ClearURLs | ✅ Works | Tried December 25, 2026 |
| CoreUtils | ✅ Works | Tried December 25, 2026 |
| GifProviderSwitcher | ❌ Broken | Discord's server ignores the provider and always gives Klipy's GIFs, seen December 25, 2026 |
| HideMedia | ⬜ Not tried | |
| MessageLogger | 🟡 Partly | See below |
| PlatformIndicators | ⬜ Not tried | Only in messages so far. Missing: the member list, profile badges, the names of platforms when hovering, and coloring Discord's own mobile indicator |
| Translate | 🟡 Partly | Works: translating messages. Not tried: the note as Vencord has it, with its icon and a Dismiss link that reacts to hovering. Missing: the chat bar button opening Vencord's window, turning green, and shift or right click |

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
| Remove Message History, edited | 🔧 Fixed, try again | It crashed Discord, as did every menu item that draws a message again |
| Toggle Deleted Highlight | ⬜ Not tried | |
| Clear Message Log | 🔧 Fixed, try again | Removes messages in the same way |
| Edit history window | Missing | |
| Collapse Deleted | Missing | |
| Gray images on deleted messages | Missing | |

## Being ported

**ReadAllNotificationsButton** is not in WaveyCord yet. What was found in Discord 2.0.102220:

- Vencord has a "Read All" text button right below the home button, and acknowledges every
  unread server channel in bulk, which Discord's server keeps.
- One function draws each item of the server list by its number, and the home button is
  the first kind of item. The one that uses the text `rail-home` is it. Whether an item
  may be taller than Discord made it is still to be checked.
- `TextButton` is the same Mana component that Translate's Dismiss uses.
- Discord marks whole servers as read itself, in `ops/read_states.rs`, by its action
  `nav::MarkGuildRead` and the inbox's `mark_all_read`. Using that keeps its permission
  checks and tells the server.
