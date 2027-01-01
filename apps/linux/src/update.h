#pragma once
#include "../../update.h"
#include <QString>
class QWidget;
class QUrl;

namespace Updates {
unsigned target(bool local, bool system, const QString &distribution);
void offer(QWidget *parent, const QString &version, const QUrl &releasePage);
}
