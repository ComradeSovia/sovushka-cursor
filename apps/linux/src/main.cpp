#include "settings.h"
#include <QApplication>
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusVirtualObject>
#include <QDir>
#include <QLockFile>
#include <QMessageBox>
#include <QStandardPaths>
#include <cstdio>

namespace {
const QString service = "work.sovia.Sovushka.Cursor";
// Relaunching reopens Settings, even when a panel has hidden the tray icon.
class Launcher final : public QDBusVirtualObject {
    Settings &settings;

public:
    explicit Launcher(Settings &window) : settings(window) {}
    QString introspect(const QString &) const override {
        return R"(<interface name="work.sovia.Sovushka.Cursor"><method name="Show"/></interface>)";
    }
    bool handleMessage(const QDBusMessage &m, const QDBusConnection &bus) override {
        if (m.type() != QDBusMessage::MethodCallMessage || m.interface() != service || m.member() != "Show" ||
            !m.arguments().isEmpty())
            return false;
        settings.showSettings();
        bus.send(m.createReply());
        return true;
    }
};
// No desktop connection, settings, shared input or KWin script.
int check() {
    Area screen{0, 0, 1280, 800, 96, 60};
    for (bool baked : {false, true}) {
        Style s;
        s.ball = true;
        s.baked = baked;
        s.height = 140;
        std::unique_ptr<Scene, decltype(&owl_destroy)> scene(owl_create(s, screen, 340, 510, 0.),
                                                             owl_destroy);
        int paints = 0;
        uint64_t previous = 0;
        for (int i = 0; i < 120; ++i) {
            double t = i / 60.;
            int action = 0;
            switch (i) {
            case 5:
                action = 1;
                break;
            case 9:
                action = 2;
                break;
            case 30:
                action = 3;
                break;
            case 50:
                action = 10;
                break;
            case 57:
                action = 11;
                break;
            case 72:
                action = 4;
                break;
            }
            owl_input(scene.get(), screen, action, 340 + 4 * i, 510, t);
            auto f = owl_draw(scene.get(), t);
            auto &owl = f.layers[1];
            if (owl.opacity && owl.revision != previous) {
                if (!owl.side || !owl.pixels || snapshot(owl).isNull())
                    return 1;
                ++paints;
                previous = owl.revision;
            }
        }
        if (paints < 10)
            return 1;
        printf("%s: %d sprite updates\n", baked ? "Baked" : "Live 3D", paints);
    }
    puts("PASS");
    return 0;
}
} // namespace

int main(int argc, char **argv) {
    bool preview = false, test = false, login = false, restart = false;
    for (int i = 1; i < argc; ++i) {
        QByteArray a(argv[i]);
        if (a == "--preview")
            preview = true;
        else if (a == "--login")
            login = true;
        else if (a == "--restart")
            restart = true;
        else if (a == "--desktop")
            preview = login = false;
        else if (a == "--self-test")
            test = true;
        else if (a == "--help" || a == "-h") {
            puts("Sovushka Cursor [--desktop | --preview | --self-test]\n"
                 "Open mouse settings, preview pointer effects, or check the renderers offline.");
            return 0;
        }
    }
    const bool wayland = qEnvironmentVariable("XDG_SESSION_TYPE") == "wayland" ||
                         !qEnvironmentVariableIsEmpty("WAYLAND_DISPLAY");
    if (test)
        qputenv("QT_QPA_PLATFORM", "offscreen");
    else if (wayland && qEnvironmentVariableIsEmpty("QT_QPA_PLATFORM"))
        qputenv("QT_QPA_PLATFORM", "wayland;xcb");
    QApplication app(argc, argv);
    app.setApplicationName("Sovushka");
    app.setOrganizationName("Sovia");
    app.setDesktopFileName("work.sovia.Sovushka");
    size_t bytes = 0;
    auto data = owl_icon(&bytes);
    QPixmap icon;
    if (!icon.loadFromData(data, bytes, "PNG"))
        return 1;
    app.setWindowIcon(QIcon(icon));
    if (test)
        return check();

    if (preview) {
        Field field(true, Settings::preferences());
        field.showFullScreen();
        return app.exec();
    }
    auto runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (runtime.isEmpty())
        runtime = QStandardPaths::writableLocation(QStandardPaths::AppLocalDataLocation);
    if (runtime.isEmpty() || !QDir().mkpath(runtime))
        return 1;
    QLockFile lock(runtime + "/sovushka-desktop.lock");
    auto bus = QDBusConnection::sessionBus();
    lock.setStaleLockTime(0);
    // A verified update starts the replacement before quitting the old copy.
    if (!lock.tryLock(restart ? 10000 : 0)) {
        if (login)
            return 0;
        auto show = QDBusMessage::createMethodCall(service, "/Cursor", service, "Show");
        if (bus.call(show, QDBus::Block, 1500).type() == QDBusMessage::ReplyMessage)
            return 0;
        QMessageBox::information(nullptr, "Sovushka Cursor",
                                 "Sovushka is already open. Look for the owl in your tray or taskbar.");
        return 0;
    }
    app.setQuitOnLastWindowClosed(false);
    Settings window(wayland);
    Launcher launcher(window);
    if (bus.isConnected() && bus.registerVirtualObject("/Cursor", &launcher) && bus.registerService(service))
        window.enableRelaunch();
    if (login)
        window.startAtLogin();
    else
        window.show();
    return app.exec();
}
