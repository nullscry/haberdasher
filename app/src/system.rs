//! What this computer has. The checks match roles/facts, which decides for real.
use crate::catalog::{Entry, setting};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Default, Clone)]
pub struct System {
    pub os: String,
    /// Why haberdasher can't run here.
    pub unsupported: Option<String>,
    pub gpus: Vec<String>,
    pub nvidia: bool,
    pub amd: bool,
    pub mt7922: bool,
    pub logitech: bool,
    pub asus: bool,
    pub kde: bool,
    pub secure_boot: bool,
    pub free_gb: Option<u64>,
    /// RPM names (also as name.arch), Flatpak ids and the steps already applied.
    pub installed: HashSet<String>,
}

fn output(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(path).unwrap_or_default().trim().to_string()
}

pub fn home() -> PathBuf {
    std::env::var_os("HOME").map(PathBuf::from).unwrap_or_default()
}

/// The readable part of an lspci line: what's in the last [brackets], else all of it.
fn device_name(line: &str) -> String {
    let device = line.split_once(": ").map_or(line, |(_, d)| d);
    let device = device.split(" (rev").next().unwrap_or(device);
    let vendor = if device.contains("NVIDIA") {
        "NVIDIA "
    } else if device.contains("AMD/ATI") {
        "AMD "
    } else {
        ""
    };
    match (vendor, device.rfind('['), device.rfind(']')) {
        ("", ..) => device.to_string(),
        (_, Some(from), Some(to)) if from < to && !device[from..to].contains("AMD/ATI") => format!("{vendor}{}", &device[from + 1..to]),
        _ => device.rsplit(']').next().filter(|d| !d.trim().is_empty()).map_or(device.to_string(), |d| format!("{vendor}{}", d.trim())),
    }
}

impl System {
    pub fn detect() -> Self {
        let mut system = Self { os: "Unknown system".into(), ..Self::default() };
        let release = read("/etc/os-release");
        let field =
            |name: &str| release.lines().find_map(|l| l.strip_prefix(name)?.strip_prefix('=')).unwrap_or("").trim_matches('"').to_string();
        if !field("PRETTY_NAME").is_empty() {
            system.os = field("PRETTY_NAME");
        }
        if field("ID") != "fedora" {
            system.unsupported = Some("haberdasher only works on Fedora.".into());
        } else if Path::new("/run/ostree-booted").exists() {
            system.unsupported = Some("Image-based Fedora (Silverblue, Kinoite, Bazzite) isn't supported yet.".into());
        } else if !Path::new("/usr/bin/dnf5").exists() {
            system.unsupported = Some("This Fedora is too old: haberdasher needs dnf5.".into());
        }

        let pci = output("lspci", &[]);
        let gpu_lines: Vec<&str> =
            pci.lines().filter(|l| ["VGA", "3D controller", "Display controller"].iter().any(|k| l.contains(k))).collect();
        system.gpus = gpu_lines.iter().map(|l| device_name(l)).collect();
        system.nvidia = gpu_lines.iter().any(|l| l.contains("NVIDIA"));
        system.amd = gpu_lines.iter().any(|l| l.contains("AMD/ATI") && l.contains("Navi"));
        system.mt7922 = pci.lines().any(|l| l.contains("MEDIATEK") && l.contains("MT7922"));
        system.logitech = output("lsusb", &[]).to_lowercase().contains("logitech");
        let laptop = [8, 9, 10, 11, 14, 30, 31, 32].contains(&read("/sys/class/dmi/id/chassis_type").parse::<u32>().unwrap_or(0));
        system.asus = laptop && read("/sys/class/dmi/id/sys_vendor").to_lowercase().contains("asus");
        // Four bytes of attributes, then the value.
        system.secure_boot =
            std::fs::read("/sys/firmware/efi/efivars/SecureBoot-8be4df61-93ca-11d2-aa0d-00e098032b8c").is_ok_and(|b| b.last() == Some(&1));
        system.free_gb = output("df", &["--output=avail", "-B1G", "/"]).lines().nth(1).and_then(|l| l.trim().parse().ok());

        for source in
            [output("rpm", &["-qa", "--qf", "%{NAME}\n%{NAME}.%{ARCH}\n"]), output("flatpak", &["list", "--app", "--columns=application"])]
        {
            system.installed.extend(source.lines().map(str::to_string));
        }
        system.kde = system.installed.contains("plasma-workspace");
        system.find_steps();
        system
    }

