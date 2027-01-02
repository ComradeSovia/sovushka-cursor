#pragma once

#include "pointer.h"
#include <vector>

struct wl_registry;
struct wl_seat;
struct wl_pointer;
struct wl_output;
struct ext_output_image_capture_source_manager_v1;
struct ext_image_copy_capture_manager_v1;

// Check once at startup, before making a request that could open a prompt.
void checkHyprlandPrompt(QObject *owner, std::function<void(bool)> ready);

// Bound on the Qt thread to the overlay's private Wayland connection. Only
// cursor metadata is requested. There are no frame, clipboard or key requests.
class HyprlandPointer final : public PointerSource {
    struct Cursor;
    std::vector<std::unique_ptr<Cursor>> cursors;
    wl_seat *seat = nullptr;
    wl_pointer *pointer = nullptr;
    ext_output_image_capture_source_manager_v1 *sources = nullptr;
    ext_image_copy_capture_manager_v1 *manager = nullptr;
    uint32_t seatId = 0;
    bool hasPointer = false;
    QTimer firstPosition;
    std::function<void(QPoint)> moved;
    Failure fail;

public:
    explicit HyprlandPointer(int timeoutMs = 15000);
    ~HyprlandPointer() override;
    void global(wl_registry *, uint32_t id, const char *type, uint32_t version);
    void removed(uint32_t id);
    QString start(std::function<void(QPoint)> onMove, Failure onError) override;
    bool watch(wl_output *, std::function<QRect()> geometry);
    void dispatch();
};
