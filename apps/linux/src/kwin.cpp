#include "kwin.h"
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusServiceWatcher>
#include <QStandardPaths>

namespace {
const QString service = "org.kde.KWin";
const QString endpoint = "/work/sovia/Sovushka/Pointer";
const QString interface = "work.sovia.Sovushka.Pointer";
const QString name = "work.sovia.Sovushka.Follow";
const QString unavailable = "KWin did not allow pointer follow. Use the mouse preview here.";

QDBusMessage scripting(QString method, QVariantList args) {
    auto call = QDBusMessage::createMethodCall(service, "/Scripting", "org.kde.kwin.Scripting", method);
    call.setArguments(args);
    return QDBusConnection::sessionBus().call(call, QDBus::Block, 1500);
}
} // namespace

QString KWinPointer::introspect(const QString &) const {
    return R"(<interface name="work.sovia.Sovushka.Pointer">
          <method name="Moved"><arg type="i" direction="in"/><arg type="i" direction="in"/>
          <arg type="b" direction="out"/></method></interface>)";
}

bool KWinPointer::handleMessage(const QDBusMessage &msg, const QDBusConnection &connection) {
    if (msg.type() != QDBusMessage::MethodCallMessage || msg.interface() != interface ||
        msg.member() != "Moved" || msg.service() != owner || msg.arguments().size() != 2)
        return false;
    bool okX = false, okY = false;
    int x = msg.arguments()[0].toInt(&okX);
    int y = msg.arguments()[1].toInt(&okY);
    if (okX && okY) {
        ready = true;
        moved({x, y});
    }
    connection.send(msg.createReply(QVariant(true)));
    return true;
}

QString KWinPointer::start(std::function<void(QPoint)> onMove, Failure fail) {
    moved = std::move(onMove);
    auto bus = QDBusConnection::sessionBus();
    if (!bus.isConnected() || !bus.interface())
        return unavailable;
    owner = bus.interface()->serviceOwner(service).value();
    if (owner.isEmpty())
        return "Desktop follow needs KDE Plasma with KWin on Wayland.";
    registered = bus.registerVirtualObject(endpoint, this);
    if (!registered)
        return unavailable;
    auto dir = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (dir.isEmpty())
        return unavailable;
    script.setFileTemplate(dir + "/sovushka-XXXXXX.js");
    if (!script.open())
        return unavailable;
    // At most one outstanding call, addressed only to this D-Bus connection.
    // No keys, buttons, window contents or identifying information are read.
    const auto js = QString(R"JS(
var pending = false;
var changed = false;
function follow() {
    if (pending) { changed = true; return; }
    var p = workspace.cursorPos;
    pending = true;
    changed = false;
    callDBus("%1", "%2", "%3", "Moved", Math.round(p.x), Math.round(p.y),
       function (active) {
           if (!active) { workspace.cursorPosChanged.disconnect(follow); return; }
           pending = false;
           if (changed) follow();
       });
}
workspace.cursorPosChanged.connect(follow);
follow();
)JS")
                        .arg(bus.baseService(), endpoint, interface)
                        .toUtf8();
    if (script.write(js) != js.size() || !script.flush())
        return unavailable;
    script.close();

    // A single desktop instance owns this name. Remove any stale instance
    // left by a previous crash before starting just our own script.
    if (scripting("isScriptLoaded", {name}).arguments().value(0).toBool())
        scripting("unloadScript", {name});
    auto reply = scripting("loadScript", {script.fileName(), name});
    bool ok = false;
    int id = reply.arguments().value(0).toInt(&ok);
    if (reply.type() != QDBusMessage::ReplyMessage || !ok || id < 0)
        return unavailable;
    loaded = true;
    auto run = [&](QString path) {
        auto call = QDBusMessage::createMethodCall(service, path, "org.kde.kwin.Script", "run");
        return bus.call(call, QDBus::Block, 1500);
    };
    reply = run("/Scripting/Script" + QString::number(id));
    // Plasma 5 exposes the same interface directly below the root.
    if (reply.errorName() == "org.freedesktop.DBus.Error.UnknownObject")
        reply = run("/" + QString::number(id));
    if (reply.type() != QDBusMessage::ReplyMessage)
        return unavailable;
    auto *watcher = new QDBusServiceWatcher(service, bus, QDBusServiceWatcher::WatchForOwnerChange, this);
    connect(watcher, &QDBusServiceWatcher::serviceOwnerChanged, this, [this, fail] {
        loaded = false;
        fail("KWin restarted. Start desktop follow again when your session is ready.");
    });
    QTimer::singleShot(3000, this, [this, fail] {
        if (!ready)
            fail(unavailable);
    });
    return {};
}

KWinPointer::~KWinPointer() {
    if (registered)
        QDBusConnection::sessionBus().unregisterObject(endpoint);
    if (loaded)
        scripting("unloadScript", {name});
}
