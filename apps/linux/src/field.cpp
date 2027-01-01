#include "field.h"
#include <QPushButton>
#include <QVBoxLayout>
#include <QKeyEvent>
#include <QMouseEvent>
#include <QWheelEvent>
#include <algorithm>

Field::Field(bool fullscreen, Style style, QWidget *parent)
    : QWidget(parent), animation([this](const Frame &f) { submit(f); }), settings(style), full(fullscreen) {
    setAttribute(Qt::WA_OpaquePaintEvent);
    setMouseTracking(true);
    setWindowTitle("Sovushka Cursor Preview");
    setFocusPolicy(full ? Qt::StrongFocus : Qt::NoFocus);
    if (full) {
        auto *layout = new QVBoxLayout(this);
        layout->setContentsMargins(20, 20, 20, 20);
        auto *done = new QPushButton("Close preview  (Esc)", this);
        done->setMinimumHeight(36);
        connect(done, &QPushButton::clicked, this, &QWidget::close);
        layout->addWidget(done, 0, Qt::AlignTop | Qt::AlignRight);
        layout->addStretch();
    }
}

Style Field::styleForField() const {
    // At full size the preview must match the user's actual pointer settings.
    Style s = settings;
    if (!full)
        s.height = std::min(int(s.height), std::max(32, int(width() * .58)));
    return s;
}

Area Field::area() const {
    // All coordinates in a Qt field are logical, including touch input.
    return bounds(rect(), 1., screen() ? screen()->refreshRate() : 60.);
}

void Field::change(Style style) {
    settings = style;
    animation.change(styleForField());
}
void Field::setFollowing(bool enabled) {
    following = enabled;
    if (enabled) {
        animation.stop();
        sprites = {};
        update();
    } else {
        rebuild();
    }
}
void Field::rebuild() {
    if (!isVisible() || size().isEmpty())
        return;
    target = QPointF(width() * .52, height() * .53);
    sprites = {};
    pressed = middle = false;
    if (!following)
        animation.start(styleForField(), area(), target.toPoint());
    update();
}

void Field::showEvent(QShowEvent *) {
    rebuild();
    if (full)
        setFocus();
}
void Field::hideEvent(QHideEvent *) {
    animation.stop();
}
void Field::resizeEvent(QResizeEvent *) {
    rebuild();
}

void Field::submit(const Frame &frame) {
    QRegion dirty;
    for (size_t i = 0; i < sprites.size(); ++i) {
        auto &sprite = sprites[i];
        const auto &layer = frame.layers[i];
        QRect position(layer.x, layer.y, layer.side, layer.side);
        if (!layer.opacity && !sprite.opacity)
            continue;
        if (layer.revision == sprite.revision && sprite.opacity == layer.opacity && sprite.rect == position)
            continue;
        dirty += sprite.rect;
        if (layer.opacity) {
            if (sprite.revision != layer.revision || !sprite.opacity)
                sprite.pixels = borrowed(layer).copy();
            dirty += position;
        }
        sprite.rect = position;
        sprite.revision = layer.revision;
        sprite.opacity = layer.opacity;
    }
    if (!dirty.isEmpty())
        update(dirty);
}

void Field::paintEvent(QPaintEvent *) {
    QPainter p(this);
    p.fillRect(rect(), palette().base());
    p.setPen(palette().color(QPalette::WindowText));
    auto label = font();
    label.setPixelSize(15);
    label.setBold(true);
    p.setFont(label);
    p.drawText(QRect(0, full ? 27 : 55, width(), 25), Qt::AlignCenter, "Mouse preview");
    if (full) {
        label.setBold(false);
        label.setPixelSize(14);
        p.setFont(label);
        p.drawText(rect().adjusted(0, 0, 0, -30), Qt::AlignHCenter | Qt::AlignBottom,
                   "Move, click, drag or scroll to test your settings");
    } else if (following) {
        p.drawText(rect(), Qt::AlignCenter, "Following on desktop");
    }
    for (const auto &sprite : sprites) {
        if (!sprite.opacity)
            continue;
        p.setOpacity(sprite.opacity / 255.);
        p.drawImage(sprite.rect.topLeft(), sprite.pixels);
    }
}

void Field::updateInput(int kind, QPointF pos) {
    target = pos;
    if (kind == 1 || kind == 2)
        pressed = kind == 1;
    if (kind == 10 || kind == 11)
        middle = kind == 10;
    animation.event(kind, target.toPoint(), area());
}

void Field::releaseButtons() {
    if (pressed)
        updateInput(2, target);
    if (middle)
        updateInput(11, target);
}
void Field::mouseMoveEvent(QMouseEvent *e) {
    updateInput(0, e->position());
}
void Field::mousePressEvent(QMouseEvent *e) {
    if (e->button() == Qt::LeftButton)
        updateInput(1, e->position());
    if (e->button() == Qt::RightButton)
        updateInput(3, e->position());
    if (e->button() == Qt::MiddleButton)
        updateInput(10, e->position());
}
void Field::mouseReleaseEvent(QMouseEvent *e) {
    if (e->button() == Qt::LeftButton && pressed)
        updateInput(2, e->position());
    if (e->button() == Qt::MiddleButton && middle)
        updateInput(11, e->position());
}
void Field::wheelEvent(QWheelEvent *e) {
    auto delta = e->angleDelta();
    if (delta.isNull())
        delta = e->pixelDelta();
    if (!delta.isNull())
        updateInput(delta.y() - delta.x() < 0 ? 4 : 7, e->position());
}

void Field::keyPressEvent(QKeyEvent *e) {
    if (full && e->key() == Qt::Key_Escape)
        close();
    else
        QWidget::keyPressEvent(e);
}
void Field::focusOutEvent(QFocusEvent *) {
    releaseButtons();
}
