Name:           haberdasher
Version:        0.1.0
Release:        1%{?dist}
Summary:        Pick drivers, codecs, apps and tweaks for Fedora and install them
License:        MIT
URL:            https://github.com/nullscry/haberdasher
Source0:        %{url}/archive/v%{version}/%{name}-%{version}.tar.gz
ExclusiveArch:  x86_64

# The crates are downloaded during the build (COPR: "internet access during builds").
BuildRequires:  cargo >= 1.95
BuildRequires:  gcc
BuildRequires:  desktop-file-utils
BuildRequires:  libxml2

# The playbook.
Requires:       ansible-core
Requires:       ansible-collection-community-general
Requires:       python3-libdnf5
Requires:       python3-rpm
Requires:       dnf5
Requires:       flatpak
# The app: password dialog, hardware detection, fonts.
Requires:       /usr/bin/pkexec
Requires:       /usr/bin/flock
Requires:       pciutils
Requires:       usbutils
Requires:       fontconfig
Requires:       hicolor-icon-theme
# Loaded at run time, so RPM can't see that they are needed.
Requires:       libglvnd-egl
Requires:       libwayland-client
Requires:       libwayland-egl
Requires:       libxkbcommon
Recommends:     libglvnd-glx
Recommends:     libX11
Recommends:     libXcursor
Recommends:     libXi
Recommends:     libxkbcommon-x11

%description
Haberdasher sets up a Fedora desktop: drivers, codecs, gaming and development
tools, apps and system tweaks. Pick what you want in a window, review it and
install it with one password prompt. It runs an Ansible playbook, which can also
be used from the terminal.

%prep
%autosetup

%build
cd app
cargo build --release --locked

%install
install -Dm755 app/target/release/haberdasher -t %{buildroot}%{_bindir}
data=%{buildroot}%{_datadir}/haberdasher
install -Dm755 app/run-as-root.sh -t $data/app
install -Dm644 app/callback/changes.py -t $data/app/callback
install -Dm755 bootstrap.sh -t $data
install -Dm644 lib/deps.sh -t $data/lib
install -pm644 site.yml inventory.yml ansible.cfg $data
cp -r group_vars roles $data
install -Dm644 packaging/haberdasher.desktop -t %{buildroot}%{_datadir}/applications
install -Dm644 app/art/logo.svg %{buildroot}%{_datadir}/icons/hicolor/scalable/apps/haberdasher.svg
install -Dm644 packaging/io.github.nullscry.haberdasher.policy -t %{buildroot}%{_datadir}/polkit-1/actions

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/haberdasher.desktop
xmllint --noout --nonet %{buildroot}%{_datadir}/polkit-1/actions/*.policy

%files
%license LICENSE
%doc README.md examples
%{_bindir}/haberdasher
%{_datadir}/haberdasher
%{_datadir}/applications/haberdasher.desktop
%{_datadir}/icons/hicolor/scalable/apps/haberdasher.svg
%{_datadir}/polkit-1/actions/io.github.nullscry.haberdasher.policy

%changelog
* Tue Dec 22 2026 Bartu Sivri <nullscry@nullscry.com> - 0.1.0-1
- First package
