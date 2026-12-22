//! Runs the playbook through pkexec and follows its output.
use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Read};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, MutexGuard};

const MAX_LINES: usize = 20_000;

/// A driver or kernel change the playbook is waiting on.
#[derive(Clone, Debug, PartialEq)]
pub struct Question {
    pub title: String,
    pub text: String,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Status {
    Running,
    Done,
    /// The password dialog was closed or the password was wrong.
    NotAllowed,
    /// Another run is still going.
    Busy,
    Failed,
}

/// A task that changed something.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Change {
    pub role: String,
    pub task: String,
    /// "Installed", "Updated", "Removed", "File" or "Item", with the names.
    pub details: BTreeMap<String, Vec<String>>,
}

pub struct Progress {
    pub lines: Vec<String>,
    pub status: Status,
    pub question: Option<Question>,
    /// Role of the current task, and all roles so far.
    pub roles: Vec<String>,
    pub task: String,
    pub changed: usize,
    pub changes: Vec<Change>,
    pub error: Option<String>,
    steps: usize,
    seen: usize,
    /// Output of the last "transaction" task.
    details: Option<Vec<String>>,
}

impl Default for Progress {
    fn default() -> Self {
        Self {
            lines: Vec::new(),
            status: Status::Running,
            question: None,
            roles: Vec::new(),
            task: String::new(),
            changed: 0,
            changes: Vec::new(),
            error: None,
            steps: 0,
            seen: 0,
            details: None,
        }
    }
}

impl Progress {
    pub fn fraction(&self) -> f32 {
        match self.status {
            Status::Done => 1.0,
            _ if self.steps == 0 => 0.0,
            _ => (self.seen as f32 / self.steps as f32).min(0.99),
        }
    }

    pub fn push(&mut self, line: &str) {
        let line = strip_ansi(line);
        // Written by callback/changes.py for the last page, not for reading.
        if let Some(change) = line.strip_prefix("Changed: ").and_then(|l| serde_json::from_str(l).ok()) {
            self.add_change(&change);
            return;
        }
        if let Some(task) = line.strip_prefix("TASK [").and_then(|l| l.rsplit_once(']')).map(|(t, _)| t) {
            self.start_task(task);
        } else if let Some(count) = line.strip_prefix("Steps: ") {
            self.steps = count.trim().parse().unwrap_or(0);
        } else if line.starts_with("skipping: ") {
            // In a dry run, or with confirm_drivers off, nothing is asked.
            self.question = None;
        } else if let Some(error) = line.strip_prefix("[ERROR]: ") {
            self.error = Some(error.to_string());
        } else if line.contains(" ok=") && line.contains(" unreachable=") {
            let changed = line.split_whitespace().find_map(|w| w.strip_prefix("changed="));
            self.changed = changed.and_then(|n| n.parse().ok()).unwrap_or(0);
        } else if let Some(details) = &mut self.details {
            details.push(line.clone());
        }
        if self.lines.len() == MAX_LINES {
            self.lines.drain(..MAX_LINES / 10);
        }
        self.lines.push(line);
    }

    fn add_change(&mut self, change: &serde_json::Value) {
        let text = |key: &str| change[key].as_str().unwrap_or_default().to_string();
        let (mut role, task) = (text("role"), text("task"));
        // Shared steps belong to the role that called them.
        if role == "common" {
            role = self.roles.last().cloned().unwrap_or_default();
        }
        // The items of a loop come one by one.
        if self.changes.last().is_none_or(|last| last.role != role || last.task != task) {
            self.changes.push(Change { role, task, ..Change::default() });
        }
        let (Some(last), Some(details)) = (self.changes.last_mut(), change["details"].as_object()) else { return };
        for (kind, names) in details {
            let names = names.as_array().into_iter().flatten().filter_map(|n| n.as_str().map(str::to_string));
            last.details.entry(kind.clone()).or_default().extend(names);
        }
    }

    fn start_task(&mut self, header: &str) {
        self.seen += 1;
        let (role, task) = header.split_once(" : ").unwrap_or(("", header));
        // Shared steps belong to the role that called them.
        if !role.is_empty() && role != "common" && self.roles.last().is_none_or(|r| r != role) {
            self.roles.push(role.to_string());
        }
        self.task = task.to_string();
        if let Some(title) = task.strip_suffix(": ask in the app") {
            let text = message(self.details.as_deref().unwrap_or_default());
            self.question = Some(Question { title: title.to_string(), text });
        } else if task.ends_with(": transaction") {
            self.details = Some(Vec::new());
        } else if !task.ends_with(": ask") {
            self.details = None;
        }
    }
}

