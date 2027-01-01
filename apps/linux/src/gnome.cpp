// GNOME Shell owns the pointer and the non-interactive actors on Wayland.
// The optional extension and the app address each other's unique bus owners.
#include "desktop.h"
#include <QDBusConnection>
#include <QDBusConnectionInterface>
#include <QDBusMessage>
#include <QDBusMetaType>
#include <QDBusPendingCallWatcher>
#include <QDBusServiceWatcher>
#include <QDBusVirtualObject>
#include <array>

namespace {
const QString shell = "org.gnome.Shell";
const QString cursor = "work.sovia.Sovushka.Cursor";
const QString path = "/work/sovia/Sovushka/Follow";
const QString iface = "work.sovia.Sovushka.Follow";
const QString setup = "Enable Sovushka Follow in GNOME Extensions. If it is missing, sign out and "
                      "back in after installing the Linux package. You can still preview mouse effects.";
const QString stopped = "GNOME Shell stopped following. Enable Sovushka Follow and try again.";

class GnomeDesktop final : public QDBusVirtualObject, public Desktop {
    struct Update {
        QList<int> geometry;
        std::array<QByteArray, 4> pixels;
        std::array<uint64_t, 4> revisions{};
    };

    QDBusConnection bus = QDBusConnection::sessionBus();
    QString owner;
    Input input;
    Failure fail;
    bool registered = false, started = false, ready = false, busy = false, failed = false;
    std::array<uint64_t, 4> sent{};
    Update latest;

    QDBusMessage method(const QString &name) const {
        return QDBusMessage::createMethodCall(owner, path, iface, name);
    }
    void error(const QString &message) {
        if (failed)
            return;
        failed = true;
        fail(message);
    }
    QString introspect(const QString &) const override {
        return R"(<interface name="work.sovia.Sovushka.Follow">
          <method name="Moved"><arg type="i" direction="in"/><arg type="i" direction="in"/>
          <arg type="i" direction="in"/><arg type="i" direction="in"/>
          <arg type="i" direction="in"/><arg type="i" direction="in"/></method>
          <method name="Disabled"/></interface>)";
    }
    bool handleMessage(const QDBusMessage &msg, const QDBusConnection &connection) override {
        if (msg.type() != QDBusMessage::MethodCallMessage || msg.service() != owner ||
            msg.interface() != iface || failed)
            return false;
        if (msg.member() == "Disabled" && msg.arguments().isEmpty()) {
            error(stopped);
        } else if (msg.member() == "Moved" && msg.signature() == "iiiiii") {
            const auto v = msg.arguments();
            const QPoint p(v[0].toInt(), v[1].toInt());
            const QRect rect(v[2].toInt(), v[3].toInt(), v[4].toInt(), v[5].toInt());
            if (!rect.isValid() || !rect.contains(p))
                return false;
            ready = true;
            input(0, p, bounds(rect, 1., 60.));
        } else {
            return false;
        }
        connection.send(msg.createReply());
        return true;
    }

    // One in-flight frame and one replacement, even if the compositor stalls.
    // Delta frames refer to the last submitted frame, never a discarded one.
    void sendLatest() {
        if (busy || failed || latest.geometry.isEmpty())
            return;
        auto frame = method("Draw");
        frame << QVariant::fromValue(latest.geometry);
        for (const auto &data : latest.pixels)
            frame << data;
        sent = latest.revisions;
        latest = {};
        busy = true;
        auto *pending = new QDBusPendingCallWatcher(bus.asyncCall(frame, 2500), this);
        connect(pending, &QDBusPendingCallWatcher::finished, this, [this](QDBusPendingCallWatcher *call) {
            call->deleteLater();
            busy = false;
            if (call->isError())
                error(stopped);
            else
                sendLatest();
        });
    }

public:
    ~GnomeDesktop() override {
        if (registered)
            bus.unregisterObject(path);
        if (started)
            bus.call(method("Stop"), QDBus::NoBlock);
    }

    QString start(Input onInput, Failure onError) override {
        input = std::move(onInput);
        fail = std::move(onError);
        if (!bus.isConnected() || !bus.interface())
            return setup;
        owner = bus.interface()->serviceOwner(shell).value();
        if (owner.isEmpty() || bus.interface()->serviceOwner(cursor).value() != bus.baseService())
            return setup;
        qDBusRegisterMetaType<QList<int>>();
        registered = bus.registerVirtualObject(path, this);
        if (!registered)
            return setup;
        auto *watcher = new QDBusServiceWatcher(shell, bus, QDBusServiceWatcher::WatchForOwnerChange, this);
        connect(watcher, &QDBusServiceWatcher::serviceOwnerChanged, this, [this] { error(stopped); });
        // The extension sends its first position after replying to Start.
        started = true;
        auto reply = bus.call(method("Start"), QDBus::Block, 1500);
        if (reply.errorName() == iface + ".FocusRequired")
            return "Bring Sovushka Settings to the front and start desktop follow here.";
        if (reply.type() != QDBusMessage::ReplyMessage)
            return setup;
        QTimer::singleShot(3000, this, [this] {
            if (!ready)
                error(stopped);
        });
        return {};
    }

    void present(const Frame &frame) override {
        if (!ready || failed)
            return;
        latest = {};
        for (size_t i = 0; i < sent.size(); ++i) {
            const auto &l = frame.layers[i];
            latest.geometry << l.x << l.y << int(l.side) << int(l.opacity);
            // Zero means the extension needs a fresh texture when shown.
            if (l.opacity && l.pixels && l.side) {
                latest.revisions[i] = l.revision;
                if (!sent[i] || sent[i] != l.revision)
                    latest.pixels[i] = QByteArray(reinterpret_cast<const char *>(l.pixels),
                                                  qsizetype(l.side) * l.side * 4);
            }
        }
        sendLatest();
    }
};
} // namespace

bool gnomeSession() {
    const auto names = qEnvironmentVariable("XDG_CURRENT_DESKTOP").split(':');
    return names.contains("GNOME", Qt::CaseInsensitive) ||
           qEnvironmentVariable("XDG_SESSION_DESKTOP").startsWith("gnome", Qt::CaseInsensitive);
}

std::unique_ptr<Desktop> gnomeDesktop() {
    return std::make_unique<GnomeDesktop>();
}
