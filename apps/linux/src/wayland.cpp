// Native Wayland overlay. KWin or Hyprland supplies pointer coordinates on opt-in.
// One transparent pixel per output anchors four small synchronized subsurfaces.
// Only changed sprites get new shared memory. Motion moves existing buffers.
#include "desktop.h"
#include "hyprland.h"
#include "kwin.h"
#include "layer.h"
#include "pointer.h"
#include "viewporter.h"
#include <QPointer>
#include <QSocketNotifier>
#include <array>
#include <cerrno>
#include <cstring>
#include <set>
#include <sys/mman.h>
#include <unistd.h>
#include <vector>
#include <wayland-client.h>

namespace {
class WaylandDesktop final : public Desktop {
    struct Sprite {
        wl_surface *surface = nullptr;
        wl_subsurface *child = nullptr;
        uint64_t revision = 0;
        uint32_t opacity = 0;
        QPoint at;
    };
    struct Output {
        WaylandDesktop *desktop = nullptr;
        uint32_t id = 0;
        QString name;
        wl_output *output = nullptr;
        QPointer<QScreen> screen;
        wl_surface *surface = nullptr;
        wp_viewport *viewport = nullptr;
        zwlr_layer_surface_v1 *role = nullptr;
        std::array<Sprite, 4> sprites{};
        QSize size;
        QPoint origin;
        bool closed = false;
        int scale = 1;
        qreal refresh = 60.;
    };
    wl_display *display = nullptr;
    wl_registry *registry = nullptr;
    wl_compositor *compositor = nullptr;
    wl_subcompositor *sub = nullptr;
    wl_shm *shm = nullptr;
    wp_viewporter *viewporter = nullptr;
    zwlr_layer_shell_v1 *shell = nullptr;
    std::vector<std::unique_ptr<Output>> outputs;
    std::set<wl_buffer *> inFlight;
    std::unique_ptr<QSocketNotifier> reader, writer;
    std::unique_ptr<PointerSource> pointer;
    // Non-owning access to Wayland-specific events on the selected source.
    HyprlandPointer *hyprland = nullptr;
    std::function<void()> refresh;
    Input input;
    Failure fail;
    bool stopped = false;
    bool positioned = false;
    int density = 1;

    QRect geometry(const Output &o) const {
        if (hyprland)
            return QRect(o.origin, o.size);
        return o.screen ? o.screen->geometry() : QRect();
    }

    void moved(QPoint p) {
        if (stopped)
            return;
        // Both pointer sources report logical desktop coordinates. Convert
        // the position and bounds together on the owning display.
        for (auto &o : outputs) {
            const auto screen = geometry(*o);
            if (o->closed || !o->surface || !screen.contains(p))
                continue;
            const auto rate = hyprland ? o->refresh : o->screen->refreshRate();
            const QRect pixels(screen.topLeft() * density, screen.size() * density);
            positioned = true;
            input(0, p * density, bounds(pixels, density, rate));
            return;
        }
    }

    void error(const QString &message, bool outputsChanged = false) {
        if (stopped)
            return;
        stopped = true;
        if (reader)
            reader->setEnabled(false);
        if (writer)
            writer->setEnabled(false);
        if (outputsChanged && refresh && reader)
            refresh();
        else
            fail(message);
    }

    static void global(void *data, wl_registry *registry, uint32_t id, const char *type, uint32_t version) {
        auto &d = *static_cast<WaylandDesktop *>(data);
        if (d.hyprland)
            d.hyprland->global(registry, id, type, version);
        auto bind = [&](const wl_interface &iface, uint32_t maximum) {
            return wl_registry_bind(registry, id, &iface, std::min(version, maximum));
        };
        if (!strcmp(type, "wl_compositor"))
            d.compositor = static_cast<wl_compositor *>(bind(wl_compositor_interface, 4));
        else if (!strcmp(type, "wl_subcompositor"))
            d.sub = static_cast<wl_subcompositor *>(bind(wl_subcompositor_interface, 1));
        else if (!strcmp(type, "wl_shm"))
            d.shm = static_cast<wl_shm *>(bind(wl_shm_interface, 1));
        else if (!strcmp(type, "wp_viewporter"))
            d.viewporter = static_cast<wp_viewporter *>(bind(wp_viewporter_interface, 1));
        else if (!strcmp(type, "zwlr_layer_shell_v1"))
            d.shell = static_cast<zwlr_layer_shell_v1 *>(bind(zwlr_layer_shell_v1_interface, 1));
        else if (!strcmp(type, "wl_output")) {
            static const wl_output_listener listener = {
                [](void *p, wl_output *, int x, int y, int, int, int, const char *, const char *, int) {
                    static_cast<Output *>(p)->origin = {x, y};
                },
                [](void *p, wl_output *, uint32_t flags, int, int, int rate) {
                    if (flags & WL_OUTPUT_MODE_CURRENT)
                        static_cast<Output *>(p)->refresh = rate / 1000.;
                },
                [](void *, wl_output *) {},
                [](void *p, wl_output *, int scale) {
                    auto &o = *static_cast<Output *>(p);
                    auto &d = *o.desktop;
                    // An integer scale transition can leave the layer at its
                    // previous logical extent without another configure.
                    if (d.hyprland && d.reader && o.scale != scale)
                        d.error("Your display scale changed. Start follow again.", true);
                    o.scale = scale;
                },
                [](void *p, wl_output *, const char *name) { static_cast<Output *>(p)->name = name; },
                [](void *, wl_output *, const char *) {}};
            auto o = std::make_unique<Output>();
            o->desktop = &d;
            o->id = id;
            o->output = static_cast<wl_output *>(bind(wl_output_interface, 4));
            wl_output_add_listener(o->output, &listener, o.get());
            d.outputs.push_back(std::move(o));
            if (d.reader)
                d.error("Your display layout changed. Start follow again.", true);
        }
    }

