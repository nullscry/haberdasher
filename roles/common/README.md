# common

Shared steps other roles call with `import_role` + `tasks_from`; it is not in
`site.yml` itself.

- `confirm_dnf` (`confirm_title`, `confirm_packages`): shows the dnf
  transaction for driver / kernel-module packages and installs them only after
  you type `yes` (skipped with `-e confirm_drivers=false`).
- `kernel_args` (`kernel_args`): adds missing kernel command-line arguments
  with grubby, after the same confirmation.
- `copr` (`copr`: `owner/project`): enables a COPR repository once.
- `ask`: the question both of those use, on the terminal or in the app.