/// The text of a debug task: `msg: |-` and an indented block, or one line.
fn message(lines: &[String]) -> String {
    let Some(at) = lines.iter().position(|l| l.trim_start().starts_with("msg:")) else { return String::new() };
    let first = lines[at].trim_start()["msg:".len()..].trim();
    if !first.starts_with('|') {
        let rest = lines[at + 1..].iter().map(|l| l.trim()).take_while(|l| !l.is_empty());
        let text = std::iter::once(first).chain(rest).collect::<Vec<_>>().join(" ");
        return text.trim_matches(['\'', '"']).to_string();
    }
    let body: Vec<&str> = lines[at + 1..].iter().map(|l| l.strip_prefix("        ").unwrap_or(l.trim_start())).collect();
    body.join("\n").trim_end().to_string()
}

pub fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' && chars.peek() == Some(&'[') {
            chars.next();
            for next in chars.by_ref() {
                if next.is_ascii_alphabetic() {
                    break;
                }
            }
        } else if c != '\r' {
            out.push(c);
        }
    }
    out
}

pub struct Run {
    progress: Arc<Mutex<Progress>>,
    answers: PathBuf,
}

impl Run {
    /// `notify` is called whenever there is something new to show.
    pub fn start(playbook: &Path, picks: &Path, options: &[&str], notify: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        // Private to the user, and gone after a restart.
        let runtime = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from).ok_or("XDG_RUNTIME_DIR isn't set")?;
        let started = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_millis());
        let answers = runtime.join(format!("haberdasher-{started}"));
        std::fs::create_dir(&answers).map_err(|e| format!("{}: {e}", answers.display()))?;
        let mut command = Command::new("setsid");
        command.args(["-w", "pkexec"]).arg(playbook.join("app/run-as-root.sh")).arg(picks).arg(&answers).args(options);
        Self::follow(command, answers, notify)
    }

    fn follow(mut command: Command, answers: PathBuf, notify: impl Fn() + Send + Sync + 'static) -> Result<Self, String> {
        let mut child = command.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().map_err(|e| e.to_string())?;
        let run = Self { progress: Arc::default(), answers };
        let notify = Arc::new(notify);
        let streams: [Option<Box<dyn Read + Send>>; 2] =
            [child.stdout.take().map(|s| Box::new(s) as _), child.stderr.take().map(|s| Box::new(s) as _)];
        let readers: Vec<_> = streams
            .into_iter()
            .flatten()
            .map(|stream| {
                let (progress, notify) = (run.progress.clone(), notify.clone());
                std::thread::spawn(move || {
                    let mut stream = BufReader::new(stream);
                    let mut line = Vec::new();
                    // Bytes, not `lines()`: that stops at the first invalid UTF-8.
                    while stream.read_until(b'\n', &mut line).is_ok_and(|n| n > 0) {
                        lock(&progress).push(String::from_utf8_lossy(&line).trim_end_matches('\n'));
                        line.clear();
                        notify();
                    }
                })
            })
            .collect();
        let (progress, folder) = (run.progress.clone(), run.answers.clone());
        std::thread::spawn(move || {
            let status = child.wait();
            for reader in readers {
                let _ = reader.join();
            }
            let mut progress = lock(&progress);
            progress.question = None;
            progress.status = match status.ok().and_then(|s| s.code()) {
                Some(0) => Status::Done,
                Some(126 | 127) => Status::NotAllowed,
                Some(75) => Status::Busy,
                _ => Status::Failed,
            };
            drop(progress);
            let _ = std::fs::remove_dir_all(folder);
            notify();
        });
        Ok(run)
    }

    pub fn progress(&self) -> MutexGuard<'_, Progress> {
        lock(&self.progress)
    }

    /// Answers the open question. The playbook goes on after "yes", else it stops.
    pub fn answer(&self, yes: bool) -> Result<(), String> {
        let Some(question) = self.progress().question.take() else { return Ok(()) };
        // Renamed into place, so the playbook never reads half an answer.
        let draft = self.answers.join(".draft");
        std::fs::write(&draft, if yes { "yes" } else { "no" })
            .and_then(|()| std::fs::rename(&draft, self.answers.join(question.title)))
            .map_err(|e| format!("Could not pass on the answer: {e}"))
    }
}

fn lock(progress: &Mutex<Progress>) -> MutexGuard<'_, Progress> {
    progress.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

/// A made-up run for screenshots.
#[cfg(test)]
pub fn sample(status: Status, asking: bool) -> Run {
    let mut progress = Progress::default();
    let output = if asking {
        tests::OUTPUT.to_string()
    } else {
        tests::OUTPUT.replace("ask in the app", "install") + "\n[ERROR]: Task failed: Could not reach download1.rpmfusion.org"
    };
    output.lines().for_each(|l| progress.push(l));
    if status == Status::Done {
        tests::CHANGES.lines().for_each(|l| progress.push(l));
    }
    progress.status = status;
    Run { progress: Arc::new(Mutex::new(progress)), answers: PathBuf::new() }
}

