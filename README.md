<p align="center"><img src="assets/icon.png" width="96" alt=""></p>
<h1 align="center">DimDial</h1>
<p align="center">A tiny monitor brightness and dimming tool for the Windows tray.<br><a href="README.tr.md">Türkçe</a></p>

<p align="center"><img src="assets/panel.png" width="360" alt="The panel: one slider per monitor. The right part of the slider is the monitor's own backlight, the left part is extra dimming."></p>

DimDial does two jobs with one slider per monitor:

- **Real brightness.** Sets the monitor's own backlight over DDC/CI.
- **Below zero.** When the backlight is already at 0, the same slider keeps going and dims the picture with a click-through black layer, up to 90%.

If a monitor doesn't answer DDC/CI, it still gets a slider that uses the layer only.

## Features

- Finds every connected monitor by itself, including several of the same model. Plugging and unplugging is picked up while it runs.
- `Ctrl+Win+↑` / `Ctrl+Win+↓` changes all monitors, `Ctrl+Win+Home` turns dimming off and on.
- Dimming doesn't show up in screenshots.
- Optional: no dimming while a full-screen game or film is in front, start with Windows.
- The monitor is written to only after you let go of the slider, never on every step.
- No network code, no installer, no admin rights. Settings live in one small text file next to the program.

## Download

1. Get the zip from [Releases](https://github.com/aliieroglu/dimdial/releases) and unpack it.
2. Run `DimDial.exe`. The sun icon appears in the tray, possibly behind the `^` arrow.

To add it to the Start menu, run this in the unpacked folder:

```powershell
powershell -ExecutionPolicy Bypass -File .\install.ps1
```

The program is not code-signed, so Windows may warn you the first time. You can read the source and build it yourself instead (see below).

Needs 64-bit Windows 10 (2004 or later) or Windows 11. The interface is in English or Turkish; it follows Windows and can be switched from the right-click menu.

## Compared with Twinkle Tray

[Twinkle Tray](https://github.com/xanderfrangos/twinkle-tray) is the well-known open source tool for this, and it does far more. DimDial exists because I wanted something very small that could also go darker than the monitor's minimum.

| | DimDial 0.1.0 | Twinkle Tray 1.17.2 |
|---|---|---|
| Built with | Rust, plain Windows API | Electron |
| Processes | 1 | 5 |
| Memory (private bytes) | **2.2 MB** | 281.6 MB |
| Size on disk | **0.4 MB** | 297 MB |
| Backlight over DDC/CI | Yes | Yes |
| Extra dimming below 0 | Yes | Not found |
| Monitors without DDC/CI | Dimming layer | Not adjustable¹ |
| Laptop built-in screen | Dimming layer only | Real brightness |
| Contrast, HDR/SDR brightness, power | No | Yes |
| Time of day and idle rules | No | Yes |
| Per-monitor hotkeys, normalization | No | Yes |
| Languages | English, Turkish | Many |
| Usage data | None | On by default, can be turned off² |
| Track record | New, tested on one PC | Years of use, thousands of users |

**Pick Twinkle Tray** if you want schedules, contrast, laptop brightness, themes or your own language. **Pick DimDial** if you only want a slider, care about memory, or need to go darker than 0.

<details>
<summary>How this was measured</summary>

One Windows 11 PC, two monitors, December 2026, both programs idle in the tray. Memory is the sum of "private bytes" over all processes of the program (`PrivateMemorySize64` in PowerShell). Task Manager counts differently and shows lower numbers for both. Your numbers will differ.

¹ On the test PC, a Philips 222E that doesn't answer DDC/CI could not be adjusted.
² From the source of 1.17.2: app version, Windows version and a random ID are sent to Google Analytics about every 29 minutes while the setting is on. Its settings page says so and says no personal info is sent.

</details>

## Known limits

- The Start menu and a few other Windows surfaces can stay bright above the layer.
- Games in exclusive full screen may not be dimmed. In other games the layer can affect latency or variable refresh rate; use the full-screen option in the right-click menu.
- The mouse pointer may not be dimmed.
- VGA/DVI adapters, docks and some monitors don't pass DDC/CI. Many monitors have a DDC/CI switch in their own menu.

## Build

Needs [Rust](https://rustup.rs) with the MSVC toolchain and the Windows SDK.

```powershell
cargo build --release
cargo test
```

`install.ps1` also installs a build from `target\release`.

## License

[MIT](LICENSE). Not affiliated with Twinkle Tray.
