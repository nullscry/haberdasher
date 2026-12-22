<p align="center">
  <img src="app/art/logo.svg" alt="haberdasher logo: a hammer striking a glowing hat on an anvil, with sparks flying" width="300">
</p>

<h1 align="center"><img src="app/art/name.svg" alt="haberdasher" width="600"></h1>

<p align="center">
  <b>Turns a fresh Fedora into a gaming, development and multimedia PC.</b><br>
  <i>A haberdasher makes and fits hats. This one fits a Fedora.</i>
</p>

<p align="center">
  <a href="https://copr.fedorainfracloud.org/coprs/nullscry/haberdasher/package/haberdasher/"><img src="https://img.shields.io/badge/dynamic/json?url=https%3A%2F%2Fcopr.fedorainfracloud.org%2Fapi_3%2Fpackage%3Fownername%3Dnullscry%26projectname%3Dhaberdasher%26packagename%3Dhaberdasher%26with_latest_succeeded_build%3Dtrue&amp;query=%24.builds.latest_succeeded.source_package.version&amp;label=COPR&amp;logo=fedora&amp;logoColor=white&amp;color=51A2DA&amp;style=for-the-badge" alt="Version in COPR"></a>
  <a href="https://fedoraproject.org/"><img src="https://img.shields.io/badge/Fedora-44+-3C6EB4?style=for-the-badge&amp;logo=fedora&amp;logoColor=white" alt="Fedora 44 or newer"></a>
  <a href="https://docs.ansible.com/"><img src="https://img.shields.io/badge/Ansible-core-EE0000?style=for-the-badge&amp;logo=ansible&amp;logoColor=white" alt="Ansible core"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-FF9A2E?style=for-the-badge" alt="License: MIT"></a>
</p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="#what-you-can-pick">What you can pick</a> ·
  <a href="#the-terminal">Terminal</a> ·
  <a href="#hardware-detection">Hardware detection</a> ·
  <a href="#contributing">Contributing</a>
</p>

<p align="center">
  <img src="docs/screenshots/choose.png" alt="Choosing what to install, with the Gaming preset" width="900">
</p>

## Install

On Fedora 44 or 45 (x86_64):

```bash
sudo dnf copr enable nullscry/haberdasher
sudo dnf install haberdasher
```

Then open **haberdasher** from the application menu. Pick what you want, see what will change, and watch it happen. A dry run shows the changes without installing anything.

| | |
| --- | --- |
| ![Welcome page with the presets](docs/screenshots/welcome.png) | ![Review page](docs/screenshots/review.png) |
| ![Installing, with a question about the NVIDIA driver](docs/screenshots/question.png) | ![List of what changed](docs/screenshots/finish.png) |

It is safe to open again later: add apps, take back a tweak, or continue after a failed installation. It doesn't uninstall apps, except the KDE ones you tick on the Review page.

## What you can pick

Everything can be ticked or unticked by itself. Some of what is in there:

