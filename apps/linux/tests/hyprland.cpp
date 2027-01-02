// Real Wayland messages over a private socket pair. The server deliberately
// implements only output sources and pointer metadata, never image requests.
#include "hyprland.h"
#include "ext-image-capture-source-server.h"
#include "ext-image-copy-capture-server.h"
#include <QCoreApplication>
#include <QDir>
#include <QEventLoop>
#include <QLocalServer>
#include <QLocalSocket>
#include <QTemporaryDir>
#include <cassert>
#include <cstdio>
#include <cstring>
#include <poll.h>
#include <sys/socket.h>
#include <wayland-client.h>
#include <wayland-server.h>

namespace {
void promptChecks() {
    QTemporaryDir dir;
    assert(dir.isValid());
    qputenv("XDG_RUNTIME_DIR", dir.path().toUtf8());
    qputenv("HYPRLAND_INSTANCE_SIGNATURE", "isolated");
    qputenv("PATH", dir.path().toUtf8());
    const auto path = dir.path() + "/hypr/isolated";
    assert(QDir().mkpath(path));
    QLocalServer server;
    assert(server.listen(path + "/.socket.sock"));
    auto check = [&](const QByteArray &reply, bool expected) {
        QEventLoop loop;
        bool answered = false, delivered = false;
        QObject::connect(&server, &QLocalServer::newConnection, &loop, [&] {
            auto *socket = server.nextPendingConnection();
            assert(socket);
            QObject::connect(socket, &QLocalSocket::readyRead, &loop, [&, socket] {
                assert(socket->readAll() == "j/getoption ecosystem:enforce_permissions");
                answered = true;
                assert(socket->write(reply) == reply.size());
                socket->flush();
                socket->disconnectFromServer();
            });
        });
        checkHyprlandPrompt(&loop, [&](bool safe) {
            assert(!delivered && safe == expected);
            delivered = true;
            loop.quit();
        });
        QTimer::singleShot(1500, &loop, &QEventLoop::quit);
        loop.exec();
        assert(delivered && answered);
    };
    check(R"({"option":"ecosystem:enforce_permissions","bool":true})", false);
    check(R"({"option":"ecosystem:enforce_permissions","bool":false})", true);
    check(R"({"option":"ecosystem:enforce_permissions","int":0})", true);
    check(R"({"option":"unknown","bool":false})", false);
    check("unknown option", false);
    qputenv("HYPRLAND_INSTANCE_SIGNATURE", "../invalid");
    bool refused = false;
    checkHyprlandPrompt(&server, [&](bool safe) { refused = !safe; });
    assert(refused);
    puts("PASS: missing permission UI, opt-in checks and malformed compositor replies.");
}

void destroy(wl_client *, wl_resource *resource) {
    wl_resource_destroy(resource);
}

wl_resource *bind(wl_client *client, const wl_interface &type, uint32_t version, uint32_t id,
                  const void *methods, void *owner) {
    auto *r = wl_resource_create(client, &type, version, id);
    assert(r);
    wl_resource_set_implementation(r, methods, owner, nullptr);
    return r;
}

struct TestDisplay {
    wl_display *server = wl_display_create();
    wl_display *client = nullptr;
    wl_registry *registry = nullptr;
    wl_resource *seat = nullptr;
    std::vector<wl_resource *> sessions;
    std::vector<wl_output *> outputs;
    std::unique_ptr<HyprlandPointer> cursor;
    std::vector<QPoint> positions;
    QString failure;
    bool denied = false;

