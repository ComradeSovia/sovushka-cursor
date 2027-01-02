#include "hyprland.h"
#include "ext-image-capture-source.h"
#include "ext-image-copy-capture.h"
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocalSocket>
#include <QStandardPaths>
#include <cstring>
#include <utility>
#include <wayland-client.h>

bool hyprlandSession() {
    const auto desktop = qEnvironmentVariable("XDG_CURRENT_DESKTOP");
    const auto session = qEnvironmentVariable("XDG_SESSION_DESKTOP");
    const auto matches = [](const QString &name) {
        return name.compare("Hyprland", Qt::CaseInsensitive) == 0 ||
               name.startsWith("hyprland-", Qt::CaseInsensitive);
    };
    for (const auto &name : desktop.split(':'))
        if (matches(name))
            return true;
    if (!desktop.isEmpty())
        return false;
    return matches(session) || (session.isEmpty() && !qEnvironmentVariableIsEmpty("HYPRLAND_INSTANCE_SIGNATURE"));
}

void checkHyprlandPrompt(QObject *owner, std::function<void(bool)> ready) {
    // Minimal installations can lack the dialog that Hyprland uses for
    // permissions. Avoid triggering a prompt there. One read-only IPC
    // request checks whether the compositor can run without the helper.
    if (!QStandardPaths::findExecutable("hyprland-dialog").isEmpty()) {
        ready(true);
        return;
    }
    const auto instance = qEnvironmentVariable("HYPRLAND_INSTANCE_SIGNATURE");
    const auto runtime = QStandardPaths::writableLocation(QStandardPaths::RuntimeLocation);
    if (runtime.isEmpty() || instance.isEmpty() || instance.contains('/') || instance == "." || instance == "..") {
        ready(false);
        return;
    }
    struct Probe final : QLocalSocket {
        using QLocalSocket::QLocalSocket;
        std::function<void(bool)> done;
        QByteArray data;
        ~Probe() override { disconnect(); }
        void finish(bool safe) {
            if (auto callback = std::exchange(done, {})) {
                deleteLater();
                callback(safe);
            }
        }
    };
    auto *probe = new Probe(owner);
    probe->done = std::move(ready);
    probe->setReadBufferSize(2048);
    QObject::connect(probe, &QLocalSocket::connected, probe, [probe] {
        probe->write("j/getoption ecosystem:enforce_permissions");
    });
    QObject::connect(probe, &QLocalSocket::readyRead, probe, [probe] {
        probe->data += probe->readAll();
        if (probe->data.size() > 2048)
            probe->finish(false);
    });
    QObject::connect(probe, &QLocalSocket::disconnected, probe, [probe] {
        const auto reply = QJsonDocument::fromJson(probe->data).object();
        const auto flag = reply.value("bool");
        const auto legacy = reply.value("int");
        probe->finish(reply.value("option").toString() == "ecosystem:enforce_permissions" &&
                      ((flag.isBool() && !flag.toBool()) ||
                       (flag.isUndefined() && legacy.isDouble() && legacy.toDouble() == 0)));
    });
    QTimer::singleShot(750, probe, [probe] { probe->finish(false); });
    probe->connectToServer(runtime + "/hypr/" + instance + "/.socket.sock");
}

struct HyprlandPointer::Cursor {
    ext_image_capture_source_v1 *source = nullptr;
    ext_image_copy_capture_cursor_session_v1 *session = nullptr;
    std::function<QRect()> geometry;
    QPoint position;
    bool inside = false, pending = false;

    ~Cursor() {
        // A denied request need not have created a server object. Drop the
        // client proxy locally. Closing the private display releases the
        // server's sessions even when no events were ever sent to this client.
        if (session)
            wl_proxy_destroy(reinterpret_cast<wl_proxy *>(session));
        if (source)
            ext_image_capture_source_v1_destroy(source);
    }
};

HyprlandPointer::HyprlandPointer(int timeoutMs) {
    firstPosition.setSingleShot(true);
    firstPosition.setInterval(timeoutMs);
}

HyprlandPointer::~HyprlandPointer() {
    firstPosition.stop();
    cursors.clear();
    if (pointer)
        wl_pointer_release(pointer);
    if (seat)
        wl_seat_release(seat);
    if (manager)
        ext_image_copy_capture_manager_v1_destroy(manager);
    if (sources)
        ext_output_image_capture_source_manager_v1_destroy(sources);
}

