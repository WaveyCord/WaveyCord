# WaveyCord

Vencord's plugins for Discord Phoenix, Discord's new native desktop client.

> [!WARNING]
> **You shouldn't use this right now, because it's so experimental.**

## What it is

WaveyCord is a native client mod written in Rust. It is not an Electron or Vencord
injection: the plugins are rewritten for the native client. No Discord executable is patched
on disk.

| Platform | Support |
| --- | --- |
| Linux, x86-64 | Supported and locally tested |
| macOS | Not working yet. You can help by [running a short test](#help-test-macos) |

Before you use it, know that:

- Client mods may break Discord's terms, cause crashes or get your account restricted.
- WaveyCord grants no staff membership, server permissions or paid access.
- Plugin requests to Discord leave as your signed-in account. Your token stays in memory,
  is never logged and is never shown to plugins.
- Translate sends message text to the providers you choose.

## Install and launch

You need a recent stable Rust toolchain. On Linux you also need Discord Canary, started
through its official updater launcher at `~/.local/bin/discord-canary`.

Clone this repository, then run these in its folder:

```sh
cargo build --release --locked
target/release/waveycord-mod install
target/release/waveycord-mod launch
```

**Quit any running Discord first.** Otherwise the new launch usually hands over to it, and
the mod does not load.

`install` adds a **Waveycord (Discord Phoenix)** entry to your application menu and a link
at `~/.local/bin/waveycord-mod`. Both point into the build folder, so keep it.

## Help test macOS

No plugin works on a Mac yet. This test tells whether macOS lets WaveyCord into Discord at
all. You need a Mac with macOS 13 or newer and 3 GB of free space. There is nothing to
build.

1. On a Mac with an M1 or newer, install Rosetta if you do not have it. Open **Terminal**
   and paste:

   ```sh
   softwareupdate --install-rosetta
   ```

2. Paste this, which downloads the test and runs it:

   ```sh
   cd ~/Desktop && curl -fL https://github.com/WaveyCord/WaveyCord/releases/download/mac-test/waveycord-mac-test.tar.gz | tar xz && ./waveycord-mac-test/test.sh
   ```

3. Wait a few minutes. It downloads 358 MB from Discord, then runs Discord for 20 seconds. A
   window may open; do not sign in.
4. Send back `waveycord-report.txt` from your desktop. It has your macOS version, your
   processor and what worked, and some error lines if Discord crashed.

The test uses a copy of Discord of its own, with an empty profile, and deletes it afterwards.
It does not use the Discord you have installed, or your account. The copy is signed again
with some of macOS's protections off, as WaveyCord could not be loaded otherwise. When you
are done, delete the folder `waveycord-mac-test` from your desktop.

## Plugins

Open the **Waveycord** page in Discord's settings. There you can search, filter and sort the
plugins, and turn them on. A gear on a card opens that plugin's settings in Discord's own
modal, over the list.

CoreUtils is required. HideMedia is on by default. All others start off. Dimmed switches are
plugins that are not written yet.

[STATUS.md](STATUS.md) says which plugins are known to work.

| Plugin | What it does | Good to know |
| --- | --- | --- |
| AlwaysTrust | Opens links and downloads without Discord's warnings | Known dangerous sites and links to other apps still ask |
| AnonymiseFileNames | Renames files you upload | Random characters, a name you choose or the time |
| ClearURLs | Removes tracking from links you send or edit | Downloads the ClearURLs rules from GitHub while on |
| CoreUtils | Opens hidden settings pages | See [below](#coreutils) |
| DevTools | Opens Discord's own developer tools in a window of their own with **Ctrl+Shift+I**, on its live list of requests, with the details of one next to it | **Elements** has the tree of all that is in Discord's window, in place of the page "Layers", next to what is known of the selected element. The one you select is marked on the window, with its size. **Pick an element** selects the next one you click there. In a request's details are all of its headers and its JSON to open and close, and it can be copied as cURL or fetch. Tokens and the like stay hidden there, and in what you copy, until you press **Show private values**: whoever gets yours can use your account. **Hide noise** leaves out what Discord sends all the time, like `/science`. Its settings have overrides: answers of yours for requests, which then never reach Discord. Exported recordings may have private codes and tokens in them |
| DontRoundMyTimestamps | Always rounds relative timestamps down | e.g. 7.6y becomes 7y instead of 8y |
| ForceOwnerCrown | Shows the server owner's crown in every server | |
| HideMedia | Hides the media in messages | See [below](#hidemedia) |
| iLoveSpam | Do not hide messages from likely spammers | Shows them inline instead of collapsing them |
| MessageLogger | Keeps deleted messages and shows edits | See [below](#messagelogger) |
| MutedServersActivityBadge | Keeps voice, stream and video badges on muted servers | |
| NoBlockedMessages | Hides blocked and ignored messages from chat completely | Can also ignore incoming ones in its settings |
| NoF1 | Disables the F1 help keybind | Takes effect after restarting Discord |
| NoMaskedUrlPaste | A link pasted over selected text replaces it | No masked link is made |
| NoMiddleClickPaste | Disables Linux middle-click paste | Linux only |
| NoTypingAnimation | Stops the typing dots from moving | Saves constant redrawing |
| PlatformIndicators | Shows which platform someone is online from | See [below](#platformindicators) |
| ReadAllNotificationsButton | Adds **Read All** to the server list | Marks every server as read, also on your other devices |
| SilentMessageToggle | Adds a chat bar button to toggle silent messages | Can auto-disable after sending or stay on across messages |
| SilentTyping | Hides your typing indicator from others | Chat bar toggle supported; `/silenttype` slash command and chatbox right-click menu are missing |
| StreamerModeOnStream | Automatically turns streamer mode on while you stream | Turns it back off when your stream ends |
| Translate | Translates messages | See [below](#translate) |
| Unindent | Trims shared leading indentation from fenced codeblocks | Applies to outgoing messages and edits |
| UnlockedAvatarZoom | Raises the max zoom in the avatar crop tool | Configurable from `2x` to `16x` (default `4x`) via dropdown in settings |
| UnsuppressEmbeds | Adds **Suppress Embeds** / **Unsuppress Embeds** to message menus | Works on your own messages or where you can manage messages; client-side permission check is missing |

### CoreUtils

Vencord calls this Experiments. It shows Discord's locally hidden settings pages, such as
Experiments and Developer Options. Experiments starts with a warning. Discord's original
developer controls stay below the plugin list.

This only changes which settings you see. It does not change account flags, experiment
assignments or anything on the server. Vencord's toolbar setting for the developer menu is
missing.

### HideMedia

Hover a message, or open its menu, and choose **Hide Media** or **Show Media**. This covers
attachments, embeds, stickers, components and emojis.

In its settings you can list keywords. Messages that contain one are hidden automatically.
This is a WaveyCord addition. Separate keywords with commas. They match whole words, and
`cat*` also matches longer ones.

### MessageLogger

Deleted messages that were on screen stay, in red text or under a red overlay. Edited
messages show what they said before. Right-click a message or its channel to remove what was
logged.

The log is only in memory. It holds the last 2000 messages and is gone when Discord closes.

Click "(edited)" for a window with everything the message has said. Images of deleted
messages are gray. **Collapse Deleted** in its settings puts deleted messages in one line, as
Discord does with blocked ones.

Missing: formatting in that window, color coming back when you hover a gray image, and gray
emojis.

### PlatformIndicators

Icons after names in messages, and in profiles, show the platform in the color of the status
there. Hover an icon for its name. Discord's phone-shaped status can take any status color.

Missing: the member list and the account popout at the bottom left.

### Translate

Hover a message, or open its menu, and choose **Translate**. The result appears below the
message.

Its settings choose the languages and the provider: Google, DeepL, Kagi, AI models, or a mix
of them that a model judges. All but Google need a key or session of your own. These are kept
in `~/.config/waveycord-mod/translate/settings.json`, which only you can read.

It can also translate your own messages before they are sent. The chat bar button turns that
on and off. The button's window, its green state and shift or right click are missing.

## Updates and crashes

Each launch starts a background watcher. When Discord downloads an update, the watcher
checks that the mod fits the new build, without opening another client. It is not a login
service.

The mod finds its hooks once for each build of Discord, which the watcher sees to before you
restart into an update, and keeps them in `~/.cache/waveycord-mod/found`. A part that does not
fit is left out and logged. Future Discord versions are not guaranteed to work. If an update restarts Discord
without the mod, launch WaveyCord again.

On Linux, if Discord crashes with WaveyCord in it, the watcher restarts it, at most three
times in ten minutes. A part of WaveyCord that acted right before the crash then stays off
until WaveyCord or Discord changes. Set `WAVEYCORD_NO_RESTART=1` to turn restarting off.

Watcher logs are in `${XDG_CACHE_HOME:-~/.cache}/waveycord-mod/updates/`.

Some plugins may not work on a version of Discord yet. At each start, WaveyCord asks
[WaveyCord/discord-versions](https://github.com/WaveyCord/discord-versions) which are known to
be broken on yours, and keeps those off. A notice over Discord's window then says so, until you
close it. All that GitHub gets to know is your version of Discord.

## Remove

Quit the modded Discord and use Discord's own launcher again. To remove the shortcuts:

```sh
target/release/waveycord-mod uninstall
```

This also asks the watcher to stop. The source, build output, settings and cache stay until
you delete them.

## For developers

[CONTRIBUTING.md](CONTRIBUTING.md) explains the layout, patches and how to add a plugin.

### Plugin APIs

What more than one plugin needs is in `src/api`: a plugin calls `api::install()`, then
registers what it wants. What only one plugin changes is a patch of its own, in its folder.

| API | What it does |
| --- | --- |
| `api::views` | Patches how a GPUI view draws |
| `api::menus` | Adds items to context menus |
| `api::messages` | Adds toolbar buttons and text below messages |
| `api::decorations` | Adds icons after names in messages |
| `api::badges` | Adds and removes profile badges |
| `api::composer` | Adds chat bar buttons |
| `api::rail` | Adds buttons to the server list |
| `api::texts` | Shows earlier texts above a message, takes clicks on "(edited)" and hides hover buttons |
| `api::theme` | Gives parts of the drawing other theme colors |
| `api::user` | Tells who is signed in |
| `api::modal` | Opens Discord's own modal, to ask for text or for what `ui::kit` draws |
| `api::http` | Sends REST requests through Discord's client, and changes, holds or blocks its requests |
| `api::flux` | Drops, changes or dispatches gateway events |

Stores have already read an event when `flux::intercept` sees it, so dropping it does not
undo that. User, server and folder menus are not supported yet.

### Checking a Discord build

```sh
target/release/waveycord-mod check /path/to/discord-phoenix 2.0.102227
```

With `--json`, it tells the same as data, and why each broken plugin is.

This lists what would break, without starting Discord. The version is optional.
[WaveyCord/discord-versions](https://github.com/WaveyCord/discord-versions) runs it on new
Discord versions and opens issues when something breaks.

```sh
target/release/waveycord-mod prepare /path/to/discord-phoenix  # run the mod's startup checks
target/release/waveycord-mod watch                             # run the watcher
target/release/waveycord-mod watch stop
```

### Libraries inside Discord

```sh
target/release/waveycord-mod libs /path/to/discord-phoenix
```

This reports Rust library names and versions found in the executable's source paths. It is
not a complete list, and these libraries cannot be used as Cargo dependencies.

### Development

```sh
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

`plugins` lists the catalog. `inspect <binary>` is a diagnostic for ELF binaries. Passing
tests does not show that a plugin works: try it in Discord and update STATUS.md.

## Licence and disclaimer

GPL-3.0-only. See [THIRD_PARTY.md](THIRD_PARTY.md) for third-party attribution and licence
notices. Client mods may break Discord's terms. No warranty is provided.
