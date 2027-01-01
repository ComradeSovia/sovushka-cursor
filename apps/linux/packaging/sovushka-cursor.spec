# Package an already stripped, locally compiled binary. Keep its ELF
# dependencies and its exact bytes across the distribution formats.
%global debug_package %{nil}
%global _build_id_links none
%global __os_install_post %{nil}
%global _binary_payload w6.xzdio
Name:           sovushka-cursor
Version:        @VERSION@
Release:        1
Summary:        Animated mouse pointer companion
License:        MIT AND CC-BY-4.0
URL:            https://github.com/ComradeSovia/sovushka-cursor
Source0:        sovushka-files.tar.gz
ExclusiveArch:  x86_64
Requires:       hicolor-icon-theme
Requires:       (qt6-qtbase-gui >= 6.4 or libQt6Gui6 >= 6.4)
Requires:       (qt6-qtwayland or qt6-wayland or qt6-qtbase-gui >= 6.10 or libQt6Gui6 >= 6.10)

%description
Sovushka follows your mouse without blocking clicks. Adjust the size,
pointer effects and motion and choose live or pre-rendered animation.

%install
mkdir -p "%{buildroot}"
tar -xzf "%{SOURCE0}" -C "%{buildroot}"

%files
%defattr(-,root,root,-)
/usr/bin/sovushka
/usr/share/applications/work.sovia.Sovushka.desktop
/usr/share/metainfo/work.sovia.Sovushka.metainfo.xml
/usr/share/icons/hicolor/*/apps/work.sovia.Sovushka.png
/usr/share/gnome-shell/extensions/sovushka@sovia.work
%doc /usr/share/doc/sovushka-cursor
%license /usr/share/licenses/sovushka-cursor
