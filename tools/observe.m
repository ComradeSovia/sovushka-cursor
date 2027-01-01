// Separate, read-only observer. No key, pointer position or event stream is
// requested. Only the aggregate absence of system activity is classified.
#import <AppKit/AppKit.h>
#import <CoreGraphics/CoreGraphics.h>
#import <libproc.h>
#import <mach/mach_time.h>
#include <dlfcn.h>
#include <errno.h>
#include <time.h>

typedef boolean_t (*Visibility)(void);

int main(int argc, char **argv){
    @autoreleasepool {
        if(argc!=2)return 64;
        pid_t pid=atoi(argv[1]);
        if(pid<1)return 64;
        NSRunningApplication *app=[NSRunningApplication runningApplicationWithProcessIdentifier:pid];
        if(![app.bundleIdentifier isEqualToString:@"local.sovia.sovushka"] ||
           ![app.executableURL.lastPathComponent isEqualToString:@"sovushka"])return 65;
        struct rusage_info_v4 first={0}, last={0};
        mach_timebase_info_data_t clock;
        if(mach_timebase_info(&clock)!=KERN_SUCCESS)return 66;
        Visibility visible=(Visibility)dlsym(RTLD_DEFAULT,"CGCursorIsVisible");
        BOOL quiet=CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState,kCGAnyInputEventType)>=23.;
        int startVisible=visible?(int)visible():-1;
        if(proc_pid_rusage(pid,RUSAGE_INFO_V4,(rusage_info_t *)&first))return 67;
        uint64_t start=mach_absolute_time();
        struct timespec wait={.tv_sec=60};
        while(nanosleep(&wait,&wait)!=0)if(errno!=EINTR)return 68;
        uint64_t tick=mach_absolute_time()-start;
        if(proc_pid_rusage(pid,RUSAGE_INFO_V4,(rusage_info_t *)&last) ||
           first.ri_proc_start_abstime!=last.ri_proc_start_abstime)return 69;
        const double seconds=(tick*1.e-9*clock.numer)/clock.denom;
        quiet &= CGEventSourceSecondsSinceLastEventType(kCGEventSourceStateCombinedSessionState,kCGAnyInputEventType)>=seconds;
        int endVisible=visible?(int)visible():-1;
        uint64_t cpu=last.ri_user_time-first.ri_user_time+last.ri_system_time-first.ri_system_time;
        printf("seconds,quiet_window,cpu_percent,footprint_start_MiB,footprint_end_MiB,lifetime_peak_footprint_MiB,interrupt_wakeups,package_idle_wakeups,cursor_visible_start,cursor_visible_end\n");
        printf("%.4f,%d,%.5f,%.3f,%.3f,%.3f,%llu,%llu,%d,%d\n",seconds,quiet,100.0*cpu/tick,
            first.ri_phys_footprint/1048576.,last.ri_phys_footprint/1048576.,last.ri_lifetime_max_phys_footprint/1048576.,
            last.ri_interrupt_wkups-first.ri_interrupt_wkups,last.ri_pkg_idle_wkups-first.ri_pkg_idle_wkups,startVisible,endVisible);
    }
}
