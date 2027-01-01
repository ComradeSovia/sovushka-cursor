#pragma once

#include "desktop.h"
#include "pointer.h"
#include <QPoint>
#include <QString>
#include <QTimer>
#include <functional>

// Polls Hyprland's control socket for the global cursor position.
class HyprlandPointer final : public PointerSource {
    QTimer timer;
    QString socketPath;
    std::function<void(QPoint)> moved;
    Failure fail;
    QPoint last;
    int failures = 0;

    bool query(QPoint &out);

public:
    ~HyprlandPointer() override;
    QString start(std::function<void(QPoint)> onMove, Failure failure) override;
};
