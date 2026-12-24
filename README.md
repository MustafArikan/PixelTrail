<div align="center">

# PixelTrail

**See where your cursor has been.**

PixelTrail turns your mouse movement into a map of your screens: where you have been, where you linger and how you got there. Everything stays on your computer.

[Install](#install) · [First steps](#first-steps) · [Privacy](#privacy) · [Questions](#questions) · [Build from source](#build-from-source)

![The PixelTrail window: a monitor and a laptop on a desk, with the paths of the cursor drawn on their screens](docs/screenshots/map-light.png)

</div>

## What it does

- **Map:** your real monitors on a desk, filling in as the cursor visits new places.
- **Heatmaps:** where the cursor rests, and where it moves the most.
- **Replay:** play back a day. Off until you turn it on.
- **Top bar menu on GNOME, icon next to the clock on Windows:** today's map, one click away.

<img src="docs/screenshots/top-bar.png" width="480" alt="The top bar menu with today's share, a small map, and buttons to stop tracking and open the map">

PixelTrail is young. Expect rough edges, and please [report them](https://github.com/MustafArikan/PixelTrail/issues).

## Install

| Your system | Status | How |
|---|---|---|
| Fedora 44, 45 | Works | [One command](#fedora) |
| Ubuntu 26.04, 26.10, Debian unstable | Installs; little tested | [Two commands](#ubuntu-and-debian) |
| openSUSE Tumbleweed | Installs; little tested | [One command](#opensuse-tumbleweed) |
| Arch Linux | Installs; little tested | [Three commands](#arch-linux) |
| Windows 11 | Preview; little tested | [Installer](#windows) |

On Linux you need the **GNOME desktop, version 50 or 51**, on Wayland. `gnome-shell --version` shows yours. KDE Plasma, Hyprland, Sway and other desktops do not work. All packages are for 64-bit Intel and AMD processors.

### Fedora

```bash
sudo dnf install https://github.com/MustafArikan/PixelTrail/releases/latest/download/pixeltrail-x86_64.rpm
```

Now [turn on the top bar menu](#turn-on-the-top-bar-menu-linux).

### Ubuntu and Debian

```bash
curl -fLo /tmp/pixeltrail.deb https://github.com/MustafArikan/PixelTrail/releases/latest/download/pixeltrail-amd64.deb
sudo apt install /tmp/pixeltrail.deb
```

Now [turn on the top bar menu](#turn-on-the-top-bar-menu-linux).

### openSUSE Tumbleweed

```bash
sudo zypper install --allow-unsigned-rpm https://github.com/MustafArikan/PixelTrail/releases/latest/download/pixeltrail-x86_64.rpm
```

Now [turn on the top bar menu](#turn-on-the-top-bar-menu-linux).

### Arch Linux

```bash
mkdir pixeltrail && cd pixeltrail
curl -fLO https://github.com/MustafArikan/PixelTrail/releases/latest/download/PKGBUILD
makepkg -si
```

Now [turn on the top bar menu](#turn-on-the-top-bar-menu-linux).

### Turn on the top bar menu (Linux)

PixelTrail needs its GNOME extension to see the cursor. The package already contains it.

1. **Log out and back in.** GNOME only finds new extensions at login.
2. Run:

   ```bash
   gnome-extensions enable pixeltrail@mustafarikan.dev
   ```

The PixelTrail icon appears in the top bar.

### Windows

1. Open the [latest release](https://github.com/MustafArikan/PixelTrail/releases/latest) and download `pixeltrail-windows-x64-setup.exe`. Releases before 0.1.1 do not have it.
2. Run it. The installer is not signed, so Windows may warn you. To continue, choose **More info**, then **Run anyway**.
3. Open **PixelTrail** from the Start menu.

The PixelTrail icon appears next to the clock, bright while tracking. Windows may keep it behind the **^** arrow; drag it out to always see it. Click it for today's map, or right-click it to stop tracking and quit.

## First steps

1. Choose **Start tracking** in the window, in the top bar menu on GNOME, or from the icon next to the clock on Windows.
2. Move your mouse and watch the map fill in.
3. Close the window whenever you like. Tracking continues until you choose **Stop tracking** or log out.

After you log in again, start tracking again. PixelTrail never starts by itself.

## Privacy

- **Only cursor positions and your monitor layout are recorded.** No keys, clicks, window titles, websites or screenshots.
- **Nothing leaves your computer.** There is no account, cloud or telemetry.
- **Your history is encrypted.** The key is kept in your system's password store.
- **Nothing is recorded while the screen is locked.**
- **You can delete one day or everything** under **History**. Replay data is deleted after 30 days.

## Questions

<details>
<summary><b>How do I update?</b></summary>

Install again the same way. PixelTrail does not look for updates by itself.
</details>

<details>
<summary><b>How do I remove it?</b></summary>

| System | How |
|---|---|
| Fedora | `sudo dnf remove pixel-trail` |
| Ubuntu, Debian | `sudo apt remove pixel-trail` |
| openSUSE | `sudo zypper remove pixel-trail` |
| Arch Linux | `sudo pacman -R pixeltrail-bin` |
| Windows | **Settings › Apps › Installed apps** |

Your history stays until you delete it. To delete it too, use **History** in the app before you remove it.
</details>

<details>
<summary><b>The icon is not in the top bar</b></summary>

Log out and back in, then run `gnome-extensions enable pixeltrail@mustafarikan.dev` again. If GNOME says that the extension does not exist, check that `gnome-shell --version` shows 50 or 51.
</details>

<details>
<summary><b>Why is my percentage so small?</b></summary>

It counts single pixels, and a Full HD screen has two million of them. Only positions that the system reported count. The lines between them are drawn as an estimated path and are not part of the percentage.
</details>

## Build from source

You need [Rust](https://rustup.rs) and [Node.js 22](https://nodejs.org).

<details>
<summary><b>Linux</b></summary>

```bash
# Fedora
sudo dnf install webkit2gtk4.1-devel openssl-devel
# Ubuntu, Debian
sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libssl-dev
```

```bash
git clone https://github.com/MustafArikan/PixelTrail.git
cd PixelTrail/apps/desktop
npm install
npx tauri build --no-bundle
../../scripts/install-gnome-extension.sh
```

Then [turn on the top bar menu](#turn-on-the-top-bar-menu-linux).
</details>

<details>
<summary><b>Windows</b></summary>

Also install the Visual Studio Build Tools with the C++ workload, and [Strawberry Perl](https://strawberryperl.com).

```powershell
git clone https://github.com/MustafArikan/PixelTrail.git
cd PixelTrail\apps\desktop
npm install
npx tauri build --no-bundle
..\..\target\release\pixeltrail-desktop.exe
```
</details>

<details>
<summary><b>How the code is organized</b></summary>

| Folder | Contents |
|---|---|
| `crates/core` | Maps, heatmaps and movement data, the same on every system |
| `crates/storage` | Encrypted database (SQLCipher) |
| `crates/engine` | The recorder, and a command line: `track`, `stop`, `status`, `map` |
| `crates/platform-windows` | Reads the cursor on Windows |
| `apps/gnome-extension` | Reads the cursor on GNOME, and the top bar menu |
| `apps/desktop` | The window (Tauri, React, WebGL) |

Every change to `main` is tested and packaged by GitHub Actions. Pushing a tag such as `v0.1.1` publishes a release.

The [roadmap](roadmap.md) and the [design decisions](docs/decisions) are in Turkish.
</details>

## Contributing

Bug reports and ideas are welcome in the [issues](https://github.com/MustafArikan/PixelTrail/issues). For a larger change, open an issue first. Please never attach your own tracking history.

## License

[MIT](LICENSE) © [Mustafa Arıkan](https://github.com/MustafArikan)
