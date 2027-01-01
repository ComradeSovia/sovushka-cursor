// Optional macOS-only wrapper for a Wine benchmark. It samples just the
// direct child it launches. Physical footprint is not Windows private bytes.
#include <errno.h>
#include <libproc.h>
#include <mach/mach_time.h>
#include <spawn.h>
#include <stdio.h>
#include <stdlib.h>
#include <sys/resource.h>
#include <sys/wait.h>
#include <time.h>
#include <unistd.h>

extern char **environ;

static double elapsed(void) {
    struct timespec t;
    clock_gettime(CLOCK_MONOTONIC, &t);
    return t.tv_sec + 1e-9 * t.tv_nsec;
}

int main(int argc, char **argv) {
    if (argc != 7 && argc != 8) {
        fprintf(stderr, "Usage: host-metrics /path/to/wine app.exe result.csv seconds mode host.csv [ball]\n");
        return 2;
    }
    FILE *f = fopen(argv[6], "w");
    if (!f) return 3;
    mach_timebase_info_data_t base;
    mach_timebase_info(&base);
    double tick = (double)base.numer / base.denom / 1e9;
    fprintf(f, "elapsed_s,user_s,kernel_s,physical_footprint_mib,resident_mib\n");
    char *command[] = {argv[1], argv[2], "--benchmark", argv[3], argv[4], argv[5], argv[7], NULL};
    pid_t pid;
    double start = elapsed();
    if (posix_spawn(&pid, argv[1], NULL, NULL, command, environ) != 0) return 4;
    int status = 0;
    for (;;) {
        pid_t finished = waitpid(pid, &status, WNOHANG);
        if (finished == pid) break;
        if (finished < 0 && errno != EINTR) return 5;
        struct rusage_info_v2 sample;
        if (proc_pid_rusage(pid, RUSAGE_INFO_V2, (rusage_info_t *)&sample) == 0) {
            fprintf(f, "%.4f,%.6f,%.6f,%.4f,%.4f\n", elapsed() - start,
                sample.ri_user_time * tick, sample.ri_system_time * tick,
                sample.ri_phys_footprint / 1048576., sample.ri_resident_size / 1048576.);
            fflush(f);
        }
        // This external observer never schedules or wakes the app.
        struct timespec sample_gap = {0, 250000000};
        nanosleep(&sample_gap, NULL);
    }
    fclose(f);
    return WIFEXITED(status) ? WEXITSTATUS(status) : 6;
}
