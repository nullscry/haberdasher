#!/bin/bash
# Started by the app through pkexec, so there is one password dialog for the
# whole run. Output goes to a log that the app follows: closing the app can't
# break off a package transaction.
#
#   run-as-root.sh PICKS_FILE ANSWERS_FOLDER [ansible-playbook options]
set -euo pipefail
export LC_ALL=C.UTF-8
cd "$(dirname "$(readlink -f "$0")")/.."
log="${HABERDASHER_LOG:-/var/log/haberdasher.log}"
picks=$1 answers=$2
shift 2
user="$(id -nu "${PKEXEC_UID:?start this through pkexec}")"

# One run at a time; the lock lasts as long as this script or the playbook.
exec 9>>"$log"
if ! flock -n 9; then
    echo "haberdasher is already running. Follow it with: tail -f $log" >&2
    exit 75
fi
: >"$log"

run() {
    # shellcheck source=lib/deps.sh
    . lib/deps.sh
    find_missing_deps
    if [ "${#need[@]}" -gt 0 ]; then
        echo "Installing ${need[*]}..."
        dnf install -y "${need[@]}"
    fi
    export ANSIBLE_CONFIG="$PWD/ansible.cfg"
    # Lists the changes for the app's last page. Without the bytecode setting,
    # root would leave a __pycache__ in the package's folder.
    export ANSIBLE_CALLBACK_PLUGINS="$PWD/app/callback" ANSIBLE_CALLBACKS_ENABLED=changes PYTHONDONTWRITEBYTECODE=1
    args=(-i inventory.yml site.yml --limit generic -e "@$picks" -e "target_user=$user" -e "confirm_dir=$answers" "$@")
    # For the progress bar.
    echo "Steps: $(ansible-playbook "${args[@]}" --list-tasks 2>/dev/null | grep -c 'TAGS: \[' || true)"
    exec ansible-playbook "${args[@]}"
}

(run "$@") </dev/null >>"$log" 2>&1 &
playbook=$!
tail --pid="$playbook" -s 0.3 -n +1 -f "$log" || true
wait "$playbook"
