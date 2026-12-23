<div align="center">

# PixelTrail

**See where your cursor has been. Discover the screen you use every day.**

A desktop app in development for turning mouse movement into exploration maps, heatmaps, and replayable trails — with data stored on your device.

![Status: early development](https://img.shields.io/badge/status-early_development-eab308?style=flat-square)
![First targets: Windows 11 and GNOME on Wayland](https://img.shields.io/badge/first_targets-Windows_11_%7C_GNOME_Wayland-2563eb?style=flat-square)
![Planned engine: Rust](https://img.shields.io/badge/planned_engine-Rust-dea584?style=flat-square)
![Planned desktop shell: Tauri 2](https://img.shields.io/badge/planned_desktop-Tauri_2-24c8db?style=flat-square)

[Install](#install) · [Explore the vision](#the-idea) · [Project status](#project-status) · [Roadmap](#roadmap) · [Contribute](#contributing)

</div>

---

> [!IMPORTANT]
> **PixelTrail is an early prototype.** Exploration maps, heatmaps, replay, deletion, encrypted storage and the GNOME top bar menu work in testing on GNOME 50 and 51 (Wayland). The Windows code is written but has not been run on Windows yet. Achievements, export and signed updates do not exist yet.

## Install

For 64-bit Intel and AMD computers running **GNOME 50 or 51 on Wayland**. Other desktops are not supported yet.

**Fedora 44 and 45**

```bash
sudo dnf install https://github.com/MustafArikan/PixelTrail/releases/latest/download/pixeltrail-x86_64.rpm
```

**Ubuntu 26.04 and 26.10, Debian unstable**

```bash
curl -fLo /tmp/pixeltrail.deb https://github.com/MustafArikan/PixelTrail/releases/latest/download/pixeltrail-amd64.deb
sudo apt install /tmp/pixeltrail.deb
```

**openSUSE Tumbleweed**

```bash
sudo zypper install --allow-unsigned-rpm https://github.com/MustafArikan/PixelTrail/releases/latest/download/pixeltrail-x86_64.rpm
```

**Arch Linux**

```bash
mkdir pixeltrail && cd pixeltrail
curl -fLO https://github.com/MustafArikan/PixelTrail/releases/latest/download/PKGBUILD
makepkg -si
```

### Then turn on the top bar menu

GNOME finds new extensions only at login, so **log out and back in**, then run:

```bash
gnome-extensions enable pixeltrail@mustafarikan.dev
```

Click the PixelTrail icon in the top bar and choose **Start tracking**.

### Update or remove

There is no package repository yet, so run the install command again to update. To remove the app:

| Distribution | Command |
|---|---|
| Fedora | `sudo dnf remove pixel-trail` |
| Ubuntu, Debian | `sudo apt remove pixel-trail` |
| openSUSE | `sudo zypper remove pixel-trail` |
| Arch Linux | `sudo pacman -R pixeltrail-bin` |

Your history stays in `~/.local/share/pixeltrail` until you delete that folder.

## The idea

Your cursor travels across your screen all day. PixelTrail aims to make that journey visible.

Imagine a map that gradually fills in as you move your mouse. Switch to a heatmap to see where the pointer spends time, or replay a recorded session to follow its path. Compare days, explore individual monitors, and discover the parts of your desktop you rarely reach.

The first prototype runs on **GNOME with Wayland**; Windows 11 x64 comes next. The design separates the background tracking engine from the interface, so closing the window can release its resources while tracking continues under your control.

## Planned features

| Feature | What it will do |
|---|---|
| **Pixel exploration** | Reveal the screen positions your cursor has visited and show an exploration percentage. |
| **Estimated trails** | Connect recorded positions in a separate layer to visualize the likely path between them. |
| **Two heatmaps** | Show estimated time spent in an area or movement distance through it. |
| **Session replay** | Play back recorded cursor paths, change playback speed, and skip idle periods. |
| **Daily history** | Explore daily, weekly, and monthly summaries with visible recording gaps. |
| **Multiple monitors** | Track each display while accounting for layout, rotation, and scaling changes. |
| **Achievements** | Mark exploration milestones using clearly defined measurements. |
| **Data controls** | Pause tracking, choose replay retention, delete history, and export or restore data. |

### What counts as a visited pixel?

PixelTrail will distinguish between two things:

- **Observed positions:** locations actually reported by the operating system. These determine the main exploration percentage.
- **Estimated coverage:** pixels along a line drawn between consecutive observations. These help visualize a path, but do not prove the cursor visited every pixel on that line.

The measurement follows the cursor's active point — the point used to click — rather than the whole cursor icon. Display scaling can also affect how a reported position maps to the screen's pixel grid.

Missing samples, pauses, and display changes will be shown as gaps instead of being silently connected.

## Privacy by design

The implementation is planned around these defaults:

- **You start tracking.** Recording begins only after an explicit choice, with a visible status and an easy pause control.
- **Your history stays local.** No account, cloud synchronization, or telemetry is planned for the initial product.
- **Movement only.** No keystrokes, screenshots, window titles, URLs, clipboard contents, or click contents are collected.
- **Replay is optional.** Detailed replay recording starts disabled; when enabled, its default retention is 30 days.
- **Encrypted storage.** Local history will use SQLCipher, with its key kept in the operating system's credential store.
- **Clear deletion controls.** Removing a day will also update the maps, summaries, and achievements derived from it.
- **Separate choices for startup and updates.** Automatic startup and update checks will be optional and disabled by default.

These are implementation requirements, not claims about protections already shipped. Cursor coordinates and timestamps can still reveal usage patterns, so they are treated as sensitive data.

## Project status

| Available now | Still to build |
|---|---|
| Rust tracking engine with observed and estimated coverage | Achievements and weekly or monthly summaries |
| GNOME/Wayland capture and a top bar menu with today's map | Verification of the Windows capture on real devices |
| Encrypted local history (SQLCipher), deletable by day | Exporting and restoring data |
| Desktop window: live map, time and movement heatmaps, optional replay | Windows installer build and signed updates |
| RPM and DEB packages, and a PKGBUILD for Arch | |

## Build from source

Requires Rust, Node 22 and the WebKitGTK and OpenSSL headers:

```bash
sudo dnf install webkit2gtk4.1-devel openssl-devel                             # Fedora
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libssl-dev   # Ubuntu, Debian
```

```bash
git clone https://github.com/MustafArikan/PixelTrail.git
cd PixelTrail/apps/desktop
npm install
npx tauri build --no-bundle
../../scripts/install-gnome-extension.sh   # then log out and back in
gnome-extensions enable pixeltrail@mustafarikan.dev
```

The command line works without the window: `cargo run -p pixeltrail-engine -- track`, `stop`, `status`, or `map <dir>`.

`scripts/package-linux.sh` builds the release packages into `target/packages`. They contain their own OpenSSL, which needs a full Perl to build. Pushing a tag such as `v0.1.0` builds and publishes them on GitHub.

On Windows, building the encrypted database also needs Visual Studio Build Tools and [Strawberry Perl](https://strawberryperl.com/).

## Roadmap

Development is organized around verified milestones:

1. **Validate the foundations** — confirm Windows coordinate handling and a reproducible SQLCipher build.
2. **Build the core** — implement display layouts, bounded event queues, pixel maps, and compressed movement blocks.
3. **Deliver the Windows prototype** — connect capture, encrypted persistence, and a basic exploration interface.
4. **Complete the experience** — add heatmaps, history, replay, retention, exports, and achievements.
5. **Prepare Windows 1.0** — test recovery, accessibility, performance, installation, and signed updates.
6. **Expand platform support** — implement and validate macOS and Linux support separately.

The full [implementation roadmap](roadmap.md) contains step-by-step tasks, dependencies, test scenarios, and release gates. It is currently written in Turkish; this README provides the English overview.

### Platform plan

| Platform | Planned scope |
|---|---|
| **Windows 11 x64** | First prototype and first complete release |
| **macOS** | Later milestone, including permissions and Retina display validation |
| **Linux / X11** | Later milestone, with explicitly labeled position sampling |
| **Linux / Wayland** | GNOME 50 and 51 prototype through a Shell extension; other compositors are not supported |

Only the Linux prototype has packages. Windows ARM64 and older Windows versions are outside the initial support target.

## Planned architecture

```mermaid
flowchart LR
    A[Windows cursor events] --> B[Bounded event queue]
    B --> C[Rust tracking engine]
    C --> D[Pixel maps and summaries]
    C --> E[Compressed movement blocks]
    D --> F[Encrypted local database]
    E --> F
    F --> G[Restricted local API]
    G --> H[Tauri desktop interface]
```

The engine will own capture, processing, and storage. The interface will request only the data it needs through a local named pipe. It will not have direct database access.

Slow disk writes or a busy interface must not block the mouse callback. Queues and caches will have explicit limits, and any dropped observations will be recorded as gaps.

### Technology choices

| Area | Planned stack |
|---|---|
| Background engine | Rust and native Windows APIs |
| Desktop interface | Tauri 2, React, TypeScript, and Vite |
| Map rendering | WebGL2, with a limited Canvas2D fallback |
| Exploration maps | Tiled bitsets: compact grids with one bit per pixel |
| Movement compression | Delta encoding and Zstandard |
| Local database | SQLCipher through `rusqlite` |
| Key protection | Secret Service (Linux), Credential Manager (Windows) |
| Engine–UI communication | Access-restricted Windows named pipes |
| Verification | Rust tests and benchmarks, UI tests, and real Windows device testing |

Dependency versions will be pinned when the build environment is established. Performance budgets in the roadmap are acceptance targets, not measured results.

## Repository layout

Some directories are still placeholders for the planned implementation.

```text
PixelTrail/
├── apps/gnome-extension/  # Reports the cursor on GNOME/Wayland
├── apps/desktop/
│   ├── src/               # React interface
│   └── src-tauri/         # Tauri shell and engine bridge
├── crates/
│   ├── core/              # Platform-independent data and algorithms
│   ├── platform/          # Capture and display interfaces
│   ├── platform-windows/  # Windows integration
│   ├── codec/             # Movement block format and compression
│   ├── storage/           # Encryption, database, and recovery
│   ├── protocol/          # Engine–UI message definitions
│   ├── engine/            # Background process and tray controls
│   └── cli/               # Diagnostics and benchmark tools
├── packaging/             # Package recipe for Arch Linux
├── docs/                  # Specifications, decisions, and verification
├── scripts/               # Development and packaging automation
├── tests/fixtures/        # Synthetic test data
├── .github/workflows/     # Builds and publishes releases
├── roadmap.md             # Detailed implementation plan (Turkish)
└── Özet.txt               # Original architecture notes (Turkish)
```

## Contributing

Early contributions can help clarify requirements, review the architecture, or identify Windows edge cases before implementation begins.

1. Read the [roadmap](roadmap.md) and identify the milestone your change supports.
2. [Open an issue](https://github.com/MustafArikan/PixelTrail/issues) to discuss substantial changes before implementing them.
3. Keep a pull request focused on one problem and explain the intended behavior.
4. Include relevant verification and update any affected documentation.

Use synthetic movement data in tests and examples. Please do not include personal tracking history, encryption keys, or credentials in issues or pull requests.

See [Build from source](#build-from-source) for the build commands.

## License

[MIT](LICENSE)

---

Created by [Mustafa Arıkan](https://github.com/MustafArikan).

Interested in the journey? Star the repository to bookmark it, or watch it for development updates.
