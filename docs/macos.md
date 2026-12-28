# macOS

**macOS x86-64 patching is enabled (experimental).** WaveyCord has verified 50 of 53 parts
against Discord's Intel build 2.0.102247 — including every core requirement (UI elements,
the WaveyCord settings page, modals, menus, messages, icons, gateway, HTTP), all 17 DevTools
parts, and most plugins. On Apple Silicon, build for `x86_64-apple-darwin` and run under Rosetta.

## Where it stands

| Part | State |
| --- | --- |
| Reading an x86-64 Mach-O file | Works on Discord's |
| Reading the running program | Enabled for x86-64 (Intel / Rosetta) |
| Hooking | Enabled for x86-64 (`mach_vm_protect` + `VM_PROT_COPY`) |
| Launching, installing | `scripts/macos-launch.sh`, `scripts/macos-test.sh`, `src/install.rs` |
| Finders against Discord's macOS build | 50 of 53, see [below](#what-differs-in-discords-code) |
| arm64 | Not started |
| Crash guard and restarting | Partly Linux only, see [below](#other-gaps) |

## Loading the library

Two ways in:

- **`DYLD_INSERT_LIBRARIES`** (what the launcher does). Nothing in the program changes.
- **An added `LC_LOAD_DYLIB` command.** Needs room after the load commands and a rewritten
  executable, and has to be redone for every update. It gains nothing here, so it is not
  used.

Either way Discord's signature gets in the way. With the hardened runtime, dyld drops
`DYLD_*` variables and refuses libraries of another team (library validation). Editing the
executable breaks the signature, and Apple silicon runs no unsigned code. So the launcher
copies the app, and signs **the copy** ad hoc, with the hardened runtime and these
entitlements:

| Entitlement | What the copy gives up |
| --- | --- |
| `cs.allow-dyld-environment-variables` | Whoever sets its environment can inject into it |
| `cs.disable-library-validation` | It loads libraries signed by anyone |
| `cs.allow-unsigned-executable-memory` | It may make memory executable that nothing signed |

Running `waveycord-mod launch` on a Mac is choosing that. The installed Discord stays as it
is, and SIP and Gatekeeper are not touched.

To check on a Mac:

- The launcher signs with its own entitlements only, so those Discord had are gone from the
  copy. Under the hardened runtime, microphone and camera need their entitlements, so voice
  and video would likely fail. The app's own should be read with
  `codesign -d --entitlements -` and kept.
- The copy is another identity to macOS: expect permission prompts again, and Keychain
  items of the real app may be out of reach.
- Whether these three are enough to write over signed code. If the system kills the process
  at the first hook, the choices are `cs.disable-executable-page-protection` or signing the
  copy without the hardened runtime. Both give up more, so that needs to be decided and
  documented, not slipped in.

## Reading the program

`src/engine/image/macho.rs` handles:

- universal files, of which the x86-64 part is read;
- sections as segments, because `__TEXT` holds both code and text, which the index tells
  apart;
- pointers: `LC_DYLD_CHAINED_FIXUPS` (formats 2 and 6) are applied to a file. Older
  `LC_DYLD_INFO` programs hold their addresses already. In memory dyld has done it;
- ASLR: `_dyld_get_image_vmaddr_slide`;
- function bounds: `LC_FUNCTION_STARTS`. A program stripped of it is refused.
  `__unwind_info` and `__eh_frame` are not read.

Only starts are known, so a function's end includes the padding up to the next one. Finders
that pick functions by size may need looser bounds than on Linux.

## What differs in Discord's code

It is the same program with the same layouts, as far as seen, but another compiler target:

- All functions keep their frame in `rbp`. `src/engine/frame.rs` has the finders see that as
  offsets from `rsp`, as on Linux.
- Calls are direct, not through a table.
- Small steps are more often functions of their own, such as moving a view to the heap.
- What the Linux linker keeps once may be there several times, such as the names of icons.
- Discord starts itself over right away, with `DISCORD_DESKTOP_MALLOC_REEXEC` set, so that
  macOS takes its memory settings. WaveyCord does its work in that second start.
- **Some internal functions take other arguments.** What draws the settings pages has its
  page in `rdi`, where on Linux it comes later. So a function that is found is not enough:
  its detour has to be compared with the code too, or Discord would crash.

## Hooking

`src/engine/hook/x86.rs` is shared with Linux. `hook/macos.rs` gets a page near the target
with an `mmap` hint, reads protections with `mach_vm_region` and changes them with
`mach_vm_protect`, using `VM_PROT_COPY` to get writable copies of code pages. x86-64 needs
no instruction cache flush.

Its tests are those of Linux, and run on an Intel Mac. A test program has no hardened
runtime, so passing them says nothing about the signed copy of Discord.

## Apple silicon

Native code there is arm64, and none of the analysis reads it:

- 48 source files, some 7100 lines, use the x86-64 decoder's types: the index, the trace,
  most of `src/engine/find` and the plugins' finders. They match x86-64 instructions,
  registers and calling convention.
- arm64 passes arguments in `x0` to `x7` and returns large values through `x8`, not through
  a first argument, so detours of such functions need thunks.
- Addresses come from `adrp` pairs, so the index has to join instructions.
- A branch reaches 128 MB. Hooking needs other relocation, `sys_icache_invalidate`, and
  pages that are never writable and executable at once. Pages are 16 KB.

There are two ways forward.

1. **The x86-64 part under Rosetta**, if Discord ships one. It reuses the finders, which
   still have to fit: the compiler and calling convention are the same, the platform code
   is not. It needs the library built for `x86_64-apple-darwin`, and the launcher to start
   the program with `arch -x86_64`, passing `DYLD_INSERT_LIBRARIES` with `arch -e` as the
   system strips it on the way. Rosetta is on borrowed time: Apple has said that general
   support ends after macOS 27.
2. **arm64.** An arm64 decoder, an index and a trace of its own, every finder written and
   verified again, and a second hook backend. It lasts, and costs about as much as the
   finders did the first time.

**Recommended:** first learn which parts the app has. If there is an x86-64 one, run
`check` on it, which costs nothing, and get Intel or Rosetta working. That proves loading,
signing and hooking before arm64 is started.

## Other gaps

- `crash.rs` and `recovery.rs` are Linux only.
- `guard.rs` finds its own library through `/proc`, so on macOS rebuilding WaveyCord does
  not bring back parts that were left off. It looks for Discord's crash report where Linux
  has it, and where macOS has it is not known.

## What is needed next

1. The finders that every plugin needs: a node's typography, buttons, the settings page and
   gateway events. `waveycord-mod check` tells how many are left, on any computer.
2. For each detour, whether its arguments are the same.
3. A Mac to try loading, signing and hooking in Discord itself. Then `src/api/mod.rs` and
   `src/patches/settings.rs`, which only allow Linux, can be opened to macOS.

Discord offers its builds at the addresses in
[discord-versions](https://github.com/WaveyCord/discord-versions), under `osx-x64` and
`osx-arm64`: a tar, packed with Brotli, with the app in `files/`.
