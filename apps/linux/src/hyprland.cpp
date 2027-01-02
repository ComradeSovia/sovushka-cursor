#include "hyprland.h"

#include <QByteArray>
#include <QFileInfo>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalSocket>
#include <QStandardPaths>
#include <QStringList>
#include <QtGlobal>
#include <cstdlib>

namespace {
    constexpr int connectTimeoutMs = 50;
    constexpr int ioTimeoutMs = 50;
    constexpr int pollIntervalMs = 16;
    constexpr int maxFailures = 10;

    // Hyprland keeps its control socket under XDG_RUNTIME_DIR, with /tmp as a fallback.
    QString findSocket() {
        const char *signature = std::getenv("HYPRLAND_INSTANCE_SIGNATURE");
        if (!signature || !*signature)
            return {};
        const QString sig = QString::fromLocal8Bit(signature);
        QStringList candidates;
        const QString runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
        if (!runtime.isEmpty())
            candidates << runtime + "/hypr/" + sig + "/.socket.sock";
        candidates << "/tmp/hypr/" + sig + "/.socket.sock";
        for (const auto &path : candidates)
            if (QFileInfo(path).exists())
                return path;
        return {};
    }
} // namespace

HyprlandPointer::~HyprlandPointer() {
    timer.stop();
}

// One short-lived connection per request. Hyprland answers synchronously, so a
// connection left open could stall the compositor.
bool HyprlandPointer::query(QPoint &out) {
    QLocalSocket socket;
    socket.connectToServer(socketPath);
    if (!socket.waitForConnected(connectTimeoutMs))
        return false;
    socket.write("j/cursorpos");
    if (!socket.waitForBytesWritten(ioTimeoutMs))
        return false;

    QByteArray reply;
    while (socket.state() == QLocalSocket::ConnectedState) {
        if (!socket.waitForReadyRead(ioTimeoutMs))
            break;
        reply += socket.readAll();
    }
    reply += socket.readAll();
    socket.disconnectFromServer();

    const auto doc = QJsonDocument::fromJson(reply);
    if (!doc.isObject())
        return false;
    const auto obj = doc.object();
    if (!obj.contains("x") || !obj.contains("y"))
        return false;
    out = QPoint(qRound(obj.value("x").toDouble()), qRound(obj.value("y").toDouble()));
    return true;
}

QString HyprlandPointer::start(std::function<void(QPoint)> onMove, Failure failure) {
    moved = std::move(onMove);
    fail = std::move(failure);

    socketPath = findSocket();
    if (socketPath.isEmpty())
        return "Hyprland control socket was not found. Use the mouse preview here.";

    QPoint first;
    if (!query(first))
        return "Hyprland did not answer the cursor request. Use the mouse preview here.";
    last = first;
    moved(first);

    QObject::connect(&timer, &QTimer::timeout, [this] {
        QPoint p;
        if (!query(p)) {
            if (++failures >= maxFailures) {
                timer.stop();
                fail("Hyprland stopped answering cursor requests. Start follow again.");
            }
            return;
        }
        failures = 0;
        if (p != last) {
            last = p;
            moved(p);
        }
    });
    timer.start(pollIntervalMs);
    return {};
}
