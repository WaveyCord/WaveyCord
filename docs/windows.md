# Windows

**Windows is unfinished.** The library builds there and its tests pass, and
`waveycord-mod check` reads Discord's Windows program. It cannot be loaded into Discord
yet, and most finders do not fit. Plugins report the platform as unsupported and Discord
is left as it is.

## Where it stands

| Part | State |
| --- | --- |
| Reading an x86-64 PE file | Written. Tested on a small file, on the test program itself, and read Discord 2.0.102170 and 2.0.102247 |
| Reading the running program | Written, compiles, never run inside Discord |
| Hooking | Written. Its tests are those of Linux, and pass on Windows |
| Finders against Discord's Windows build | 8 of 53 parts fit on 2.0.102247, see [below](#finders) |
| Launching, installing, watching updates | Not written. The commands say so |
| Crash guard and restarting | Partly, see [below](#other-gaps) |
| CI | No Windows job |

## Building

Tried with `x86_64-pc-windows-gnu` and Rust 1.101. `cargo build`, `cargo test`,
`cargo clippy --all-targets -- -D warnings` and `cargo fmt --check` pass. The TLS library
compiles C, so a MinGW-w64 GCC has to be on the `PATH`. The library is
`waveycord_mod.dll`.

`x86_64-pc-windows-msvc` has not been tried.

## Reading the program

`src/engine/image/pe.rs` handles:

- sections: those that stay mapped and can be read become segments. What is gone once
  loaded, such as `.reloc`, is left out;
- pointers: a file is laid out where it asks to be, so they hold as they are stored. In
  memory the loader has moved them, and `GetModuleHandleW` tells where to;
- function bounds: the table of functions that the exception directory names, `.pdata`.
  It has every start and end, so no padding counts as code. A part that is chained to an
  earlier entry is joined to it where it follows it, and is a function of its own where
  it does not.

A file is kept whole in memory, and only a section that is longer there than in the file
is copied. Discord's program is 580 MB.

To check: what Windows unwinds apart from a function, such as its cleanup, has entries of
its own in that table. Finders that count what a function calls may see less of it than
on Linux.

## Source paths

Discord's Windows build joins what is below a crate's `src` by backslashes:
`crates/client/src\ops\read_states.rs`. The finders look for 33 paths of Discord's source,
and all of them are in 2.0.102247 in that spelling only. `Index::naming` and
`Location::is_in` look for both.

## Finders

`waveycord-mod check` on Discord Canary 2.0.102247 for Windows says that these 8 of 53
parts fit: gray images, the warning about experiments, developer tools, recording
requests, the page of requests first, the page of elements, badges of muted servers, and
links pasted over text. None of them has run. A finder that fits says that what it looks
for is there, not that its detour takes what Windows passes.

The other 45 do not fit. What is known of why:

- The finders match instructions as Linux has them. `src/engine/trace.rs` has the
  argument registers of System V: `rdi`, `rsi`, `rdx`, `rcx`, `r8`, `r9`. 28 files name
  `rdi` or `rsi` themselves. Windows passes four arguments, in `rcx`, `rdx`, `r8` and
  `r9`, and the rest on the stack, above 32 bytes that the caller leaves free.
- `src/engine/find/arguments.rs` counts the arguments past the first six. "Link warnings"
  is found and then refused: `takes 5 arguments off the stack, not 0`. The check does
  what it is there for. What it compares with needs a count for Windows.
- Most of what draws fails at one place, "the builder of an element not found" in
  Discord's elements, which nearly every part needs.

Detours are `extern "C"`, which on Windows is the convention of Windows. Each signature
has to be read against the Windows build before it is trusted, those of the 8 too.

### Getting a build to check

A full distro, such as
`https://canary.dl2.discordapp.net/distro/phoenix/canary/win/x64/2.0.102247/full.distro`,
is one brotli stream that holds a tar archive. Its `files/DiscordCanary.exe` is the
program. In a folder named `phoenix-2.0.102247` the version is read from the path:

```sh
waveycord-mod check phoenix-2.0.102247/files/DiscordCanary.exe
```

This runs on any computer.

## Loading the library

Not written. Windows has nothing like `LD_PRELOAD`.

What is in place: the library's start is in `.CRT$XCU`, which runs as it is loaded, and
`native::initialize` tells the native client by its folder, `phoenix-` and a version, as
its program has the name of the older client.

Read on an installed stable Discord, 2.0.102170:

- `%LOCALAPPDATA%\Discord` holds the older client in `app-<version>` and the native one
  in `phoenix-<version>`, each with a `Discord.exe`. Canary's is `DiscordCanary.exe`.
- The `Discord.exe` beside them is the launcher. `launcher_settings.toml` has
  `distribution = "app"` or `"phoenix"`, and `install-state\phoenix.toml` has
  `next = "<version>"`.

Two ways in, neither tried:

- Start the native client's program suspended, have a thread in it load the library
  (`CreateRemoteThread` with `LoadLibraryW`), then let it run.
- Add the library to the imports of the new process in its memory, so that the loader
  brings it in before anything of Discord runs.

A library put next to the program under a name it loads anyway would be a file in
Discord's folder, which WaveyCord does not leave there.

To check on a computer with the native client:

- whether the program runs as usual when it is not its launcher that starts it, and what
  arguments the launcher gives it;
- whether the process lets its code be written to, as hooks do;
- what its helpers are started with. `native::is_helper` knows those of Linux.

## Trying it without an account

`harness/` is for Linux. Windows has nothing like it yet.

## Other gaps

- `crash.rs` and `recovery.rs` are Linux only.
- `guard.rs` keeps its notes on Windows and finds its own library, so a new build brings
  back parts that were left off. It looks for Discord's crash report where Linux has it
  below `%APPDATA%`, and where Windows has it is not known.
- Settings are kept in `%APPDATA%\waveycord-mod`.
- `host::symbol` reads the program's own exports.
- `src/windows/` has what `launch`, `install`, `prepare` and `watch` say for now.

## What is needed next

1. Arguments as Windows passes them in `src/engine/trace.rs` and
   `src/engine/find/arguments.rs`, then the finders one by one, each against a Windows
   build with `check`.
2. The launcher, and `install`.
3. A way to run Discord on Windows offline, as the harness does on Linux.
4. Someone with the native client on Windows to try it.

`src/api/mod.rs` and `src/patches/settings.rs` still allow Linux only. Open them to
Windows once `check` passes and the library has run in Discord.
