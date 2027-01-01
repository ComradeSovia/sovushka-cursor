#pragma once
#include "desktop.h"
#include <QWidget>
#include <array>

class Field final : public QWidget {
    struct Sprite {
        QImage pixels;
        QRect rect;
        uint64_t revision = 0;
        unsigned opacity = 0;
    };
    std::array<Sprite, 4> sprites{};
    Animation animation;
    Style settings;
    QPointF target;
    const bool full;
    bool pressed = false, middle = false, following = false;
    void updateInput(int kind, QPointF pos);
    void releaseButtons();
    void rebuild();
    void submit(const Frame &);
    Area area() const;
    Style styleForField() const;

protected:
    void showEvent(QShowEvent *) override;
    void hideEvent(QHideEvent *) override;
    void resizeEvent(QResizeEvent *) override;
    void paintEvent(QPaintEvent *) override;
    void mouseMoveEvent(QMouseEvent *) override;
    void mousePressEvent(QMouseEvent *) override;
    void mouseReleaseEvent(QMouseEvent *) override;
    void wheelEvent(QWheelEvent *) override;
    void keyPressEvent(QKeyEvent *) override;
    void focusOutEvent(QFocusEvent *) override;

public:
    Field(bool fullscreen, Style style, QWidget *parent = nullptr);
    void change(Style style);
    void setFollowing(bool enabled);
};