    static void removed(void *data, wl_registry *, uint32_t id) {
        auto &d = *static_cast<WaylandDesktop *>(data);
        if (d.hyprland)
            d.hyprland->removed(id);
        for (auto &o : d.outputs)
            if (o->id == id)
                d.error("A screen disconnected. Start follow again.", true);
    }

    static void released(void *data, wl_buffer *buffer) {
        static_cast<WaylandDesktop *>(data)->inFlight.erase(buffer);
        wl_buffer_destroy(buffer);
    }

    bool attach(wl_surface *surface, QSize size, const QImage *image, int inset = 0) {
        // memfd starts zeroed. The anchor needs no pixel writes.
        const auto bytes = int64_t(size.width()) * size.height() * 4;
        if (size.isEmpty() || bytes > 512 * 1024 * 1024 || inFlight.size() >= 128)
            return false;
        int fd = memfd_create("sovushka", MFD_CLOEXEC);
        if (fd < 0)
            return false;
        if (ftruncate(fd, bytes) != 0 || (image && pwrite(fd, image->constBits(), bytes, 0) != bytes)) {
            close(fd);
            return false;
        }
        auto *pool = wl_shm_create_pool(shm, fd, int(bytes));
        close(fd);
        if (!pool)
            return false;
        const int stride = size.width() * 4;
        auto *buffer = wl_shm_pool_create_buffer(pool, inset * (stride + 4), size.width() - 2 * inset,
                                                 size.height() - 2 * inset, stride, WL_SHM_FORMAT_ARGB8888);
        wl_shm_pool_destroy(pool);
        if (!buffer)
            return false;
        inFlight.insert(buffer);
        static const wl_buffer_listener listener = {released};
        wl_buffer_add_listener(buffer, &listener, this);
        wl_surface_attach(surface, buffer, 0, 0);
        wl_surface_damage(surface, 0, 0, size.width(), size.height());
        return true;
    }

    static void configure(void *data, zwlr_layer_surface_v1 *role, uint32_t serial, uint32_t width,
                          uint32_t height) {
        auto &o = *static_cast<Output *>(data);
        auto &d = *o.desktop;
        zwlr_layer_surface_v1_ack_configure(role, serial);
        QSize size(width, height);
        if (size.isEmpty() && o.screen)
            size = o.screen->size();
        if (size != o.size) {
            if (size.isEmpty()) {
                d.error("Wayland did not supply a display size.");
                return;
            }
            if (o.viewport)
                wp_viewport_set_destination(o.viewport, size.width(), size.height());
            // Stretch the same transparent pixel on resize. Keep the previous
            // sparse mapping only on older compositors without viewporter.
            if ((!o.viewport || o.size.isEmpty()) &&
                !d.attach(o.surface, o.viewport ? QSize(1, 1) : size, nullptr)) {
                d.error("Could not allocate the transparent desktop layer.");
                return;
            }
        }
        o.size = size;
        wl_surface_commit(o.surface);
    }
    static void closed(void *data, zwlr_layer_surface_v1 *) {
        auto &o = *static_cast<Output *>(data);
        auto *d = o.desktop;
        o.closed = true;
        auto report = [d] { d->error("The compositor closed the owl layer."); };
        // Hyprland closes the layer before announcing a removed output.
        // Only a registry change may restart follow. A standalone close is
        // respected, and destroying the reader cancels this callback.
        if (d->hyprland && d->reader)
            QTimer::singleShot(180, d->reader.get(), report);
        else
            report();
    }

    wl_surface *transparent() {
        auto *surface = wl_compositor_create_surface(compositor);
        auto *empty = wl_compositor_create_region(compositor);
        wl_surface_set_input_region(surface, empty);
        wl_region_destroy(empty);
        return surface;
    }

