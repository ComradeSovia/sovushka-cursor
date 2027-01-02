#pragma once

#include "desktop.h"
#include "pointer.h"
#include <QDBusVirtualObject>
#include <QTemporaryFile>

// KWin owns global coordinates in a Plasma Wayland session. This bridge is
// created explicitly by the user, and exists only for that follow session.
class KWinPointer final : public QDBusVirtualObject, public PointerSource {
    QTemporaryFile script;
    QString owner;
    std::function<void(QPoint)> moved;
    bool loaded = false, registered = false, ready = false;
    QString introspect(const QString &) const override;
    bool handleMessage(const QDBusMessage &, const QDBusConnection &) override;

public:
    ~KWinPointer() override;
    QString start(std::function<void(QPoint)> onMove, Failure fail) override;
};
