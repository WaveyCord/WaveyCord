# Working on WaveyCord

## UI: Discord's Mana components only

- Never build your own UI components. Everything WaveyCord shows inside Discord
  must be one of Discord's built-in Mana components: its buttons, switches,
  settings rows, text blocks, modals, text fields and icons.
- Never use operating-system dialogs or prompts, such as `kdialog` or `zenity`.
- Do not style a plain `Div` to look like a component: no hand-made cards,
  switches, buttons, borders, backgrounds or backdrops. A plain, unpainted `Div`
  may only place Mana components, for example in a column.
- If the Mana component you need cannot be located on a Discord build, leave that
  piece of UI out and log why. Do not draw a stand-in.

## Plugins

- A plugin can have patches of its own, in its own folder, for what only it changes. It
  describes them with the patches API (`Patch`, with its `find` and `replacement`), and
  that puts them in.
- Where an API in `src/api` already does it, use that instead. Something goes in
  `src/api` once more than one plugin needs it, not for one small patch.
- A plugin never hooks Discord itself: no function hooks, no writing to Discord's code or
  tables. What neither an existing API nor the patches API can do, a plugin cannot do.
- Never guess a patch, always read the phoenix binary and use accurate patches, so they work.
- `STATUS.md` has what is known to work. Update it when a plugin is added, changed or
  tried. Only what someone tried in a running Discord counts as working.
- Never assume. always verify something. do not write code until you have collected enough evidence from the binary that that's how it works.

## Small files

- Every plugin has a folder of its own in `src/plugins`. Its `mod.rs` has the plugin
  itself and how it starts; the rest goes in files by what they do, such as
  `settings.rs`, `page.rs`, and `tests.rs`.
- The same goes for everything else: once a file does more than one thing, or gets longer
  than about 300 lines, make it a folder and split it. Tables of data may be longer.

## Where things come from

- Never write in the code where something was copied or ported from: no project or
  author names, links, licenses or source file paths, also not in comments. A comment
  says what the code does.
- Keep that in `THIRD_PARTY.md`, and only there. Credits and copyright notices that a
  license asks for must be in it before the code goes in.

## Porting Vencord plugins: 1-to-1

- A plugin that Vencord has is ported 1-to-1. Its UI must be exactly the same: what
  it shows, where it shows it, its colors, its wording, its menu items, and its
  settings with their names, order, descriptions and defaults.
- Read the plugin's real source, its styles included, before writing any of it. Do
  not port from memory, and do not take a fork's additions for Vencord's own.
- Never make up UI that Vencord does not have, such as an extra line of text or a
  menu item under another name.
- Where Vencord shows a component, use the matching Mana component. Where it only
  restyles something of Discord's own, such as turning a message red, restyle that
  same thing: this is not building a component.
- If a part cannot be matched on Discord's native client, leave it out and say so in
  the README. Do not swap in something else without asking.
- Compare the result with Vencord point by point before calling a port done.