    void create(Output &o) {
        o.surface = transparent();
        if (viewporter)
            o.viewport = wp_viewporter_get_viewport(viewporter, o.surface);
        auto level = hyprland ? ZWLR_LAYER_SHELL_V1_LAYER_OVERLAY : ZWLR_LAYER_SHELL_V1_LAYER_TOP;
        o.role = zwlr_layer_shell_v1_get_layer_surface(shell, o.surface, o.output, level, "sovushka");
        static const zwlr_layer_surface_v1_listener listener = {configure, closed};
        zwlr_layer_surface_v1_add_listener(o.role, &listener, &o);
        zwlr_layer_surface_v1_set_size(o.role, 0, 0);
        zwlr_layer_surface_v1_set_anchor(
            o.role, ZWLR_LAYER_SURFACE_V1_ANCHOR_TOP | ZWLR_LAYER_SURFACE_V1_ANCHOR_BOTTOM |
                        ZWLR_LAYER_SURFACE_V1_ANCHOR_LEFT | ZWLR_LAYER_SURFACE_V1_ANCHOR_RIGHT);
        zwlr_layer_surface_v1_set_exclusive_zone(o.role, -1);
        zwlr_layer_surface_v1_set_keyboard_interactivity(o.role, 0);
        for (auto &sprite : o.sprites) {
            sprite.surface = transparent();
            if (density > 1)
                wl_surface_set_buffer_scale(sprite.surface, density);
            sprite.child = wl_subcompositor_get_subsurface(sub, sprite.surface, o.surface);
        }
        wl_surface_commit(o.surface);
    }

    void flush() {
        if (stopped)
            return;
        bool blocked = wl_display_flush(display) < 0;
        if (blocked && errno != EAGAIN) {
            error("The connection to the compositor closed.");
            return;
        }
        writer->setEnabled(blocked);
    }

public:
    explicit WaylandDesktop(std::function<void()> onLayout = {}) : refresh(std::move(onLayout)) {
        if (refresh) {
            auto source = std::make_unique<HyprlandPointer>();
            hyprland = source.get();
            pointer = std::move(source);
        } else {
            pointer = std::make_unique<KWinPointer>();
        }
    }

    ~WaylandDesktop() override {
        reader.reset();
        writer.reset();
        hyprland = nullptr;
        pointer.reset();
        if (!display)
            return;
        for (auto &o : outputs) {
            for (auto &sprite : o->sprites) {
                if (sprite.child)
                    wl_subsurface_destroy(sprite.child);
                if (sprite.surface)
                    wl_surface_destroy(sprite.surface);
            }
            if (o->role)
                zwlr_layer_surface_v1_destroy(o->role);
            if (o->viewport)
                wp_viewport_destroy(o->viewport);
            if (o->surface)
                wl_surface_destroy(o->surface);
            wl_output_destroy(o->output);
        }
        for (auto *b : inFlight)
            wl_buffer_destroy(b);
        if (shell)
            wl_proxy_destroy(reinterpret_cast<wl_proxy *>(shell));
        if (viewporter)
            wp_viewporter_destroy(viewporter);
        if (sub)
            wl_subcompositor_destroy(sub);
        if (shm)
            wl_shm_destroy(shm);
        if (compositor)
            wl_compositor_destroy(compositor);
        if (registry)
            wl_registry_destroy(registry);
        wl_display_flush(display);
        wl_display_disconnect(display);
    }