    /// Steps and tools that aren't RPMs or Flatpaks of the same name.
    fn find_steps(&mut self) {
        let home = home();
        let font = format!(".local/share/fonts/{}NerdFont-Regular.ttf", setting("nerd_font"));
        let files: [(&str, &[&str]); 11] = [
            ("quad9-dns", &["/etc/systemd/resolved.conf.d/10-dns-over-tls.conf"]),
            ("ntsync", &["/etc/modules-load.d/ntsync.conf", ".config/environment.d/ntsync.conf"]),
            ("split-lock-off", &["/etc/sysctl.d/99-split-lock.conf"]),
            ("bluetooth-ertm-off", &["/etc/modprobe.d/bluetooth-disable-ertm.conf"]),
            ("dlss-update", &[".config/environment.d/dlss.conf"]),
            ("zed", &[".local/bin/zed"]),
            ("starship", &["/usr/local/bin/starship"]),
            ("nerd-font", &[font.as_str()]),
            ("spicetify", &[".spicetify/spicetify"]),
            ("with_ollama", &["/usr/local/bin/ollama"]),
            ("enable_sshd", &["/etc/systemd/system/multi-user.target.wants/sshd.service"]),
        ];
        // `join` keeps an absolute path as it is.
        let mut found: Vec<&str> =
            files.iter().filter(|(_, paths)| paths.iter().all(|p| home.join(p).exists())).map(|(step, _)| *step).collect();
        if home.join(".local/share/Steam/compatibilitytools.d").is_symlink() {
            found.push("steam-heroic-proton");
        }
        found.extend(["ruff", "pre-commit", "basedpyright"].iter().filter(|t| home.join(".local/bin").join(t).exists()));
        let packages = [
            ("nvidia", "akmod-nvidia"),
            ("codecs", "ffmpeg"),
            ("sunshine", "Sunshine"),
            // Only the package: a copy built by hand can be replaced by it.
            ("with_control_room", "control-room"),
        ];
        for (step, package) in packages {
            if self.installed.contains(package) {
                found.push(step);
            }
        }
        if read("/proc/cmdline").contains("amdgpu.ppfeaturemask=0xffffffff") {
            found.push("amd_overdrive");
        }
        self.installed.extend(found.into_iter().map(str::to_string));
    }

    fn has_item(&self, item: &str) -> bool {
        self.installed.contains(&item.replace("{{ nodejs_major }}", setting("nodejs_major")))
    }

    pub fn has(&self, entry: &Entry) -> bool {
        entry.items.iter().all(|i| self.has_item(i))
    }

    pub fn has_some(&self, entry: &Entry) -> bool {
        entry.items.iter().any(|i| self.has_item(i))
    }

    pub fn fits(&self, entry: &Entry) -> bool {
        match entry.needs.as_deref() {
            None => true,
            Some("nvidia") => self.nvidia,
            Some("amd") => self.amd,
            Some("logitech") => self.logitech,
            Some("asus") => self.asus,
            Some("kde") => self.kde,
            Some(_) => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Prints what is found on this computer: cargo test -- --ignored --nocapture detect
    #[test]
    #[ignore = "depends on the computer"]
    fn detect() {
        let start = std::time::Instant::now();
        let system = System::detect();
        println!(
            "{} {:?} gpus {:?} nvidia={} amd={} mt7922={} logitech={} asus={} kde={} secure_boot={} free={:?} packages={} in {:?}",
            system.os,
            system.unsupported,
            system.gpus,
            system.nvidia,
            system.amd,
            system.mt7922,
            system.logitech,
            system.asus,
            system.kde,
            system.secure_boot,
            system.free_gb,
            system.installed.len(),
            start.elapsed()
        );
        let catalog = crate::catalog::Catalog::load();
        let missing: Vec<_> =
            catalog.ids().map(|id| catalog.entry(id)).filter(|e| system.fits(e) && !system.has(e)).map(|e| &e.name).collect();
        println!("not installed: {missing:?}");
    }

    #[test]
    fn gpu_names_are_readable() {
        let name = |s| device_name(s);
        assert_eq!(
            name("01:00.0 VGA compatible controller: NVIDIA Corporation AD107M [GeForce RTX 4060 Max-Q / Mobile] (rev a1)"),
            "NVIDIA GeForce RTX 4060 Max-Q / Mobile"
        );
        assert_eq!(
            name("03:00.0 VGA compatible controller: Advanced Micro Devices, Inc. [AMD/ATI] Navi 21 [Radeon RX 6800] (rev c0)"),
            "AMD Radeon RX 6800"
        );
        assert_eq!(name("0f:00.0 VGA compatible controller: Advanced Micro Devices, Inc. [AMD/ATI] Raphael (rev cb)"), "AMD Raphael");
        assert_eq!(
            name("00:02.0 VGA compatible controller: Intel Corporation UHD Graphics 620 (rev 07)"),
            "Intel Corporation UHD Graphics 620"
        );
    }
}