void HyprlandPointer::global(wl_registry *registry, uint32_t id, const char *type, uint32_t version) {
    if (!seat && !strcmp(type, "wl_seat") && version >= 5) {
        seatId = id;
        seat = static_cast<wl_seat *>(wl_registry_bind(registry, id, &wl_seat_interface, 5));
        static const wl_seat_listener listener = {
            [](void *p, wl_seat *, uint32_t caps) {
                auto &self = *static_cast<HyprlandPointer *>(p);
                self.hasPointer = caps & WL_SEAT_CAPABILITY_POINTER;
                if (!self.hasPointer && self.pointer)
                    self.fail("Hyprland lost the mouse. Reconnect it and start follow again.");
            },
            [](void *, wl_seat *, const char *) {}};
        if (seat)
            wl_seat_add_listener(seat, &listener, this);
    } else if (!sources && !strcmp(type, ext_output_image_capture_source_manager_v1_interface.name)) {
        sources = static_cast<ext_output_image_capture_source_manager_v1 *>(
            wl_registry_bind(registry, id, &ext_output_image_capture_source_manager_v1_interface, 1));
    } else if (!manager && !strcmp(type, ext_image_copy_capture_manager_v1_interface.name)) {
        manager = static_cast<ext_image_copy_capture_manager_v1 *>(
            wl_registry_bind(registry, id, &ext_image_copy_capture_manager_v1_interface, 1));
    }
}

void HyprlandPointer::removed(uint32_t id) {
    if (id == seatId) {
        hasPointer = false;
        if (pointer)
            fail("Hyprland changed input devices. Start follow again.");
    }
}

QString HyprlandPointer::start(std::function<void(QPoint)> onMove, Failure onError) {
    if (!manager || !sources)
        return "This session lacks cursor position support. Try Hyprland 0.54 or later, or use Preview.";
    if (!seat || !hasPointer || !(pointer = wl_seat_get_pointer(seat)))
        return "Hyprland has no mouse available. Connect a mouse or use Preview.";
    moved = std::move(onMove);
    fail = std::move(onError);
    QObject::connect(&firstPosition, &QTimer::timeout, &firstPosition, [this] {
        fail("No position from Hyprland. Check cursorpos permission for Sovushka, then start follow again.");
    });
    firstPosition.start();
    return {};
}

bool HyprlandPointer::watch(wl_output *output, std::function<QRect()> geometry) {
    auto cursor = std::make_unique<Cursor>();
    cursor->source = ext_output_image_capture_source_manager_v1_create_source(sources, output);
    if (!cursor->source)
        return false;
    // This request alone delivers enter/leave and pointer coordinates.
    // Never call get_capture_session or create an image or screen frame.
    cursor->session = ext_image_copy_capture_manager_v1_create_pointer_cursor_session(
        manager, cursor->source, pointer);
    if (!cursor->session)
        return false;
    cursor->geometry = std::move(geometry);
    using Session = ext_image_copy_capture_cursor_session_v1;
    static const ext_image_copy_capture_cursor_session_v1_listener listener = {
        [](void *p, Session *) {
            auto &c = *static_cast<Cursor *>(p);
            // Hyprland can omit position on entry at (0, 0) or on re-entry
            // at the last coordinates. Wait for the rest of the event batch.
            c.inside = c.pending = true;
        },
        [](void *p, Session *) {
            auto &c = *static_cast<Cursor *>(p);
            c.inside = c.pending = false;
        },
        [](void *p, Session *, int32_t x, int32_t y) {
            auto &c = *static_cast<Cursor *>(p);
            c.position = {x, y};
            c.pending = c.inside;
        },
        [](void *, Session *, int32_t, int32_t) {
            // Image hotspot changes do not move the cursor.
        }};
    if (ext_image_copy_capture_cursor_session_v1_add_listener(cursor->session, &listener, cursor.get()) < 0)
        return false;
    cursors.push_back(std::move(cursor));
    return true;
}

void HyprlandPointer::dispatch() {
    for (auto &cursor : cursors) {
        if (!cursor->pending)
            continue;
        cursor->pending = false;
        // Hyprland 0.54 through 0.57 sends logical output-local coordinates.
        // At a seam both outputs can see the image. Only the monitor
        // containing its hotspot owns the event, even with fractional scale.
        const auto area = cursor->geometry();
        const auto pos = cursor->position;
        if (pos.x() < 0 || pos.y() < 0 || pos.x() >= area.width() || pos.y() >= area.height())
            continue;
        firstPosition.stop();
        moved(pos + area.topLeft());
    }
}
