// Native Plasma overlay. KWin supplies logical pointer coordinates on opt-in.
// One transparent layer per output anchors four small synchronized subsurfaces.
// Only changed sprites get new shared memory. Motion moves existing buffers.
#include "desktop.h"
#include "kwin.h"
#include "layer.h"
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
#include "hyprland.h"
#include "pointer.h"
#include <algorithm>
#include <cstdlib>
#include <memory>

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
            zwlr_layer_surface_v1 *role = nullptr;
            std::array<Sprite, 4> sprites{};
            QSize size;
        };
        wl_display *display = nullptr;
        wl_registry *registry = nullptr;
        wl_compositor *compositor = nullptr;
        wl_subcompositor *sub = nullptr;
        wl_shm *shm = nullptr;
        zwlr_layer_shell_v1 *shell = nullptr;
        std::vector<std::unique_ptr<Output>> outputs;
        std::set<wl_buffer *> inFlight;
        std::unique_ptr<QSocketNotifier> reader, writer;
        std::unique_ptr<PointerSource> pointer;
        Input input;
        Failure fail;
        bool stopped = false;

        void error(const QString &message) {
            if (stopped)
                return;
            stopped = true;
            if (reader)
                reader->setEnabled(false);
            if (writer)
                writer->setEnabled(false);
            fail(message);
        }

        static void global(void *data, wl_registry *registry, uint32_t id, const char *type, uint32_t version) {
            auto &d = *static_cast<WaylandDesktop *>(data);
            auto bind = [&](const wl_interface &iface, uint32_t maximum) {
                return wl_registry_bind(registry, id, &iface, std::min(version, maximum));
            };
            if (!strcmp(type, "wl_compositor"))
                d.compositor = static_cast<wl_compositor *>(bind(wl_compositor_interface, 4));
            else if (!strcmp(type, "wl_subcompositor"))
                d.sub = static_cast<wl_subcompositor *>(bind(wl_subcompositor_interface, 1));
            else if (!strcmp(type, "wl_shm"))
                d.shm = static_cast<wl_shm *>(bind(wl_shm_interface, 1));
            else if (!strcmp(type, "zwlr_layer_shell_v1"))
                d.shell = static_cast<zwlr_layer_shell_v1 *>(bind(zwlr_layer_shell_v1_interface, 1));
            else if (!strcmp(type, "wl_output")) {
                static const wl_output_listener listener = {
                    [](void *, wl_output *, int, int, int, int, int, const char *, const char *, int) {},
                    [](void *, wl_output *, uint32_t, int, int, int) {},
                    [](void *, wl_output *) {},
                    [](void *, wl_output *, int) {},
                    [](void *p, wl_output *, const char *name) { static_cast<Output *>(p)->name = name; },
                    [](void *, wl_output *, const char *) {}};
                    auto o = std::make_unique<Output>();
                    o->desktop = &d;
                    o->id = id;
                    o->output = static_cast<wl_output *>(bind(wl_output_interface, 4));
                    wl_output_add_listener(o->output, &listener, o.get());
                    d.outputs.push_back(std::move(o));
                    if (d.reader)
                        d.error("Your display layout changed. Start follow again.");
            }
        }

        static void removed(void *data, wl_registry *, uint32_t id) {
            auto &d = *static_cast<WaylandDesktop *>(data);
            for (auto &o : d.outputs)
                if (o->id == id)
                    d.error("A screen disconnected. Start follow again.");
        }

        static void released(void *data, wl_buffer *buffer) {
            static_cast<WaylandDesktop *>(data)->inFlight.erase(buffer);
            wl_buffer_destroy(buffer);
        }

        bool attach(wl_surface *surface, QSize size, const QImage *image) {
            // The large, empty parent stays mapped without any pixel writes.
            // memfd pages start zeroed. No desktop pixels are ever read back.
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
            auto *buffer = wl_shm_pool_create_buffer(pool, 0, size.width(), size.height(), size.width() * 4,
                                                     WL_SHM_FORMAT_ARGB8888);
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
            if (size != o.size && !d.attach(o.surface, size, nullptr)) {
                d.error("Could not allocate the transparent desktop layer.");
                return;
            }
            o.size = size;
            wl_surface_commit(o.surface);
                              }
                              static void closed(void *data, zwlr_layer_surface_v1 *) {
                                  static_cast<Output *>(data)->desktop->error("The compositor closed the owl layer.");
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
                                  o.role = zwlr_layer_shell_v1_get_layer_surface(shell, o.surface, o.output,
                                                                                 ZWLR_LAYER_SHELL_V1_LAYER_TOP, "sovushka");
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
        ~WaylandDesktop() override {
            pointer.reset();
            reader.reset();
            writer.reset();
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
                if (o->surface)
                    wl_surface_destroy(o->surface);
                wl_output_destroy(o->output);
            }
            for (auto *b : inFlight)
                wl_buffer_destroy(b);
            if (shell)
                wl_proxy_destroy(reinterpret_cast<wl_proxy *>(shell));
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
            auto screens = QGuiApplication::screens();
            for (auto &o : outputs) {
                for (auto *s : screens)
                    if ((!o->name.isEmpty() && s->name() == o->name) ||
                        (screens.size() == 1 && outputs.size() == 1))
                        o->screen = s;
                    if (o->screen)
                        create(*o);
            }
            if (wl_display_roundtrip(display) < 0 || stopped ||
                std::none_of(outputs.begin(), outputs.end(), [](const auto &o) { return o->screen; }))
                return "Could not match the support compositor to a Wayland display.";
            const int fd = wl_display_get_fd(display);
            reader = std::make_unique<QSocketNotifier>(fd, QSocketNotifier::Read);
            writer = std::make_unique<QSocketNotifier>(fd, QSocketNotifier::Write);
            QObject::connect(reader.get(), &QSocketNotifier::activated, reader.get(), [this] {
                if (wl_display_dispatch(display) < 0)
                    error("The Wayland session ended.");
                flush();
            });
            QObject::connect(writer.get(), &QSocketNotifier::activated, writer.get(), [this] { flush(); });
            flush();
            if (std::getenv("HYPRLAND_INSTANCE_SIGNATURE"))
                pointer = std::make_unique<HyprlandPointer>();
            else
                pointer = std::make_unique<KWinPointer>();
            return pointer->start(
                [this](QPoint p) {
                    if (stopped)
                        return;
                    for (auto &o : outputs) {
                        if (o->screen && o->screen->geometry().contains(p)) {
                            input(0, p, bounds(o->screen->geometry(), 1., o->screen->refreshRate()));
                            break;
                        }
                    }
                },
                fail);
        }

        void present(const Frame &frame) override {
            if (stopped)
                return;
            for (auto &o : outputs) {
                if (!o->screen || !o->surface)
                    continue;
                const auto screen = o->screen->geometry();
                bool changed = false;
                for (size_t i = 0; i < o->sprites.size(); ++i) {
                    auto &sprite = o->sprites[i];
                    const auto &l = frame.layers[i];
                    const QRect rect(l.x, l.y, l.side, l.side);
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
                        if (!attach(sprite.surface, rect.size(), &image)) {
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
} // namespace
std::unique_ptr<Desktop> waylandDesktop() {
    return std::make_unique<WaylandDesktop>();
}