| | |
| --- | --- |
| 🔧 **Drivers and codecs** | NVIDIA driver, multimedia codecs, LACT for Radeon, asusctl, logiops |
| 🎮 **Gaming** | Steam, Wine, Protontricks, MangoHud, Gamescope, Sunshine, ntsync |
| 💻 **Development** | Zed, Godot, uv, Rust, Node.js, Go, Podman, Ollama |
| ⌨️ **Terminal** | Kitty, Starship, tmux, Vim, ripgrep, btop |
| 🎵 **Music and video** | Spotify, Clementine, Easy Effects, VLC, Jellyfin |
| 🎨 **Graphics and audio production** | Krita, Inkscape, Audacity, Ardour, LMMS |
| 📄 **Office and files** | LibreOffice, Calibre, Syncthing, qBittorrent, restic |
| 🔒 **Security** | KeePassXC, Bitwarden, Quad9 DNS, ClamAV |
| 🖥️ **[Control Room](https://github.com/nullscry/control-room)** | A control panel for your own Linux machines |

## About

I have been trying different linux distros in the past years and found myself coming back to Fedora a few times until I finally settled with it for my daily driver. I wanted to automate things I did after the initial installation, so here it is:

haberdasher tailors a fresh Fedora install (Workstation, KDE or another spin) into a gaming, development and multimedia workstation. It's an Ansible playbook that fits itself to the hardware it finds: drivers, codecs, gaming tools, development tools and a few quality-of-life tweaks. Run it again at any time: it only changes what is missing or has drifted, and `--check --diff` shows what that is without changing anything.

This repo only handles the **system-level** setup. Personal dotfiles (shell, terminal, KDE config, etc.) live in a separate repo and are managed with [GNU Stow](https://www.gnu.org/software/stow/).

## Other ways to run it

### The app from source

With Rust installed (`sudo dnf install cargo`):

```bash
git clone https://github.com/nullscry/haberdasher.git
cd haberdasher/app
cargo run --release
```

### The terminal

```bash
git clone https://github.com/nullscry/haberdasher.git
cd haberdasher
./bootstrap.sh --tags all,upgrade
```

Run it as your normal user; it asks for your sudo password. `bootstrap.sh` installs Ansible from the Fedora repos if needed, then runs `site.yml` for this machine. More ways to run it:

```bash
./bootstrap.sh                        # set up / bring back in line (no full upgrade)
./bootstrap.sh --check --diff         # dry run: what would change
./bootstrap.sh --tags gaming          # one part only
./bootstrap.sh -e with_ollama=true    # turn on an opt-in for this run
HOST=my-laptop ./bootstrap.sh         # use another machine's settings
```

Tags: `repos`, `codecs`, `network`, `gpu`/`drivers`, `apps`, `dev`, `gaming`, `hardware`, `kde`, `ollama`, `upgrade` (full dnf + Flatpak update, only when asked).

Driver installs and kernel command-line changes always show what they will do and wait for you to type `yes`. To skip the prompt, pass `-e confirm_drivers=false`.

## Layout

| Path | What |
| --- | --- |
| `site.yml` | The playbook: the list of roles and when each runs |
| `group_vars/all.yml` | Settings and package lists (dnf, Flatpak, uv tools, ...) for every machine |
| `app/` | The app; `app/catalog.toml` has the names, groups and presets it shows |
| `inventory.yml` | The default inventory: one `generic` machine |
| `examples/private/` | A starting point for your own machines' settings (see below) |
| `roles/<name>/` | One part of the setup: `tasks/`, plus the `files/` it installs |
| `roles/common/` | Shared steps other roles call: confirmed driver installs, kernel arguments, COPR repos |

The roles:

- **repos**: DNF defaults, RPM Fusion, OpenH264, Flathub
- **codecs**: full ffmpeg, the multimedia groups, VAAPI hardware encode (mesa freeworld)
- **network**: Quad9 DNS-over-TLS via systemd-resolved, NetworkManager-wait-online off, optional sshd
- **gpu_nvidia / gpu_amd**: the NVIDIA driver (akmod) + nouveau blacklist / LACT + nvtop for Radeon
- **apps**: the dnf and Flatpak apps, OpenTabletDriver, Sunshine
- **user_tools**: uv + Python tools, rustup, Zed, Spicetify, a Nerd Font, Starship
- **gaming**: Steam, Wine, MangoHud, gamescope, ntsync, split-lock penalty off, Steam ⇄ Heroic shared Proton folder, DLSS auto-update
- **hardware**: MT7922 wifi fixes, Logitech MX Vertical button remap (logiops), USB Ethernet autosuspend off, stable GPU names, ASUS fan curve
- **kde**: kitty as the terminal, removes the PIM suite and other unwanted apps
- **ollama**: optional, see below

### Hardware detection

The same playbook runs on laptops and desktops. Each hardware step checks for its own device:

| Step | Runs when |
| --- | --- |
| NVIDIA driver + nouveau blacklist | an NVIDIA GPU is present |
| LACT (AMD GPU control panel) + nvtop | a discrete AMD Radeon ("Navi") is present |
| asusctl + Performance fan curve | ASUS laptop |
| MT7922 wifi fixes | a MediaTek MT7922 card is present |
| logiops | a Logitech device is plugged in |
| KDE tweaks | Plasma is installed |

### Optional extras

Off by default. Turn them on in your machine's host_vars (see below) or with `-e name=true`:

- `with_ollama` installs [Ollama](https://ollama.com) (local LLM server).
- `amd_overdrive` adds `amdgpu.ppfeaturemask=0xffffffff` to the kernel command line so LACT can undervolt or overclock a Radeon. The fan curve and power limit work without it. It taints the kernel.
- `enable_sshd` enables the SSH server.
- `with_control_room` installs [Control Room](https://github.com/nullscry/control-room), a control panel for your own Linux machines.

### Your own machines (private settings)

Without any setup, the playbook runs as `generic`: the defaults plus hardware detection, without changing the hostname.

Per-machine settings stay out of this repo, in `~/.config/haberdasher/` (or the folder in `PRIVATE_DIR`; the old name `~/.config/fedora_post_install/` also works), so you can keep them in your own private dotfiles:

```
~/.config/haberdasher/
├── inventory.yml          # your hostnames, under the `workstations` group
├── host_vars/<host>.yml   # overrides of group_vars/all.yml for that machine
├── local.yml              # optional: your own extra tasks, run after site.yml
└── roles/                 # optional: roles used by local.yml
```

Copy `examples/private/` there to start. When the machine's hostname is in that inventory, `bootstrap.sh` uses it (and runs `local.yml` if there is one); otherwise it falls back to `generic`.

## After the first run

- LibreOffice Writer: Tools > Options > View, set the Icon Theme to Colibre (SVG+Dark).
- Reboot if drivers, kernel arguments or group membership changed.

## Contributing

Contributions are welcome! Fork the repo, make a branch and open a Pull Request.

### Guidelines
- Keep tasks idempotent: a second run should report no changes.
- Detect hardware instead of adding per-machine branches.
- Comment why a tweak exists, not just what it does.
- New packages and steps also go in `app/catalog.toml`, with a name and a short description (`cargo test` in `app/` checks it).
- Run `ansible-lint` and `./bootstrap.sh --check --diff` before submitting.

## Security

This playbook changes system settings and installs packages, some from third-party installers (`curl | sh`). Spicetify's installer also adds a PATH line to your shell's startup file (such as `~/.bashrc` and `~/.bash_profile`), even if that is a symlink into your dotfiles. Review it before running it on your system. Use at your own risk.

## License

This project is licensed under the MIT License. See the [LICENSE](LICENSE) file for details.

## Acknowledgments

- [RPM Fusion](https://rpmfusion.org/) for additional package repositories