    QString start(Input in, Failure onError) override {
        input = std::move(in);
        fail = std::move(onError);
        display = wl_display_connect(nullptr);
        if (!display)
            return "Cannot connect to Wayland. Use the mouse preview here.";
        registry = wl_display_get_registry(display);
        static const wl_registry_listener listener = {global, removed};
        wl_registry_add_listener(registry, &listener, this);
        if (wl_display_roundtrip(display) < 0 || wl_display_roundtrip(display) < 0 || !compositor || !sub ||
            !shm || !shell || outputs.empty())
            return "This session does not provide transparent desktop layers.";
        if (hyprland) {
            // Use one pixel grid for the scene, including across screens with
            // different scales. The renderer makes even-sized sprites. Cap
            // rasterization at 2x and leave final scaling to the compositor.
            if (wl_compositor_get_version(compositor) >= WL_SURFACE_SET_BUFFER_SCALE_SINCE_VERSION &&
                std::any_of(outputs.begin(), outputs.end(), [](const auto &o) { return o->scale > 1; }))
                density = 2;
        }
        auto screens = QGuiApplication::screens();
        for (auto &o : outputs) {
            for (auto *s : screens)
                if ((!o->name.isEmpty() && s->name() == o->name) ||
                    (screens.size() == 1 && outputs.size() == 1))
                    o->screen = s;
            if (hyprland || o->screen)
                create(*o);
        }
        if (wl_display_roundtrip(display) < 0 || stopped ||
            std::none_of(outputs.begin(), outputs.end(), [](const auto &o) { return o->surface; }))
            return "Could not match the desktop to a Wayland display.";
        const int fd = wl_display_get_fd(display);
        reader = std::make_unique<QSocketNotifier>(fd, QSocketNotifier::Read);
        writer = std::make_unique<QSocketNotifier>(fd, QSocketNotifier::Write);
        QObject::connect(reader.get(), &QSocketNotifier::activated, reader.get(), [this] {
            if (wl_display_dispatch(display) < 0)
                error("The Wayland session ended.");
            if (hyprland && !stopped)
                hyprland->dispatch();
            flush();
        });
        QObject::connect(writer.get(), &QSocketNotifier::activated, writer.get(), [this] { flush(); });
        auto message = pointer->start([this](QPoint p) { moved(p); },
                                      [this](const QString &reason) { error(reason); });
        if (!message.isEmpty())
            return message;
        if (hyprland) {
            checkHyprlandPrompt(reader.get(), [this](bool safe) {
                if (stopped)
                    return;
                if (!safe) {
                    error("Hyprland needs a permission dialog. Install hyprland-guiutils "
                          "and restart Hyprland, or use Preview.");
                    return;
                }
                for (auto &o : outputs) {
                    if (!hyprland->watch(o->output, [this, out = o.get()] { return geometry(*out); })) {
                        error("Could not subscribe to the Hyprland pointer. Try starting follow again.");
                        return;
                    }
                }
                flush();
            });
        }
        flush();
        return {};
    }

    void present(const Frame &frame) override {
        if (stopped || (hyprland && !positioned))
            return;
        for (auto &o : outputs) {
            if (o->closed || !o->surface || (!hyprland && !o->screen))
                continue;
            const auto screen = geometry(*o);
            bool changed = false;
            for (size_t i = 0; i < o->sprites.size(); ++i) {
                auto &sprite = o->sprites[i];
                const auto &l = frame.layers[i];
                // Subsurface positions are integer logical pixels. A 98px
                // ball texture at 2x would be 49 units across, putting its
                // center half a unit off. Skip one pixel of transparent
                // padding on each edge without moving or copying the image.
                const bool ball = i == o->sprites.size() - 1;
                const int inset = ball && density == 2 && l.side > 2 && l.side % 4 == 2 ? 1 : 0;
                const int side = (int(l.side) - 2 * inset) / density;
                const QRect rect(QPoint(l.x + inset, l.y + inset) / density, QSize(side, side));
                if (!l.opacity || !rect.intersects(screen)) {
                    if (sprite.opacity) {
                        wl_surface_attach(sprite.surface, nullptr, 0, 0);
                        wl_surface_commit(sprite.surface);
                        sprite.opacity = 0;
                        changed = true;
                    }
                    continue;
                }
                QPoint pos = rect.topLeft() - screen.topLeft();
                if (sprite.at != pos) {
                    wl_subsurface_set_position(sprite.child, pos.x(), pos.y());
                    sprite.at = pos;
                    changed = true;
                }
                if (sprite.opacity != l.opacity || sprite.revision != l.revision) {
                    auto image = l.opacity == 255 ? borrowed(l) : snapshot(l);
                    if (!attach(sprite.surface, image.size(), &image, inset)) {
                        error("The desktop ran out of drawing buffers. Follow has paused.");
                        return;
                    }
                    wl_surface_commit(sprite.surface);
                    sprite.opacity = l.opacity;
                    sprite.revision = l.revision;
                    changed = true;
                }
            }
            if (changed)
                wl_surface_commit(o->surface);
        }
        flush();
    }
};

// Recreate the private connection after hotplug, keeping the animation and
// Settings intact. The one-shot also coalesces changes from a docking station.
// Pause destroys this owner, cancelling any pending rebuild.
class HyprlandDesktop final : public Desktop {
    std::unique_ptr<WaylandDesktop> overlay;
    QTimer rebuild;
    Input input;
    Failure fail;

    QString open() {
        overlay.reset();
        overlay = std::make_unique<WaylandDesktop>([this] { rebuild.start(120); });
        return overlay->start(input, fail);
    }

public:
    QString start(Input in, Failure onError) override {
        input = std::move(in);
        fail = std::move(onError);
        rebuild.setSingleShot(true);
        QObject::connect(&rebuild, &QTimer::timeout, &rebuild, [this] {
            const auto reason = open();
            if (!reason.isEmpty())
                fail(reason);
        });
        return open();
    }

    void present(const Frame &frame) override { overlay->present(frame); }
};
} // namespace
std::unique_ptr<Desktop> waylandDesktop(bool hyprland) {
    if (hyprland)
        return std::make_unique<HyprlandDesktop>();
    return std::make_unique<WaylandDesktop>();
}
