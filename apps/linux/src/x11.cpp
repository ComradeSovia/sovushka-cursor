// X11 owns a separate connection for four tiny ARGB windows. We never grab a
// device or select keyboard events. The input shape is empty before first map.
#include "desktop.h"
#include <QSocketNotifier>
#include <X11/Xlib.h>
#include <X11/Xutil.h>
#include <X11/extensions/XInput2.h>
#include <X11/extensions/Xrender.h>
#include <X11/extensions/shape.h>
#include <array>

namespace {
class XDesktop final : public Desktop {
    struct Plane {
        Window window = 0;
        uint64_t revision = 0;
        unsigned opacity = 0;
        QRect rect;
    };
    Display *display = nullptr;
    Window root = 0;
    Colormap colors = 0;
    Atom manager = 0;
    GC gc = nullptr;
    XVisualInfo visual{};
    std::array<Plane, 4> planes{};
    std::unique_ptr<QSocketNotifier> notifier;
    QTimer fallback;
    int extension = 0;
    Input input;
    Failure fail;
    QPoint last;
    bool started = false;

    Area screen(QPoint p) const {
        for (auto *s : QGuiApplication::screens()) {
            const qreal scale = s->devicePixelRatio();
            QRect r(s->geometry().topLeft(), s->size() * scale);
            if (r.contains(p))
                return bounds(r, scale, s->refreshRate());
        }
        return bounds(QRect(0, 0, DisplayWidth(display, DefaultScreen(display)),
                            DisplayHeight(display, DefaultScreen(display))),
                      1., 60.);
    }
    void send(int kind) {
        Window a, b;
        unsigned mask;
        int x, y, wx, wy;
        if (!XQueryPointer(display, root, &a, &b, &x, &y, &wx, &wy, &mask))
            return;
        QPoint p(x, y);
        if (!kind && started && p == last)
            return;
        last = p;
        started = true;
        input(kind, p, screen(p));
    }
    void drain() {
        bool moved = false;
        while (XPending(display)) {
            XEvent e;
            XNextEvent(display, &e);
            if (e.type != GenericEvent || e.xcookie.extension != extension ||
                !XGetEventData(display, &e.xcookie))
                continue;
            const auto *raw = static_cast<XIRawEvent *>(e.xcookie.data);
            if (raw->evtype == XI_RawMotion)
                moved = true;
            if (raw->evtype == XI_RawButtonPress || raw->evtype == XI_RawButtonRelease) {
                bool down = raw->evtype == XI_RawButtonPress;
                int kind = -1;
                switch (raw->detail) {
                case 1:
                    kind = down ? 1 : 2;
                    break;
                case 2:
                    kind = down ? 10 : 11;
                    break;
                case 3:
                    if (down)
                        kind = 3;
                    break;
                case 4:
                case 6:
                    if (down)
                        kind = 7;
                    break;
                case 5:
                case 7:
                    if (down)
                        kind = 4;
                    break;
                }
                if (kind >= 0)
                    send(kind);
            }
            XFreeEventData(display, &e.xcookie);
        }
        if (moved)
            send(0);
    }
    void paint(Plane &plane, const Layer &l) {
        auto image = l.opacity == 255 ? borrowed(l) : snapshot(l);
        Pixmap buffer = XCreatePixmap(display, plane.window, l.side, l.side, 32);
        auto *data = reinterpret_cast<char *>(const_cast<uchar *>(image.constBits()));
        XImage *x = XCreateImage(display, visual.visual, 32, ZPixmap, 0, data, l.side, l.side, 32,
                                 image.bytesPerLine());
        XPutImage(display, buffer, gc, x, 0, 0, 0, 0, l.side, l.side);
        x->data = nullptr;
        XDestroyImage(x);
        XSetWindowBackgroundPixmap(display, plane.window, buffer);
        XFreePixmap(display, buffer);
        XClearWindow(display, plane.window);
        plane.revision = l.revision;
        plane.opacity = l.opacity;
    }

public:
    ~XDesktop() override {
        fallback.stop();
        notifier.reset();
        if (display) {
            if (gc)
                XFreeGC(display, gc);
            for (auto &p : planes)
                if (p.window)
                    XDestroyWindow(display, p.window);
            if (colors)
                XFreeColormap(display, colors);
            XCloseDisplay(display);
        }
    }

