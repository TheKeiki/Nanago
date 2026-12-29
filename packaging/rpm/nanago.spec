# Nanago RPM (Fedora / Nobara). Built offline: crates come from the vendor
# tarball and 7-Zip ZS is compiled from its release tarball. Use
# build-aux/build-rpm.sh to prepare the sources and run rpmbuild.

%{!?nanago_version:%global nanago_version 1.1.0}
%global zs_tag  v26.05-v1.5.7-R1
%global zs_dir  7zip-zs

# Rust + C++ build; debuginfo packages add nothing here.
%global debug_package %{nil}

# The one Python file (the Files extension) is loaded from source by
# nautilus-python; byte-compiling it would only add unpackaged .pyc files.
%global __brp_python_bytecompile %{nil}

Name:           nanago
Version:        %{nanago_version}
Release:        1%{?dist}
Summary:        Archive manager for GNOME

# Nanago: GPL-3.0-or-later. Bundled 7zz (7-Zip ZS): LGPL-2.1-or-later, with
# BSD-3-Clause code (zstd, lz4, ...) and the unRAR decoder restriction.
License:        GPL-3.0-or-later AND LGPL-2.1-or-later AND BSD-3-Clause AND LicenseRef-UnRAR
URL:            https://github.com/TheKeiki/Nanago
Source0:        %{name}-%{version}.tar.gz
Source1:        7-Zip-zstd-%{zs_tag}.tar.gz
Source2:        %{name}-%{version}-vendor.tar.xz

BuildRequires:  meson
BuildRequires:  cargo
BuildRequires:  rust
BuildRequires:  gcc
BuildRequires:  gcc-c++
BuildRequires:  make
BuildRequires:  blueprint-compiler
BuildRequires:  gettext
BuildRequires:  desktop-file-utils
BuildRequires:  appstream
BuildRequires:  glib2-devel
BuildRequires:  pkgconfig(gtk4) >= 4.10
BuildRequires:  pkgconfig(libadwaita-1) >= 1.8

Requires:       gtk4 >= 4.10
Requires:       libadwaita >= 1.8
Requires:       hicolor-icon-theme
# The right-click menu in Files (Nautilus); the app works without it, and it is
# only pulled in where Files is already installed (not on KDE, Cosmic...).
Recommends:     (nautilus-python if nautilus)

%description
Nanago is a native GNOME (GTK4 / libadwaita) archive manager: open, browse,
preview, extract and create archives, with a folder tree, encrypted-archive
support, file-name encoding selection and a bundled 7-Zip ZS engine.

It is a fork of Septima by Miguel Almanzar.

%prep
%setup -q -n %{name}-%{version}
%setup -q -T -D -a 1 -n %{name}-%{version}
%setup -q -T -D -a 2 -n %{name}-%{version}

# The GitHub tag tarball unpacks to 7-Zip-zstd-<tag without the v>; use a fixed name.
mv 7-Zip-zstd-* %{zs_dir}

mkdir -p .cargo
cat > .cargo/config.toml <<'CFG'
[source.crates-io]
replace-with = "vendored-sources"

[source.vendored-sources]
directory = "vendor"
CFG

%build
# 1) the bundled 7zz (installed under libexec, never in /usr/bin, so it can't
#    clash with the distribution's own 7zip package)
%make_build -C %{zs_dir}/CPP/7zip/Bundles/Alone2 -f makefile.gcc

# 2) the app
%meson -Dprofile=default -Doffline=true
%meson_build

%install
%meson_install

install -Dpm755 %{zs_dir}/CPP/7zip/Bundles/Alone2/_o/7zz \
    %{buildroot}%{_libexecdir}/%{name}/7zz

for f in License.txt unRarLicense.txt; do
    found=$(find %{zs_dir} -iname "$f" | head -n1)
    [ -n "$found" ] && install -Dpm644 "$found" \
        %{buildroot}%{_licensedir}/%{name}/7zip-zstd/$f
done

%find_lang %{name}

%check
desktop-file-validate %{buildroot}%{_datadir}/applications/io.github.TheKeiki.Nanago.desktop
appstreamcli validate --no-net %{buildroot}%{_metainfodir}/io.github.TheKeiki.Nanago.metainfo.xml || :
%{buildroot}%{_libexecdir}/%{name}/7zz | head -n 3

%files -f %{name}.lang
%license LICENSE
%license %{_licensedir}/%{name}/7zip-zstd
%doc README.md CHANGELOG.md
%{_bindir}/%{name}
%dir %{_libexecdir}/%{name}
%{_libexecdir}/%{name}/7zz
%{_datadir}/%{name}/
%{_datadir}/applications/io.github.TheKeiki.Nanago.desktop
%{_metainfodir}/io.github.TheKeiki.Nanago.metainfo.xml
%{_datadir}/icons/hicolor/scalable/apps/io.github.TheKeiki.Nanago.svg
%{_datadir}/glib-2.0/schemas/io.github.TheKeiki.Nanago.gschema.xml
%{_datadir}/nautilus-python/extensions/nanago_nautilus.py

%changelog
* Tue Dec 29 2026 Keiki - 1.1.0-1
- Right-click menu in Files (Nautilus), via the nautilus-python extension.
- --add and --extract-to command-line options.
- Type column, sortable columns, and a floating progress window.
- Double-click opens a file with its default app.

* Wed Dec 16 2026 Keiki - 1.0.0-1
- First RPM package.
