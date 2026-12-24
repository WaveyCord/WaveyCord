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

- Plugins use `src/api` and never hook Discord themselves. When a plugin needs a
  new hook, add it to an API that others can use too.
- Never guess a patch, always read the phoenix binary and use accurate patches, so they work.
