"""Prints one "Changed: {json}" line per change, for the app's last page.

Only app/run-as-root.sh turns this on; runs from the terminal don't have it.
"""

import json

from ansible.plugins.callback import CallbackBase

DOCUMENTATION = """
name: changes
type: notification
short_description: Lists what changed, for the haberdasher app
description:
  - Prints a line of JSON for every changed task or loop item.
"""


def packages(results):
    """Sorts dnf's "Installed: name-version-release.arch" lines by what happened."""
    names = {"Installed": set(), "Removed": set()}
    for line in results:
        action, _, nevra = str(line).partition(": ")
        if action in names:
            names[action].add(nevra.rsplit("-", 2)[0])
    installed, removed = names["Installed"], names["Removed"]
    # dnf reports an update as the new version installed and the old one removed.
    sorted_names = {"Installed": installed - removed, "Updated": installed & removed, "Removed": removed - installed}
    return {action: sorted(found) for action, found in sorted_names.items() if found}


def path_in_diff(diff):
    """The file a diff is about: a dry run doesn't always return its path."""
    for part in diff if isinstance(diff, list) else [diff]:
        # Not after_header: for a copied file that is the playbook's own file.
        # Some modules add what the diff is of: "/etc/hosts (content)".
        path = str(part.get("before_header") or "").partition(" (")[0] if isinstance(part, dict) else ""
        if path.startswith("/"):
            return path
    return None


def path_in_task(args):
    """The path as written in the task, unless it has variables in it."""
    path = str(args.get("dest") or args.get("path") or "")
    return path if path.startswith("/") and "{{" not in path else None


class CallbackModule(CallbackBase):
    CALLBACK_VERSION = 2.0
    CALLBACK_TYPE = "notification"
    CALLBACK_NAME = "changes"
    CALLBACK_NEEDS_ENABLED = True

    def report(self, result):
        data = result.result
        if not data.get("changed"):
            return
        details = {}
        if not data.get("_ansible_no_log"):
            path = data.get("dest") or data.get("path") or path_in_diff(data.get("diff")) or path_in_task(result.task.args)
            label = self._get_item_label(data)
            if isinstance(data.get("results"), list):
                details = packages(data["results"])
            elif path:
                details = {"File": [str(path)]}
            elif isinstance(label, str):
                details = {"Item": [label]}
        role, _, task = result.task.get_name().rpartition(" : ")
        self._display.display("Changed: " + json.dumps({"role": role, "task": task, "details": details}))

    def v2_runner_on_ok(self, result):
        # Loops are reported item by item.
        if not result.task.loop:
            self.report(result)

    def v2_runner_item_on_ok(self, result):
        self.report(result)
