# haberdasher

System-level setup for a fresh **Fedora** install: drivers, codecs, gaming +
dev stacks, QoL tweaks. An **Ansible** playbook, run locally. Public repo
(MIT) that takes contributions: keep it generic. Personal configs (dotfiles)
are out of scope.

Maintainer-specific notes, if present, are in `CLAUDE.local.md` (gitignored).

## Public vs private
Nothing machine- or person-specific goes in this repo: no hostnames,
hardware models, monitor names, country/ISP workarounds, personal paths or
game names. Those live in the private overlay (`~/.config/haberdasher/`, old name `~/.config/fedora_post_install/`,
or `$PRIVATE_DIR`): `inventory.yml`, `host_vars/`, and an optional `local.yml`
playbook with its own `roles/`. `examples/private/` shows the shape.

## Running it
- `./bootstrap.sh` as the normal user, from a terminal (it asks for the sudo
  password; installs what `lib/deps.sh` finds missing from Fedora). It uses the private inventory when
  the hostname is in it (plus `local.yml` if present), otherwise the repo's
  `generic` host. Extra args go to `ansible-playbook`: `--check --diff` is the
  drift check, `--tags <role>` runs one part, `--tags all,upgrade` adds the
  full upgrade (fresh installs).
- The app (`app/`) starts `app/run-as-root.sh` through pkexec, always for
  `generic`: one password dialog, output in `/var/log/haberdasher.log`. Its
  choices are in `picks.json` in the private folder; `bootstrap.sh` passes them
  too for `generic`. Hosts in the private inventory use host_vars instead.
- Without sudo, `ansible-playbook site.yml --limit generic --check --diff -e ansible_become=false --tags user,kde`
  covers the user-level roles only.
- `tests/vm.sh 45` (`--kde`, `--rpm FILE`, `--picks FILE`) tests a real install in
  a throwaway VM (Podman + KVM, about 10 minutes): dry run, install, restart, and
  a second run that must change nothing. Logs: `~/.cache/haberdasher-vm/logs/`.
- A dry run must also reach the end on a fresh system, where the repositories
  and packages of earlier tasks aren't there yet: see the note in `roles/codecs`.
- Ansible, the collection and ansible-lint are Fedora RPMs (`ansible-core`,
  `ansible-collection-community-general`, `python3-ansible-lint`); don't
  install them with pip/uv/galaxy.
- Lint: `ansible-lint` (config in `.ansible-lint`) and
  `ansible-playbook site.yml --syntax-check`. Both should be clean. Fedora's
  ansible-lint is older than upstream and refuses some config keys (e.g.
  `load-failure` in `warn_list`).

## Layout
- `site.yml`: the role list, tags and `when:` gates.
- `inventory.yml`: just `generic` (doesn't set the hostname).
- `group_vars/all.yml`: settings, opt-ins (`with_ollama`, `amd_overdrive`,
  `enable_sshd`, `with_control_room`, `confirm_drivers`) and every package list (`dnf_packages`,
  `flatpak_apps`, `flatpak_absent`, `gaming_packages`, `uv_tools`,
  `kde_unwanted`...), plus `steps`: the parts that aren't a plain package.
  The app reads these lists (keep `  - item  # comment`). Per-machine overrides go in the private host_vars
  (e.g. `proton_host_env`, `dnf_packages_host`).
- `app/`: the Rust/egui app. `catalog.toml` (what is shown) + `catalog.rs`
  (picks -> variables), `system.rs` (detection; keep in step with
  `roles/facts`), `run.rs` (pkexec, output parsing, answers to driver
  questions), `pages.rs` (each step). `cargo test` also draws every page into
  `app/target/screens/`. `callback/changes.py` (turned on by
  `run-as-root.sh` only) prints a `Changed: {json}` line per change for the
  Finish page. The parser relies on Ansible's task headers and on the
  task names in `roles/common/tasks/ask.yml`.
- `packaging/`: the RPM spec, menu entry and polkit policy (the password dialog's
  text; its path must stay `/usr/share/haberdasher/app/run-as-root.sh`).
  `.packit.yaml` builds it in COPR (`nullscry/haberdasher`) when a GitHub release
  (`vX.Y.Z`) is published; set the same version in `app/Cargo.toml` and the spec.
  A new file the playbook needs at the top level goes in the spec's `%install`.
- `roles/facts`: runs first; detects hardware from `lspci -k`, `lsusb`,
  chassis type and DMI vendor, and sets `has_nvidia`, `has_amd_dgpu`,
  `has_mt7922`, `has_logitech`, `is_asus_laptop`, `is_kde`,
  `machine_profile`, `target_user`/`target_home`. Every hardware step keys on
  its own fact. Don't add a per-machine branch for something that can be
  detected.
- Other roles: repos, codecs, network, gpu_nvidia, gpu_amd, apps,
  user_tools (runs as the user), gaming, hardware, kde, ollama,
  system_update (tag `upgrade`, `never` by default). Files a role installs
  live in its `files/`.
- `roles/common`: shared steps, called with `import_role` + `tasks_from`
  (not listed in site.yml). `confirm_dnf` previews a dnf transaction and
  waits for "yes", `kernel_args` does the same for grubby, and `copr`
  enables a COPR (via `dnf copr`; the community.general.copr module needs
  dnf4). Keep it `import_role` (static): included tasks would lose the
  role's tags, so `--tags gpu` would skip them, and ansible-lint can't
  follow `include_tasks` with `playbook_dir`.

## Rules for changes
- Driver / kernel-module / graphics-stack installs go through the `common`
  role's `confirm_dnf`, and kernel cmdline changes through its
  `kernel_args`, never a bare `dnf` task.
- RPM first; Flatpak/AppImage only when there's no RPM. Swapping one for the
  other goes in `flatpak_absent`.
- Everything in the lists can be deselected: a task that needs a package checks
  for it (`'uv' in dnf_packages_all`), and a new non-package part gets an entry
  in `steps` and a `when: "'name' in steps"`. Add either to `app/catalog.toml`.
- Ansible runs as root from the app and as the user from bootstrap.sh, so a
  per-user task needs `become: "{{ run_as_root }}"` and
  `become_user: "{{ target_user }}"`, not `become: false`.
- Tasks must be idempotent: a second run, and `--check`, should show no
  changes. `curl | sh` installers need `creates:` and `set -o pipefail` with
  bash. `get_url` without a checksum needs a `stat` gate to stay quiet in
  check mode.
- Installers shouldn't append to `~/.bashrc` (it may be a dotfiles symlink) when
  they have a way to turn it off (rustup `--no-modify-path`). If they don't
  (Spicetify), say so in the entry's `about` in `app/catalog.toml` and in the
  README's Security section.
- Package updates drop file capabilities; the setcap tasks (gamescope,
  sunshine) restore them on the next run.
- Comment the *why*.
