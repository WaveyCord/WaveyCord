# WaveyCord Test Harness

Runs Discord Phoenix with WaveyCord inside an isolated, offline `bwrap` sandbox backed by a local mock Discord server and virtual display.

## Structure

```text
harness/
├── start.sh             Host entrypoint: validates dependencies, generates TLS certs, starts sandbox
├── package.json         Node.js package manifest and scripts
├── .prettierrc.json     Code formatting rules
├── scripts/
│   └── inside.sh        In-sandbox runner (mock server, virtual Wayland/Xwayland, Discord, step helpers)
├── src/
│   ├── index.js             Mock HTTPS + WebSocket server entrypoint
│   ├── config.js            Environment-driven configuration
│   ├── logger.js            Structured request/gateway file logger
│   ├── http/
│   │   └── routes.js        Mock Discord REST API + harness control routes
│   ├── mock/
│   │   └── world.js         Mock account, guild, channels, messages, and READY payloads
│   └── ws/
│       ├── gateway.js       Mock Discord Gateway WebSocket (with zstd-stream support)
│       ├── remote-auth.js   Automatic QR-code Remote Auth login flow
│       └── websocket.js     RFC 6455 WebSocket server framing
└── test/
    ├── routes.test.js
    ├── websocket.test.js
    └── world.test.js
```

## Prerequisites

- `bwrap`, `dbus-run-session`, `kwin_wayland`, `Xwayland`, `xdotool`, `import` (ImageMagick), `curl`, `openssl`, `node` (>= 22)
- Release build of WaveyCord (`cargo build --release`)
- Prepared Phoenix build (`waveycord-mod prepare <discord-phoenix>`)

## Usage

```bash
./harness/start.sh <phoenix-dir> <out-dir> [steps.sh]
```

### Environment Variables

| Variable | Default | Description |
| --- | --- | --- |
| `SCALE` | `1` | `GPUI_X11_SCALE_FACTOR` passed to Discord |
| `TIMEOUT_SECONDS` | `90` | Hard timeout for the sandboxed run |
| `SECONDS_TO_RUN` | `4` | Seconds to wait after Gateway `IDENTIFY` before running steps |
| `DISPLAY_WIDTH` | `1280` | Virtual display width |
| `DISPLAY_HEIGHT` | `800` | Virtual display height |

### Step Script Helpers

Any optional `steps.sh` sourced inside the sandbox can call:

- `shot <name>` — captures `OUT/<name>.png`
- `move <x> <y>` — moves pointer
- `click <x> <y> [button] [delay]` — clicks at coordinates
- `scroll <x> <y> <steps>` — scrolls down (`>0`) or up (`<0`)
- `key <keysym>` — sends a key press via `xdotool`
- `event <TYPE> <json>` — dispatches a mock Gateway event to Discord
- `world` — prints the current mock world JSON

### Running Harness Unit Tests

```bash
cd harness
npm run check
npm test
```
