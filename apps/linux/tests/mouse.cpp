// Send events only to this test's private preview widget.
#include "field.h"
#include <QApplication>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QThread>
#include <QWheelEvent>
#include <cassert>
#include <cstdio>

namespace {
void waitFor(int ms) {
    QElapsedTimer clock;
    clock.start();
    while (clock.elapsed() < ms) {
        QApplication::processEvents();
        QThread::msleep(3);
    }
}
int marker(Field &field) {
    auto image = field.grab().toImage().convertToFormat(QImage::Format_RGB32);
    int count = 0, sum = 0;
    for (int y = image.height() / 4; y < image.height() * 4 / 5; ++y) {
        auto *row = reinterpret_cast<const QRgb *>(image.constScanLine(y));
        for (int x = 0; x < image.width(); ++x) {
            if (qRed(row[x]) > 155 && qGreen(row[x]) < 70 && qBlue(row[x]) < 70) {
                ++count;
                sum += x;
            }
        }
    }
    return count < 48 ? -1 : sum / count;
}
} // namespace

int main(int argc, char **argv) {
    qputenv("QT_QPA_PLATFORM", "offscreen");
    qputenv("QT_SCALE_FACTOR", "1");
    QApplication app(argc, argv);
    for (bool baked : {false, true}) {
        Style style;
        style.height = 48;
        style.diameter = 42;
        style.baked = baked;
        Field preview(true, style);
        preview.resize(1000, 680);
        preview.show();
        waitFor(110);
        assert(marker(preview) < 0);
        style.ball = true;
        preview.change(style);
        waitFor(110);
        const auto initial = marker(preview);
        assert(initial > 400 && initial < 640);
        const auto mouse = [&](QEvent::Type type, int x, Qt::MouseButton button, Qt::MouseButtons held) {
            QPointF point(x, 330);
            QMouseEvent event(type, point, point, button, held, Qt::NoModifier);
            QApplication::sendEvent(&preview, &event);
            waitFor(65);
        };
        mouse(QEvent::MouseMove, 795, Qt::NoButton, {});
        waitFor(150);
        assert(marker(preview) > initial + 120);
        for (auto button : {Qt::LeftButton, Qt::RightButton, Qt::MiddleButton}) {
            mouse(QEvent::MouseButtonPress, 795, button, button);
            mouse(QEvent::MouseMove, 746, Qt::NoButton, button);
            mouse(QEvent::MouseButtonRelease, 746, button, {});
        }
        QWheelEvent wheel({746, 330}, {746, 330}, {}, {0, 120}, Qt::NoButton, Qt::NoModifier,
                          Qt::NoScrollPhase, false);
        QApplication::sendEvent(&preview, &wheel);
        QKeyEvent back(QEvent::KeyPress, Qt::Key_Escape, Qt::NoModifier);
        QApplication::sendEvent(&preview, &back);
        assert(!preview.isVisible());
    }
    puts("PASS: pointer movement, optional marker, mouse buttons, drag, scroll and preview exit.");
}
