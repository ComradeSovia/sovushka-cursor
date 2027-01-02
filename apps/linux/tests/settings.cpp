// Isolated UI round trip. No desktop overlay or writes to user preferences.
#include "settings.h"
#include "update.h"
#include <QApplication>
#include <QFile>
#include <QDir>
#include <QTemporaryDir>
#include <cassert>
#include <cstdio>

int main(int argc, char **argv) {
    QTemporaryDir directory;
    assert(directory.isValid());
    qputenv("XDG_CONFIG_HOME", directory.path().toUtf8());
    qputenv("QT_QPA_PLATFORM", "offscreen");
    QApplication app(argc, argv);
    app.setQuitOnLastWindowClosed(false);
    qunsetenv("XDG_SESSION_DESKTOP");
    qunsetenv("HYPRLAND_INSTANCE_SIGNATURE");
    qunsetenv("WAYLAND_SOCKET");
    qputenv("WAYLAND_DISPLAY", (directory.path() + "/test-only").toUtf8());
    const auto login = DesktopServices::loginPath();
    assert(login.startsWith(directory.path() + "/"));
    assert(!DesktopServices::atLogin());
    assert(DesktopServices::setLogin(true));
    assert(DesktopServices::atLogin());
    assert(DesktopServices::setLogin(false));
    assert(!QFile::exists(login));
    assert(DesktopServices::entry("relative").isEmpty());
    assert(DesktopServices::entry("/home/test/new\nline").isEmpty());
    assert(DesktopServices::entry("/home/test/50% Owl")
               .endsWith("Exec=/usr/bin/env \"/home/test/50%% Owl\" --login\n"));
    assert(DesktopServices::entry("/usr/bin/sovushka").endsWith("Exec=\"/usr/bin/sovushka\" --login\n"));
    QFile other(login);
    assert(other.open(QIODevice::WriteOnly));
    other.write("[Desktop Entry]\nExec=another-app\n");
    other.close();
    assert(!DesktopServices::setLogin(false));
    assert(!DesktopServices::setLogin(true));
    assert(other.exists() && other.remove());
    QString version;
    const QByteArray release = "https://github.com/ComradeSovia/sovushka-cursor/releases/tag/v";
    assert(DesktopServices::release(release + "0.11.1", version) == 0 && version == "0.11.1");
    assert(DesktopServices::release(release + "0.11.0", version) == 0 && version == "0.11.0");
    assert(DesktopServices::release(release + "0.10.0", version) == 0 && version == "0.10.0");
    assert(DesktopServices::release(release + "0.12.0", version) == 1 && version == "0.12.0");
    assert(DesktopServices::release(release + "1.2.3", version) == 1 && version == "1.2.3");
    assert(DesktopServices::release(release + "1.2.3?token", version) < 0);
    assert(Updates::target(true, false, "steamos") == SoviaPortable);
    assert(Updates::target(true, false, "ubuntu") == SoviaPortable);
    assert(Updates::target(false, true, "debian") == SoviaDeb);
    assert(Updates::target(false, true, "linuxmint") == SoviaDeb);
    assert(Updates::target(false, true, "ubuntu") == SoviaDeb);
    assert(Updates::target(false, true, "fedora") == SoviaRpm);
    assert(Updates::target(false, true, "opensuse-tumbleweed") == SoviaRpm);
    assert(Updates::target(false, true, "arch") == SoviaArch);
    assert(!Updates::target(false, true, "unknown"));
    assert(!Updates::target(false, false, "arch"));
    assert(!Updates::target(true, true, "debian"));
    assert(!sovia_update_start("0.11.1", SoviaDeb));
    assert(!sovia_update_start("0.11.0", SoviaDeb));
    assert(!sovia_update_start("2.0.0", 0));
    puts("PASS: verified updater targets and version guards.");
    puts("PASS: login entry round trip, safe paths, update version validation.");
    for (const auto *name : {"X11", "KDE", "ubuntu:GNOME", "Hyprland", "other:hYpRLanD"}) {
        qputenv("XDG_CURRENT_DESKTOP", name);
        const bool wayland = QByteArray(name) != "X11";
        assert(gnomeSession() == (QByteArray(name) == "ubuntu:GNOME"));
        assert(hyprlandSession() == QByteArray(name).toLower().contains("hyprland"));
        Settings panel(wayland);
        panel.show();
        auto *options = panel.findChild<QPushButton *>("options");
        assert(options && options->menu());
        auto actions = options->menu()->actions();
        assert(actions.size() == 4 && !actions[0]->isChecked() && !actions[3]->isChecked());
        actions[0]->trigger();
        assert(DesktopServices::atLogin());
        actions[0]->trigger();
        assert(!DesktopServices::atLogin());
        auto *play = panel.findChild<QPushButton *>("fullPreview");
        auto *small = panel.findChild<QPushButton *>("compactPreview");
        auto *follow = panel.findChild<QPushButton *>("primary");
        assert(play && small && follow);
        if (hyprlandSession()) {
            auto notes = panel.findChildren<QLabel *>("note");
            auto mentions = [&](const QString &word) {
                return std::any_of(notes.begin(), notes.end(), [&](QLabel *label) {
                    return label->text().contains(word);
                });
            };
            assert(mentions("Hyprland") && !mentions("KWin"));
            follow->click();
            assert(panel.isVisible() && follow->text() == "Start desktop follow");
            assert(mentions("Cannot connect") && !mentions("KWin"));
        }
        for (int i = 0; i < 2; ++i) {
            panel.resize(i ? QSize(608, 342) : QSize(858, 596));
            QApplication::processEvents();
            assert(play->isVisible() != small->isVisible());
            assert(follow->isVisible() && panel.rect().contains(follow->geometry()));
            assert(small->isVisible() == bool(i));
            (i ? small : play)->click();
            QApplication::processEvents();
            assert(!panel.isVisible());
            QWidget *field = nullptr;
            for (auto *w : QApplication::topLevelWidgets()) {
                if (w->isFullScreen() && w->isVisible())
                    field = w;
            }
            assert(field);
            panel.showSettings();
            assert(!panel.isVisible());
            field->close();
            QApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
            QApplication::processEvents();
            assert(panel.isVisible());
        }
    }
    qputenv("XDG_CURRENT_DESKTOP", "");
    qputenv("XDG_SESSION_DESKTOP", "gnome-classic");
    assert(gnomeSession());
    qputenv("XDG_SESSION_DESKTOP", "hyprland-uwsm");
    assert(hyprlandSession());
    qunsetenv("XDG_SESSION_DESKTOP");
    qputenv("HYPRLAND_INSTANCE_SIGNATURE", "test-session");
    assert(hyprlandSession());
    qputenv("XDG_CURRENT_DESKTOP", "KDE");
    assert(!hyprlandSession());
    puts("PASS: Settings returns from mouse preview twice on X11, KDE, GNOME and Hyprland.");
}
