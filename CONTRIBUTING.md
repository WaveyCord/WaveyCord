# Development

## Where changes belong

- `src/runtime/`: preload entrypoint (`native.rs`), logging, storage, HTTP helper, and crash/compatibility reporting.
- `src/cli/`: CLI commands, operating-system launch/library selection, shortcuts, and background update checks.
- `src/binary/`: static ELF parsing (`elf.rs`) and embedded host library/export evidence (`host.rs`).
- `src/api/`: shared plugin APIs (HTTP, Flux, messages, menus, views, badges, theme, send).
- `src/engine/`: binary indexing, locators (`find/`), hook engine (`hook/`), and patch installer (`patch/`).
- `src/guard/`: crash attribution and frame-stall protection.
- `src/patches/`: native settings adapter.
- `src/plugins/`: typed plugin definitions (one folder per plugin).
- `src/ui/`: native GPUI bindings, styling (`style.rs`), plugin catalog, and settings kit.
- `scripts/macos-launch.sh`: disposable macOS bundle preparation and signing.
- `harness/`: offline sandboxed test harness (`start.sh`, `src/`, `test/`).

## Change Discord

Each change is a `Patch`. One that only a single plugin is there for lies next to it, in
`patch.rs`, with how it is found in `find.rs`, and is listed under the plugin's `patches`.
One that several plugins use belongs to an API, is listed in `PATCHES` in `src/api/mod.rs`,
and under `needs` of each plugin that does not work without it:

```rust
pub(crate) static PATCH: Patch<Links> = Patch {
    name: "Link warnings",
    find: |discord| find(discord.index),
    replacement: &[
        function(|found| found.judge, &JUDGE, judge_detour),
        function(|found| found.download, &DOWNLOAD, download_detour),
    ],
    ..Patch::BASE
};
```

- `find` looks in the program for what the patch needs, by what it does.
- `replacement` has what to change of that: a `function`, one `call`, or a `byte`.
  `keep` only keeps a function, to call it.
- `min_version` and `max_version` say which versions of Discord it is for. Where two need
  different patches, list both under one name.
- `predicate` says whether it is wanted, as Discord starts.
- `ready` keeps what else was found.

A patch that does not fit is left out, also if its detour would not pass on all that
Discord gives the original. `waveycord-mod check` tries all of them against a version.

## Try it without your account

`harness/start.sh DISCORD OUT [STEPS]` runs an unpacked `phoenix-…` folder with Waveycord in
a box: offline, with an empty home, on a screen that nobody sees. `harness/src/index.js` answers
in place of Discord's servers and signs in a made-up account, whose server, people and
messages are in `harness/src/mock/world.js`. `OUT` gets the logs and pictures. It needs `bwrap`,
`kwin_wayland`, `Xwayland`, `import`, `xdotool`, `curl`, `openssl` and `node`, and
`waveycord-mod prepare` first.

`STEPS` is a script with what to do once signed in, such as

```bash
click 38 108          # Opens the server.
event MESSAGE_DELETE '{"id":"…","channel_id":"2000000000000000011"}'
shot deleted          # Leaves OUT/deleted.png.
```

Settings to start with go in `OUT/home/.config/waveycord-mod`.

## Add a plugin

Create a folder in `src/plugins/` whose `mod.rs` has a `PLUGIN: Plugin`: its name and
description, whether it is required, its `patches` and what it `needs`, how it starts, and
its `controls` and `page`. Add it to `PLUGINS` in `src/plugins/mod.rs`, take it out of
`src/plugins/planned.rs`, which has those still to be written, and give it a row in
`STATUS.md`.

The current CoreUtils plugin is required. Others have a switch, and
what they keep goes through `src/storage.rs`. Vencord's JavaScript plugins do not run here.

## Native patch rules

Use Waveycord's locators, as in `src/engine/find/`, rather than build-specific
addresses. Discover
and validate every function and layout before installing a hook. Keep native
function ABIs explicit, use ARM64 return-slot thunks where required, and call
the original renderer outside the plugin's own page.

Do not change account flags, credentials, network responses, or server
permissions. Do not reconstruct missing native layouts by guessing offsets.
Unsupported builds should remain unactivated and report the failed locator.

Use `host::libraries` to inspect the host's version evidence and `host::symbol`
only for real dynamic exports. A dependency name in the inventory is not a
callable crate. Do not fabricate exports, assume a stable Rust ABI, or download
a second copy of a library just to label an already embedded host capability.

Run format, tests, and Clippy before committing. A successful loader smoke check
does not establish visual correctness: verify settings on the actual client.
macOS changes also require a hardware test; CI compilation is not a substitute.
