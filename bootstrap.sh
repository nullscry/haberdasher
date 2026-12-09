#!/usr/bin/env bash
# Clean Fedora -> this setup. Run as your normal user (it asks for sudo):
#
#   ./bootstrap.sh                         set up this machine
#   ./bootstrap.sh --tags all,upgrade      ...and do a full dnf + Flatpak update (fresh install)
#   ./bootstrap.sh --check --diff          dry run: show what would change (drift check)
#   ./bootstrap.sh --tags gaming           one part only (tags: see site.yml)
#   HOST=my-laptop ./bootstrap.sh          use that machine's host_vars (and hostname)
#
# Any other arguments go straight to ansible-playbook.
#
# Your own machines: put an inventory.yml (+ host_vars/, and optionally a
# local.yml playbook with its roles/) in ~/.config/haberdasher/, or
# point PRIVATE_DIR at another folder. See examples/private/.
# (~/.config/fedora_post_install/, the folder's old name, still works.)
set -euo pipefail
cd "$(dirname "$(readlink -f "$0")")"

if [ "$(id -u)" -eq 0 ]; then
    echo "Run this as your normal user; it asks for the sudo password." >&2
    exit 1
fi

# sudo and Ansible both prompt for the password on the terminal.
if [ ! -t 0 ]; then
    echo "Run this from a terminal: it needs to ask for your sudo password." >&2
    exit 1
fi

config="${XDG_CONFIG_HOME:-$HOME/.config}"
private="${PRIVATE_DIR:-$config/haberdasher}"
# Fall back to the folder used before the project was renamed.
if [ -z "${PRIVATE_DIR:-}" ] && [ ! -e "$private" ] && [ -e "$config/fedora_post_install" ]; then
    private="$config/fedora_post_install"
fi
host="${HOST:-$(hostname -s)}"
playbooks=(site.yml)
if [ -f "$private/inventory.yml" ] && grep -qE "^ +${host}:" "$private/inventory.yml"; then
    echo "Using $private/inventory.yml for '$host'."
    inventory="$private/inventory.yml"
    # Private extras run after the public playbook, in the same run.
    [ -f "$private/local.yml" ] && playbooks+=("$private/local.yml")
else
    echo "No '$host' in $private/inventory.yml: using 'generic' (defaults + hardware detection)."
    echo "See examples/private/ for per-machine settings."
    inventory=inventory.yml
    host=generic
fi

# Ansible itself comes from Fedora's repos.
need=()
command -v ansible-playbook >/dev/null 2>&1 || need+=(ansible-core)
# Ask Ansible itself, so a pip/uv-installed Ansible with its own collections counts too.
if ! command -v ansible-galaxy >/dev/null 2>&1 \
    || ! ansible-galaxy collection list community.general 2>/dev/null | grep -q '^community\.general '; then
    need+=(ansible-collection-community-general)
fi
rpm -q python3-libdnf5 >/dev/null 2>&1 || need+=(python3-libdnf5)
if [ "${#need[@]}" -gt 0 ]; then
    echo "Installing ${need[*]}..."
    sudo dnf install -y "${need[@]}"
fi

exec ansible-playbook -i "$inventory" "${playbooks[@]}" --limit "$host" --ask-become-pass "$@"
