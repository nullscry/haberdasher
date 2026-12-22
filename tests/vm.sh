#!/bin/bash
# Installs everything for real in a throwaway Fedora VM, restarts it, and runs
# the playbook again: the second run must change nothing.
#
#   tests/vm.sh 45                 the playbook in this folder
#   tests/vm.sh 45 --rpm FILE      an RPM of haberdasher instead
#   tests/vm.sh 45 --kde           with the KDE desktop, for the kde role
#   tests/vm.sh 45 --picks FILE    another selection (JSON, like the app's picks.json)
#
# Needs podman and /dev/kvm; QEMU runs in a container. Uses 6 GB of memory and
# up to 60 GB of disk in ~/.cache/haberdasher-vm while it runs. Logs stay there.
# Hardware steps (NVIDIA, Radeon, ASUS...) don't run: a VM has none of it.
set -euo pipefail

# --- In the container: run the VM ---
if [ "${1:-}" = --inside ]; then
    release=$2 kde=$3
    cd /work
    options=(-i key -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o LogLevel=ERROR
        -o ConnectTimeout=5 -o ServerAliveInterval=20)
    vm() { ssh "${options[@]}" -p 2222 tester@127.0.0.1 "$@"; }
    say() { echo "[$(date +%T)] Fedora $release: $*"; }
    fail() {
        say "FAILED: $*"
        exit 1
    }

    ssh-keygen -q -t ed25519 -N '' -f key
    mkdir seed
    echo "instance-id: haberdasher-test" >seed/meta-data
    cat >seed/user-data <<END
#cloud-config
hostname: haberdasher-test
users:
  - name: tester
    shell: /bin/bash
    sudo: ALL=(ALL) NOPASSWD:ALL
    ssh_authorized_keys: ["$(cat key.pub)"]
END
    xorrisofs -quiet -volid cidata -joliet -rock -o seed.iso seed
    qemu-img create -q -f qcow2 -b /images/base.qcow2 -F qcow2 disk.qcow2 60G
    qemu-system-x86_64 -machine q35,accel=kvm -cpu host -smp 6 -m 6G -display none \
        -drive file=disk.qcow2,if=virtio,discard=unmap,cache=unsafe -drive file=seed.iso,media=cdrom,readonly=on \
        -nic user,model=virtio,hostfwd=tcp:127.0.0.1:2222-:22 -serial file:/logs/console.log &
    trap 'kill %1 2>/dev/null || true' EXIT

    wait_for_vm() {
        for _ in $(seq 60); do
            vm true 2>/dev/null && return
            kill -0 %1 || fail "QEMU stopped"
            sleep 3
        done
        fail "the VM can't be reached (see console.log)"
    }
    restart() {
        say "restarting"
        local before
        before=$(vm cat /proc/sys/kernel/random/boot_id)
        vm sudo systemctl reboot || true
        for _ in $(seq 60); do
            sleep 3
            [ "$(vm cat /proc/sys/kernel/random/boot_id 2>/dev/null || echo "$before")" = "$before" ] || return 0
        done
        fail "the VM didn't come back after a restart (see console.log)"
    }
    # Like the app: as root through its own script. Leaves the log in /logs.
    playbook() {
        local log=/logs/$1.log
        shift
        vm "rm -rf answers; mkdir answers; sudo PKEXEC_UID=\$(id -u) $folder/app/run-as-root.sh ~/picks.json ~/answers $*" >"$log" 2>&1 || {
            grep -A25 -E '^\[ERROR\]|^fatal|^failed' "$log" | head -60 || tail -40 "$log"
            fail "the playbook stopped (see ${log##*/})"
        }
        grep -A1 '^PLAY RECAP' "$log" | tail -1
    }
    nothing_changed() {
        grep -q 'changed=0 ' <<<"$(grep -A1 '^PLAY RECAP' "/logs/$1.log")" && return
        grep '^Changed: ' "/logs/$1.log" || true
        fail "$1 changed something"
    }

    wait_for_vm
    vm sudo cloud-init status --wait >/dev/null || true
    say "started, $(vm uname -r)"
    vm 'cat >picks.json' </input/picks.json
    if [ "$kde" = yes ]; then
        say "installing KDE"
        vm sudo dnf -y install @kde-desktop >/logs/kde.log 2>&1 || fail "KDE didn't install (see kde.log)"
    fi
    if [ -e /input/haberdasher.rpm ]; then
        vm 'cat >haberdasher.rpm' </input/haberdasher.rpm
        vm sudo dnf -y install ./haberdasher.rpm >/logs/rpm.log 2>&1 || fail "the RPM didn't install (see rpm.log)"
        folder=/usr/share/haberdasher
    else
        vm 'mkdir haberdasher && tar -xC haberdasher' </input/playbook.tar
        folder=/home/tester/haberdasher
    fi

    say "dry run on a fresh system: must get to the end"
    playbook fresh-dry-run --check --diff
    say "first run: install everything, update all packages"
    playbook first-run --tags all,upgrade
    restart
    failed=$(vm systemctl --failed --no-legend --plain)
    [ -z "$failed" ] || fail "services failed after the restart: $failed"
    say "second run: must change nothing"
    playbook second-run
    nothing_changed second-run
    say "dry run: must list nothing"
    playbook dry-run --check --diff
    nothing_changed dry-run
    say "PASSED"
    exit
