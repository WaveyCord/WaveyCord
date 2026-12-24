# WaveyCord

Native Rust client mod for Discord Phoenix. Linux on x86-64 is locally tested.
macOS support is paused: hooking now goes through WaveyCord's own engine, which
does not support macOS yet, so there the mod reports so and leaves Discord alone.
The installer and launcher below still build and run.
This is not an Electron/Vencord injection.

## Build and launch

```sh
cargo build --release --locked
target/release/waveycord-mod install
target/release/waveycord-mod launch
```

Quit an already-running vanilla Discord first. A second launch normally hands
off to that instance rather than loading the mod.

- **Linux:** starts the official `~/.local/bin/discord-canary` updater launcher
  with the native adapter. Install adds a separate application-menu shortcut.
- **macOS:** install creates `~/Applications/Waveycord.app`. Launch discovers
  native Phoenix in standard locations, including versioned Canary installs.
  A nonstandard bundle can be selected from the terminal:

  ```sh
  WAVEYCORD_DISCORD_APP="/path/to/Discord Development.app" \
    target/release/waveycord-mod launch
  ```

  Build on the Mac using the same architecture as Phoenix. Launch makes and
  ad-hoc signs a disposable copy for loading the dylib; the installed app is
  untouched. Xcode Command Line Tools are required. Keychain access, Krisp,
  restricted entitlements, and updater relaunches may behave differently with
  an ad-hoc signature. No signature-requirement checks are bypassed. macOS
  runtime behavior has not been verified on hardware.

## Plugins and developer settings

The native **Waveycord** page follows Vencord's: how plugins work, a search, a card
for each plugin, then the required ones. Everything on it is Discord's own. Discord
has no ready-made card, so ours are its plain box with its own background, border
and theme colors. Vencord's type and tag filters are not there yet. Components that
cannot be located on a build are left out.

The list has every Vencord plugin that makes sense in the native client, with its
original authors and WaveyCord. Only CoreUtils and HideMedia work so far; the
others are definitions in `src/plugins/planned.rs` with a dimmed switch.

**CoreUtils** (Experiments in Vencord) is the required working plugin. It exposes all locally gated
settings pages, including Experiments, Build Overrides, and Developer Options.
Waveycord shares the Phoenix Dev page slot, retaining its original native
controls below the plugin catalog.

This changes local settings visibility only. It does **not** grant staff
membership, server permissions, paid access, or server-side features, and does
not change account flags or experiment assignments.

**HideMedia** follows Vencord's plugin: hover a message and press **Hide Media**
to hide its attachments, embeds, stickers and components, and **Show Media** to
bring them back. Both are in the message's context menu too. Messages that
contain one of your keywords, in their text, file names, embeds or stickers, are
hidden on their own; that part is Waveycord's. **Edit** on its card
opens the keywords in Discord's own modal. Keywords match whole words; `cat*` also
matches longer ones. Choices are kept in `~/.config/waveycord-mod/hide-media`.

## Plugin APIs

Plugins change Discord through `src/api`, on x86-64 Linux. A plugin calls
`api::install()` when it starts, then registers what it needs:

| API | What it does |
| --- | --- |
| `api::views` | Patches how a GPUI view draws, wherever it was made |
| `api::menus` | Adds items to the message, channel and group DM context menus |
| `api::messages` | Adds toolbar buttons to messages, and text below them |
| `api::parts` | Hides the emojis of a message |
| `api::modal` | Asks for text in Discord's own modal |
| `api::http` | Sends REST requests with Discord's own request function, reads the `X-Super-Properties` that client made, and passes, changes or blocks its requests |
| `api::flux` | Drops or changes gateway events before notifications and other listeners hear of them, and dispatches events to the client |

`HTTPUtils` and Flux belong to the old JavaScript client, so `http` and `flux` use
what replaced them here: Phoenix's API transport and its gateway. Requests leave
as the signed-in account; its token stays in memory, is never logged, and is
never shown to plugins. Stores read an event before `flux::intercept` can drop it.

All function discovery, hooking, and HTTP request handling are Waveycord's own
(`src/engine`). `http::send` calls the function Discord's own API client makes its
requests with, so Discord adds the headers, waits out rate limits and asks for a
captcha when one is due. Any status counts as an answer; an error means there was
none. It fails until Discord is connected.

`src/plugins/hide_media.rs` uses the first five. User, server and folder menus are not
supported yet. A new kind of view needs its method table located in
`src/api/views.rs`.

## Libraries already in Discord

```sh
waveycord-mod libs /path/to/discord-phoenix
```

The public Rust API `waveycord_mod::host::libraries(&bytes)` reports package
names and versions from retained Cargo/Bazel source paths, with byte offsets
for their evidence. Vendored libraries without a version are marked unknown.
It works on raw ELF or Mach-O bytes without downloading or installing crates.
The result is not a complete SBOM and does not guess stripped/private versions.

`waveycord_mod::host::symbol(c"export_name")` can resolve an actual dynamic
export belonging to the running executable. This does not make it safe to call:
the exact ABI, object layouts, ownership and render-thread requirements still
need to be verified. Discord's statically linked, hidden or inlined Rust crates
cannot be substituted for Cargo dependencies, and their build metadata cannot
be reconstructed from version strings.

No additional component framework, npm package, or recreated widget set is
provided. The existing settings adapter calls Discord's own located builders.

## Background update preparation

Every Waveycord launch starts a single background watcher. It checks the
versioned Canary install directory every three seconds and validates newly
downloaded executables with the adapter **before Phoenix's main function runs**.
Preparation exits without opening another client or accessing its accounts.

```sh
waveycord-mod prepare /path/to/discord-phoenix
waveycord-mod watch
waveycord-mod watch stop
```

The watcher records build/library size and modification time so unchanged,
successfully prepared builds are not repeatedly inspected. Failed preparations
retry after a minute. This is an advisory compatibility record, not a security
signature or a saved address cache.

On the next launch, hooks and native layouts are rediscovered and validated in
the new process. No ASLR addresses are reused and **no Discord executable is
patched on disk**. Unsupported builds are left unactivated with a diagnostic.
Future compatibility is not guaranteed; open the Waveycord launcher again if an
updater relaunch drops the injection environment.

Watcher state and logs:

- Linux: `${XDG_CACHE_HOME:-~/.cache}/waveycord-mod/updates/`
- macOS: `~/Library/Caches/Waveycord/updates/`

The watcher is not installed as a login service. It starts with Waveycord and
can be stopped independently. No mod binaries are downloaded automatically.

## Development

```sh
cargo test --release
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

See [CONTRIBUTING.md](CONTRIBUTING.md) for plugin and patch layout.
`plugins` lists the catalog. `inspect <binary>` is an ELF-only descriptor
diagnostic, not a visible-UI test.

## Remove

Quit the modded client and use Discord's original launcher.

```sh
target/release/waveycord-mod uninstall
```

This requests watcher shutdown and removes only Waveycord's unchanged shortcuts.
Source, build output, and diagnostic cache remain yours to keep or remove.

GPL-3.0-only. See [THIRD_PARTY.md](THIRD_PARTY.md) for third-party attribution
and license notices. Client mods may violate Discord's terms, cause crashes, or
lead to account restrictions. No warranty is provided.
