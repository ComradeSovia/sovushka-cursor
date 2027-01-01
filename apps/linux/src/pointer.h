#pragma once

#include "desktop.h"
#include <QPoint>
#include <QString>
#include <functional>

// Common contract for platform-specific pointer sources.
class PointerSource {
public:
    virtual ~PointerSource() = default;
    // Returns an empty string on success, otherwise a user-facing error.
    virtual QString start(std::function<void(QPoint)> onMove, Failure fail) = 0;
};