    QString start(Input in, Failure error) override {
        input = std::move(in);
        fail = std::move(error);
        display = XOpenDisplay(nullptr);
        if (!display)
            return "The X11 desktop is unavailable.";
        const int index = DefaultScreen(display);
        root = RootWindow(display, index);
        manager = XInternAtom(display, ("_NET_WM_CM_S" + QByteArray::number(index)).constData(), False);
        if (!XGetSelectionOwner(display, manager))
            return "Enable desktop compositing to show the transparent owl.";
        int major = 0, minor = 0, event = 0, err = 0;
        if (!XShapeQueryExtension(display, &event, &err) || !XShapeQueryVersion(display, &major, &minor) ||
            major * 10 + minor < 11 || !XMatchVisualInfo(display, index, 32, TrueColor, &visual))
            return "Click-through windows are unavailable on this display.";
        auto *format = XRenderFindVisualFormat(display, visual.visual);
        if (!format || !format->direct.alphaMask)
            return "No transparent X11 visual is available.";
        // XI 2.1 delivers raw releases during the implicit grab of a click
        // in another app. XI 2.0 can leave the companion stuck in a drag.
        major = 2;
        minor = 1;
        if (!XQueryExtension(display, "XInputExtension", &extension, &event, &err) ||
            XIQueryVersion(display, &major, &minor) != Success || major * 10 + minor < 21)
            return "Desktop follow needs XInput 2.1.";
        colors = XCreateColormap(display, root, visual.visual, AllocNone);
        XSetWindowAttributes attrs{};
        attrs.override_redirect = True;
        attrs.colormap = colors;
        for (auto &plane : planes) {
            plane.window =
                XCreateWindow(display, root, 0, 0, 1, 1, 0, 32, InputOutput, visual.visual,
                              CWColormap | CWBackPixel | CWBorderPixel | CWOverrideRedirect, &attrs);
            XStoreName(display, plane.window, "Sovushka Overlay");
            XShapeCombineRectangles(display, plane.window, ShapeInput, 0, 0, nullptr, 0, ShapeSet, Unsorted);
            int count = -1, order = 0;
            XFree(XShapeGetRectangles(display, plane.window, ShapeInput, &count, &order));
            if (count != 0)
                return "This display could not make the owl click-through.";
        }
        gc = XCreateGC(display, planes[0].window, 0, nullptr);
        unsigned char events[XIMaskLen(XI_RawMotion)]{};
        XISetMask(events, XI_RawMotion);
        XISetMask(events, XI_RawButtonPress);
        XISetMask(events, XI_RawButtonRelease);
        XIEventMask mask{XIAllMasterDevices, int(sizeof(events)), events};
        if (XISelectEvents(display, root, &mask, 1) != Success)
            return "This display does not provide pointer events.";
        notifier = std::make_unique<QSocketNotifier>(ConnectionNumber(display), QSocketNotifier::Read);
        QObject::connect(notifier.get(), &QSocketNotifier::activated, notifier.get(), [this] { drain(); });
        // Warps made by accessibility tools can change position without raw motion.
        QObject::connect(&fallback, &QTimer::timeout, &fallback, [this] {
            if (!XGetSelectionOwner(display, manager)) {
                fallback.stop();
                fail("Desktop compositing stopped. Follow has been paused.");
                return;
            }
            drain();
            send(0);
        });
        fallback.start(500);
        send(0);
        return {};
    }
    void present(const Frame &frame) override {
        bool mapped = false;
        for (size_t i = 0; i < planes.size(); ++i) {
            auto &p = planes[i];
            const auto &l = frame.layers[i];
            if (!l.opacity || !l.side) {
                if (p.opacity)
                    XUnmapWindow(display, p.window);
                p.opacity = 0;
                continue;
            }
            const bool show = !p.opacity;
            const QRect rect(l.x, l.y, l.side, l.side);
            if (rect != p.rect) {
                XMoveResizeWindow(display, p.window, l.x, l.y, l.side, l.side);
                p.rect = rect;
            }
            if (p.revision != l.revision || p.opacity != l.opacity)
                paint(p, l);
            if (show) {
                XMapWindow(display, p.window);
                mapped = true;
            }
        }
        if (mapped) {
            for (const auto &p : planes)
                if (p.opacity)
                    XRaiseWindow(display, p.window);
        }
        XFlush(display);
    }
};
} // namespace
std::unique_ptr<Desktop> x11Desktop() {
    return std::make_unique<XDesktop>();
}