fi

# --- On this machine: get everything ready and start the container ---
usage() {
    sed -n '2,/^set /{/^set /d;s/^# \{0,1\}//;p}' "$0"
    exit 2
}
[[ "${1:-}" =~ ^[0-9]+$ ]] || usage
release=$1 rpm='' picks='' kde=no
shift
while [ $# -gt 0 ]; do
    case $1 in
        --rpm) rpm=$(realpath "$2") && shift 2 ;;
        --picks) picks=$(realpath "$2") && shift 2 ;;
        --kde) kde=yes && shift ;;
        *) usage ;;
    esac
done
cd "$(dirname "$(readlink -f "$0")")/.."
[ -w /dev/kvm ] || { echo "/dev/kvm is missing or not writable: turn on virtualization in the BIOS." >&2; exit 1; }

cache=${XDG_CACHE_HOME:-$HOME/.cache}/haberdasher-vm
name=$release
[ $kde = no ] || name+=-kde
logs=$cache/logs/$name
mkdir -p "$cache/images" "$logs"
rm -f "$logs"/*.log
work=$(mktemp -d "$cache/run-$name.XXXX")
trap 'rm -rf "$work"' EXIT
mkdir "$work/vm" "$work/input"

# The cloud image, checked against Fedora's checksum.
site=https://dl.fedoraproject.org/pub/fedora/linux/releases/$release/Cloud/x86_64/images/
page=$(curl -fsSL "$site")
image=$(grep -oE 'Fedora-Cloud-Base-Generic-[0-9.-]+x86_64\.qcow2' <<<"$page" | head -1)
sums=$(grep -oE 'Fedora-Cloud-[0-9.-]+x86_64-CHECKSUM' <<<"$page" | head -1)
if [ ! -e "$cache/images/$image" ]; then
    echo "Downloading $image"
    # From a mirror. When it breaks off or crawls, go on from where it stopped.
    for try in 1 2 3 4 5; do
        curl -fsSL -C - --speed-limit 1000000 --speed-time 15 -o "$work/$image" "${site/dl./download.}$image" && break
        [ "$try" -lt 5 ] || exit 1
    done
    sum=$(curl -fsSL "$site$sums" | sed -n "s/^SHA256 ($image) = //p")
    echo "${sum:?no checksum for $image}  $work/$image" | sha256sum --check --quiet
    mv "$work/$image" "$cache/images/$image"
fi

if [ -n "$rpm" ]; then
    cp "$rpm" "$work/input/haberdasher.rpm"
else
    git ls-files -z --cached --others --exclude-standard | tar --null --files-from=- --ignore-failed-read -cf "$work/input/playbook.tar"
fi
# The lists' defaults are everything in them; these are off by default.
if [ -n "$picks" ]; then cp "$picks" "$work/input/picks.json"; else echo '{"with_control_room": true, "with_ollama": true, "enable_sshd": true}' >"$work/input/picks.json"; fi

podman build -t haberdasher-vm-test - >"$logs/container.log" 2>&1 <<'END' || { echo "The container didn't build: $logs/container.log"; exit 1; }
FROM registry.fedoraproject.org/fedora:45
RUN dnf -y install --setopt=install_weak_deps=False qemu-system-x86-core qemu-img xorriso openssh-clients && dnf clean all
END
podman run --rm --device /dev/kvm --security-opt label=disable \
    -v "$PWD/tests/vm.sh:/vm.sh:ro" -v "$cache/images/$image:/images/base.qcow2:ro" \
    -v "$work/input:/input:ro" -v "$work/vm:/work" -v "$logs:/logs" \
    haberdasher-vm-test bash /vm.sh --inside "$release" "$kde" || { echo "Logs: $logs"; exit 1; }
echo "Logs: $logs"
