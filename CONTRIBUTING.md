# Development

## Where changes belong

- `src/native.rs`: preload entry, target check, plugin startup, failure reporting.
- `src/platform.rs`: operating-system launch and library selection.
- `src/updates.rs`: downloaded-build discovery and background compatibility checks.
- `src/host.rs`: embedded library/version evidence and actual executable exports.
- `src/plugins/`: Vencord-inspired, typed plugin definitions.
- `src/patches/`: native discovery, ABI validation, hooks, and original fallbacks.
- `src/ui/`: native GPUI bindings, the plugin catalog, and what plugins' settings are made of.
- `scripts/macos-launch.sh`: disposable macOS bundle preparation and signing.

## Change Discord

Each change is a `Patch`, listed in `PATCHES` in `src/api/mod.rs`:

```rust
pub(super) static PATCH: Patch<Links> = Patch {
    name: "Link warnings",
    plugins: &["AlwaysTrust", "ClearURLs"],
    find: |discord| links::find(discord.index),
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

## Add a plugin

Create a module under `src/plugins/` exporting a `PLUGIN: Plugin` constant with
an id, name, description, authors, availability, required state, and optional
`start` callback. Register it in `PLUGINS` in `src/plugins/mod.rs`.
Authors contain a display name and numeric Discord id; Waveycord uses the
unlinked placeholder `id: 0` (the equivalent of Vencord's `0n`).

Use `start: None` and `Status::Planned` for an unavailable plugin. Do not give
placeholders switches that imply they work. Native patches belong in a separate
module under `src/patches/`, not in the definition or renderer.

The current CoreUtils plugin is required. Others have a switch, and
what they keep goes through `src/storage.rs`. Vencord's JavaScript plugins do not run here.

## Native patch rules

Use Waveycord's locators in `src/engine/find/` rather than build-specific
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
