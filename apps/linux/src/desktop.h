#pragma once

#include "engine.h"
#include <QElapsedTimer>
#include <QGuiApplication>
#include <QImage>
#include <QPainter>
#include <QScreen>
#include <QTimer>
#include <algorithm>
#include <cmath>
#include <functional>
#include <memory>

using Input = std::function<void(int, QPoint, Area)>;
using Failure = std::function<void(QString)>;

class Desktop {
public:
    virtual ~Desktop() = default;
    virtual QString start(Input input, Failure fail) = 0;
    virtual void present(const Frame &) = 0;
};
std::unique_ptr<Desktop> x11Desktop();
std::unique_ptr<Desktop> waylandDesktop(bool hyprland);
std::unique_ptr<Desktop> gnomeDesktop();
bool gnomeSession();
bool hyprlandSession();

// The controller supplies absolute deadlines. A sleeping owl has no timer.
class Animation {
    QElapsedTimer clock;
    QTimer timer;
    std::unique_ptr<Scene, decltype(&owl_destroy)> scene{nullptr, owl_destroy};
    std::function<void(const Frame &)> present;

    double now() const { return clock.nsecsElapsed() / 1e9; }
    void schedule(double when) {
        if (when < 0) {
            timer.stop();
            return;
        }
        int delay = std::max(0, int(std::ceil((when - now()) * 1000.)));
        if (!timer.isActive() || timer.remainingTime() > delay)
            timer.start(delay);
    }

public:
    explicit Animation(std::function<void(const Frame &)> callback) : present(std::move(callback)) {
        timer.setSingleShot(true);
        timer.setTimerType(Qt::PreciseTimer);
        QObject::connect(&timer, &QTimer::timeout, &timer, [this] {
            auto f = owl_draw(scene.get(), now());
            schedule(f.next);
            present(f);
        });
    }
    void stop() {
        timer.stop();
        scene.reset();
    }
    bool running() const { return bool(scene); }
    void start(Style style, Area area, QPoint at) {
        stop();
        clock.start();
        scene.reset(owl_create(style, area, at.x(), at.y(), 0.));
        schedule(0.);
    }
    void change(Style style) {
        if (!scene)
            return;
        owl_style(scene.get(), style, now());
        schedule(0.);
    }
    void event(int kind, QPoint at, Area area) {
        if (!scene)
            return;
        owl_input(scene.get(), area, kind, at.x(), at.y(), now());
        schedule(owl_due(scene.get()));
    }
};

// Only draw from a borrowed view before returning to Rust. Retained images own
// their pixels, so a background repaint never sees recycled renderer storage.
inline QImage borrowed(const Layer &layer) {
    return QImage(reinterpret_cast<const uchar *>(layer.pixels), layer.side, layer.side, layer.side * 4,
                  QImage::Format_ARGB32_Premultiplied);
}

inline QImage snapshot(const Layer &layer) {
    if (layer.opacity == 255)
        return borrowed(layer).copy();
    QImage image(layer.side, layer.side, QImage::Format_ARGB32_Premultiplied);
    image.fill(Qt::transparent);
    QPainter painter(&image);
    painter.setOpacity(layer.opacity / 255.);
    painter.drawImage(0, 0, borrowed(layer));
    return image;
}

inline Area bounds(QRect r, qreal scale, qreal refresh) {
    return {r.x(),
            r.y(),
            r.x() + r.width(),
            r.y() + r.height(),
            uint32_t(qRound(96 * scale)),
            uint32_t(refresh >= 24 ? qRound(refresh) : 60)};
}
