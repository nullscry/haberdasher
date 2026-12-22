# shellcheck shell=bash
# Sourced by bootstrap.sh and app/run-as-root.sh.

# Fills `need` with the Fedora packages this playbook can't run without.
find_missing_deps() {
    need=()
    command -v ansible-playbook >/dev/null 2>&1 || need+=(ansible-core)
    # Ask Ansible itself, so a pip/uv-installed Ansible with its own collections counts too.
    # (Not a pipe: grep -q closes it early, which pipefail reports as a failure.)
    if ! command -v ansible-galaxy >/dev/null 2>&1 \
        || ! grep -q '^community\.general ' <<<"$(ansible-galaxy collection list community.general 2>/dev/null)"; then
        need+=(ansible-collection-community-general)
    fi
    rpm -q python3-libdnf5 >/dev/null 2>&1 || need+=(python3-libdnf5)
    rpm -q python3-rpm >/dev/null 2>&1 || need+=(python3-rpm)
    # Desktop Fedora has these; a minimal install does not (the first two detect hardware).
    command -v lspci >/dev/null 2>&1 || need+=(pciutils)
    command -v lsusb >/dev/null 2>&1 || need+=(usbutils)
    command -v flatpak >/dev/null 2>&1 || need+=(flatpak)
}