    explicit TestDisplay(bool supported = true, int timeoutMs = 15000)
        : cursor(std::make_unique<HyprlandPointer>(timeoutMs)) {
        int fds[2];
        assert(server && socketpair(AF_UNIX, SOCK_STREAM | SOCK_CLOEXEC, 0, fds) == 0);
        assert(wl_client_create(server, fds[0]));
        client = wl_display_connect_to_fd(fds[1]);
        assert(client);
        assert(wl_global_create(server, &wl_seat_interface, 5, this, bindSeat));
        for (int i = 0; i < 2; ++i)
            assert(wl_global_create(server, &wl_output_interface, 1, this,
                                    [](wl_client *c, void *p, uint32_t v, uint32_t id) {
                                        bind(c, wl_output_interface, v, id, nullptr, p);
                                    }));
        if (supported) {
            assert(wl_global_create(server, &ext_output_image_capture_source_manager_v1_interface, 1,
                                    this, bindSources));
            assert(wl_global_create(server, &ext_image_copy_capture_manager_v1_interface, 1, this,
                                    bindManager));
        }
        registry = wl_display_get_registry(client);
        static const wl_registry_listener listener = {
            [](void *p, wl_registry *reg, uint32_t id, const char *name, uint32_t version) {
                auto &self = *static_cast<TestDisplay *>(p);
                if (!strcmp(name, "wl_output"))
                    self.outputs.push_back(static_cast<wl_output *>(wl_registry_bind(reg, id, &wl_output_interface, 1)));
                self.cursor->global(reg, id, name, version);
            },
            [](void *, wl_registry *, uint32_t) {}};
        wl_registry_add_listener(registry, &listener, this);
        pump();
        pump();
        assert(outputs.size() == 2 && seat);
    }

    ~TestDisplay() {
        cursor.reset();
        for (auto *o : outputs)
            wl_output_destroy(o);
        wl_registry_destroy(registry);
        wl_display_disconnect(client);
        wl_display_destroy_clients(server);
        wl_display_destroy(server);
    }

    static void bindSeat(wl_client *c, void *p, uint32_t v, uint32_t id) {
        static const struct wl_seat_interface methods = {
            [](wl_client *client, wl_resource *r, uint32_t handle) {
                static const struct wl_pointer_interface methods = {nullptr, destroy};
                bind(client, wl_pointer_interface, 5, handle, &methods, wl_resource_get_user_data(r));
            },
            nullptr, nullptr, destroy};
        auto *seat = bind(c, wl_seat_interface, v, id, &methods, p);
        static_cast<TestDisplay *>(p)->seat = seat;
        wl_seat_send_capabilities(seat, WL_SEAT_CAPABILITY_POINTER);
    }

    static void bindSources(wl_client *c, void *p, uint32_t v, uint32_t id) {
        static const struct ext_output_image_capture_source_manager_v1_interface methods = {
            [](wl_client *client, wl_resource *r, uint32_t handle, wl_resource *out) {
                assert(out);
                static const struct ext_image_capture_source_v1_interface methods = {destroy};
                bind(client, ext_image_capture_source_v1_interface, 1, handle, &methods, wl_resource_get_user_data(r));
            }, destroy};
        bind(c, ext_output_image_capture_source_manager_v1_interface, v, id, &methods, p);
    }

    static void bindManager(wl_client *c, void *p, uint32_t v, uint32_t id) {
        static const struct ext_image_copy_capture_manager_v1_interface methods = {
            nullptr,
            [](wl_client *client, wl_resource *r, uint32_t handle, wl_resource *source, wl_resource *pointer) {
                assert(source && pointer);
                auto *self = static_cast<TestDisplay *>(wl_resource_get_user_data(r));
                // A denied request receives no session resource or events.
                if (self->denied)
                    return;
                static const struct ext_image_copy_capture_cursor_session_v1_interface methods = {destroy, nullptr};
                self->sessions.push_back(bind(client, ext_image_copy_capture_cursor_session_v1_interface,
                                              1, handle, &methods, self));
            }, destroy};
        bind(c, ext_image_copy_capture_manager_v1_interface, v, id, &methods, p);
    }