#[cfg(test)]
mod tests {
    use super::*;

    pub const OUTPUT: &str = "Steps: 10

TASK [gpu_nvidia : Something] ****
ok: [generic]

TASK [common : NVIDIA driver: transaction] ****
ok: [generic] =>\u{20}
    msg: |-
        Package        Arch
         akmod-nvidia  x86_64

        Total: 3 MB

TASK [common : NVIDIA driver: ask] ****
skipping: [generic]

TASK [common : NVIDIA driver: ask in the app] ****";

    pub const CHANGES: &str = r#"TASK [apps : Applications and tools (RPM)] ****
changed: [generic]
Changed: {"role": "apps", "task": "Applications and tools (RPM)", "details": {"Installed": ["krita", "krita-libs", "vlc"]}}
TASK [gpu_nvidia : Something] ****
TASK [common : NVIDIA driver: install] ****
Changed: {"role": "common", "task": "NVIDIA driver: install", "details": {"Installed": ["akmod-nvidia"]}}
Changed: {"role": "hardware", "task": "udev rules", "details": {"File": ["/etc/udev/rules.d/50-usb-ethernet-autosuspend.rules"]}}
Changed: {"role": "hardware", "task": "udev rules", "details": {"File": ["/etc/udev/rules.d/61-drm-gpu-names.rules"]}}
Changed: {"role": "system_update", "task": "Upgrade all RPMs", "details": {"Installed": ["kernel"], "Updated": ["bash", "curl", "firefox", "glibc", "mesa-dri-drivers", "openssl-libs", "pipewire", "sudo", "systemd", "vim-minimal"]}}
generic : ok=9 changed=4 unreachable=0 failed=0"#;

    fn read(text: &str) -> Progress {
        let mut progress = Progress::default();
        text.lines().for_each(|l| progress.push(l));
        progress
    }

    #[test]
    fn question_shows_the_transaction() {
        let mut progress = read(OUTPUT);
        let question = progress.question.clone().unwrap();
        assert_eq!(question.title, "NVIDIA driver");
        assert_eq!(question.text, "Package        Arch\n akmod-nvidia  x86_64\n\nTotal: 3 MB");
        assert_eq!(progress.roles, ["gpu_nvidia"]);
        assert_eq!(progress.fraction(), 0.4);
        progress.push("skipping: [generic]");
        assert_eq!(progress.question, None);
    }

    #[test]
    fn one_line_question() {
        let progress = read(
            "TASK [common : Kernel cmdline: transaction] ***\nok: [generic] => \n    msg: 'Added to every boot entry: a=1 b=2'\n\nTASK [common : Kernel cmdline: ask in the app] ***",
        );
        assert_eq!(progress.question.unwrap().text, "Added to every boot entry: a=1 b=2");
    }

    #[test]
    fn result_is_read_from_the_recap() {
        let progress = read("[ERROR]: Task failed: no network\ngeneric    : ok=16   changed=3    unreachable=0    failed=1    skipped=16");
        assert_eq!((progress.changed, progress.error.as_deref()), (3, Some("Task failed: no network")));
    }

    #[test]
    fn changes_are_collected() {
        let progress = read(CHANGES);
        let changes: Vec<_> = progress.changes.iter().map(|c| (c.role.as_str(), c.task.as_str())).collect();
        assert_eq!(
            changes,
            [
                ("apps", "Applications and tools (RPM)"),
                ("gpu_nvidia", "NVIDIA driver: install"),
                ("hardware", "udev rules"),
                ("system_update", "Upgrade all RPMs")
            ]
        );
        assert_eq!(progress.changes[2].details["File"].len(), 2);
        assert!(progress.lines.iter().all(|l| !l.starts_with("Changed: ")));
    }

    #[test]
    fn answers_reach_the_playbook() {
        for (yes, expected) in [(true, Status::Done), (false, Status::Failed)] {
            let answers = std::env::temp_dir().join(format!("haberdasher-test-{}-{yes}", std::process::id()));
            std::fs::create_dir_all(&answers).unwrap();
            let mut command = Command::new("bash");
            command.arg("-c").arg("echo \"$1\"; until [ -f \"$2/NVIDIA driver\" ]; do sleep 0.05; done; grep -qx yes \"$2/NVIDIA driver\"");
            command.arg("test").arg(OUTPUT).arg(&answers);
            let run = Run::follow(command, answers.clone(), || {}).unwrap();
            let wait = |ready: &dyn Fn(&Progress) -> bool| {
                (0..100).any(|_| {
                    std::thread::sleep(std::time::Duration::from_millis(50));
                    ready(&run.progress())
                })
            };
            assert!(wait(&|p| p.question.is_some()));
            run.answer(yes).unwrap();
            assert!(wait(&|p| p.status != Status::Running));
            assert_eq!(run.progress().status, expected);
        }
    }
}
