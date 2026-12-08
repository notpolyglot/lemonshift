# Architecture

A small Rust app that drives AppKit and CoreGraphics directly through the [`objc2`](https://github.com/madsmtm/objc2) crates. It has three dependencies, all `objc2` bindings, and no serde.

## Source layout

```
Cargo.toml              Crate "lemonshift"; release profile: opt-level s, LTO, panic=abort, strip
packaging/Info.plist    Bundle metadata (LSUIElement = menu bar only, no Dock icon)
src/
  main.rs               App delegate: menu bar item, Settings window, timers, display/wake events
  config.rs             Settings (key=value file), schedule → tint maths, unit tests
  gamma.rs              Colour temperature → per-display gamma tables (CoreGraphics)
  login.rs              "Open at Login" LaunchAgent
scripts/
  build-app.sh          Builds and signs build/LemonShift.app (--install, --run, --dmg)
  make-icon.swift       Draws the app icon
  bump-version.sh       Bumps the version (Info.plist + Cargo.toml)
.github/workflows/build.yml   CI build and automatic releases
```

## How it works

- **Schedule (`config.rs`):** `Config::tint(now)` returns a strength from 0 to 100 for the current minute of the day. In Auto mode it starts at `start` at the on time, ramps linearly to `end` over `warmup_min`, holds, then fades to 0 over 20 minutes after the off time. Windows that cross midnight wrap correctly. Always On uses `end`, and Off is 0. The unit tests (`cargo test`) cover overnight and daytime windows, short windows, custom warm-ups and the defaults.
- **Defaults:** 21:00 → 07:00, start 60%, end 85%, warm-up 60 min.
- **Colour (`gamma.rs`):** strength maps to a colour temperature from 6500 K (neutral) down to 1200 K. That becomes RGB multipliers using Tanner Helland's black-body approximation, normalised so 6500 K is exactly neutral. Each display's original calibrated gamma table is read once (`CGGetDisplayTransferByTable`) and scaled per channel (`CGSetDisplayTransferByTable`). There's no overlay window or GPU work, and macOS restores the tables automatically if the process exits.
- **Keeping it applied (`main.rs`):** a 15-second timer re-evaluates the schedule and re-asserts the tables, because macOS can reset them. A CoreGraphics display reconfiguration callback and the wake notification trigger a clean re-read when displays change.
- **Settings window:** a plain `NSWindow` with time pickers and three sliders. Dragging a slider previews that tint for 1.5 seconds. Launching the app again while it's running opens Settings through a distributed notification.
- **Settings file:** `~/Library/Application Support/LemonShift/config.txt`, as `key=value` lines.
- **Open at Login (`login.rs`):** a per-user LaunchAgent (`~/Library/LaunchAgents/app.lemon.LemonShift.plist`) that relaunches after a crash but not after Quit. It's turned on automatically on first run.

## Migration from "BlueLight"

The app used to be called BlueLight. On launch, LemonShift:

1. **Copies** `~/Library/Application Support/BlueLight/config.txt` into its own folder, if it has no settings yet. The original isn't touched.
2. Replaces the old `com.bluelight.filter` login item with its own, so only one filter starts at login.
3. **Quits BlueLight** if it's running, because two filters would stack and over-tint the screen.

After that, you can delete `BlueLight.app`.