    void pump() {
        assert(wl_display_flush(client) >= 0);
        assert(wl_event_loop_dispatch(wl_display_get_event_loop(server), 0) >= 0);
        wl_display_flush_clients(server);
        pollfd ready{wl_display_get_fd(client), POLLIN, 0};
        if (poll(&ready, 1, 0) > 0)
            assert(wl_display_dispatch(client) >= 0);
        assert(wl_display_get_error(client) == 0);
        cursor->dispatch();
    }

    QString start() {
        PointerSource &source = *cursor;
        return source.start([this](QPoint p) { positions.push_back(p); },
                            [this](const QString &reason) { failure = reason; });
    }
};
} // namespace

int main(int argc, char **argv) {
    QCoreApplication app(argc, argv);
    promptChecks();
    {
        TestDisplay old(false);
        assert(old.start().contains("Hyprland"));
        assert(old.positions.empty() && old.sessions.empty());
    }
    {
        TestDisplay noMouse;
        wl_seat_send_capabilities(noMouse.seat, 0);
        noMouse.pump();
        assert(noMouse.start().contains("mouse"));
    }
    {
        TestDisplay blocked(true, 0);
        blocked.denied = true;
        assert(blocked.start().isEmpty());
        assert(blocked.cursor->watch(blocked.outputs[0], [] { return QRect(0, 0, 1200, 900); }));
        blocked.pump();
        app.processEvents();
        assert(blocked.positions.empty() && blocked.sessions.empty());
        assert(blocked.failure.contains("cursorpos"));
    }
    TestDisplay d(true, 0);
    assert(d.start().isEmpty());
    assert(d.cursor->watch(d.outputs[0], [] { return QRect(-1280, -180, 1280, 720); }));
    assert(d.cursor->watch(d.outputs[1], [] { return QRect(0, 0, 1600, 900); }));
    d.pump();
    assert(d.sessions.size() == 2 && d.positions.empty());
    auto *left = d.sessions.front();
    auto *right = d.sessions.back();
    ext_image_copy_capture_cursor_session_v1_send_enter(left);
    d.pump();
    app.processEvents();
    assert(d.failure.isEmpty());
    assert(d.positions.back() == QPoint(-1280, -180));
    for (int i = 0; i < 100; ++i)
        ext_image_copy_capture_cursor_session_v1_send_position(left, i, 80);
    ext_image_copy_capture_cursor_session_v1_send_hotspot(left, 18, 19);
    d.pump();
    assert(d.positions.size() == 2 && d.positions.back() == QPoint(-1181, -100));
    ext_image_copy_capture_cursor_session_v1_send_position(left, 1279, 190);
    ext_image_copy_capture_cursor_session_v1_send_enter(right);
    ext_image_copy_capture_cursor_session_v1_send_position(right, -1, 10);
    d.pump();
    assert(d.positions.size() == 3 && d.positions.back() == QPoint(-1, 10));
    ext_image_copy_capture_cursor_session_v1_send_position(left, 1280, 190);
    ext_image_copy_capture_cursor_session_v1_send_position(right, 0, 10);
    d.pump();
    assert(d.positions.size() == 4 && d.positions.back() == QPoint(0, 10));
    ext_image_copy_capture_cursor_session_v1_send_leave(left);
    ext_image_copy_capture_cursor_session_v1_send_position(right, 160, 900);
    d.pump();
    d.pump();
    assert(d.positions.size() == 4 && d.failure.isEmpty());
    ext_image_copy_capture_cursor_session_v1_send_position(right, 334, 99);
    ext_image_copy_capture_cursor_session_v1_send_leave(right);
    d.pump();
    assert(d.positions.size() == 4);
    ext_image_copy_capture_cursor_session_v1_send_enter(right);
    d.pump();
    assert(d.positions.size() == 5 && d.positions.back() == QPoint(334, 99));
    wl_seat_send_capabilities(d.seat, 0);
    d.pump();
    assert(d.failure.contains("Hyprland"));
    puts("PASS: Hyprland position events, coalescing, seams, re-entry, missing seat, denial and timeout.");
}
