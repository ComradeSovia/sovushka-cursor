#pragma once
#ifdef __cplusplus
extern "C" {
#endif

// One owner on the UI thread. Call finish exactly once, including on quit.
typedef struct SoviaUpdate SoviaUpdate;
enum { SoviaMac = 1, SoviaDeb = 3, SoviaRpm = 4, SoviaArch = 5, SoviaPortable = 6 };
SoviaUpdate *sovia_update_start(const char *version, unsigned target);
int sovia_update_poll(SoviaUpdate *task); // 0..99 progress, 100 ready, negative on failure
const char *sovia_update_path(SoviaUpdate *task); // borrowed until finish
const char *sovia_update_error(SoviaUpdate *task);
void sovia_update_finish(SoviaUpdate *task, int keep);

#ifdef __cplusplus
}
#endif
