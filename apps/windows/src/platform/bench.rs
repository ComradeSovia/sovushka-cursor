//! Repeatable, wall-clock Win32 fixture. A separate producer posts only
//! private messages to our own sink. No SendInput, real cursor motion,
//! screen capture, network traffic or global high-resolution clock change.
use super::*;
use std::io::Write;
use std::path::PathBuf;
use std::thread;
use windows_sys::Win32::System::{ProcessStatus::*, SystemInformation::*};

const SAMPLE: u32 = WM_APP + 90;
const FINISHED: u32 = WM_APP + 91;

#[derive(Clone, Copy, PartialEq)]
enum Scene {
    Sleep,
    Move,
    Click,
    Drag,
}
impl Scene {
    fn name(self) -> &'static str {
        match self {
            Self::Sleep => "sleep",
            Self::Move => "move",
            Self::Click => "click",
            Self::Drag => "drag",
        }
    }
    fn hz(self) -> usize {
        match self {
            Self::Sleep => 0,
            Self::Click => 24,
            _ => 1000,
        }
    }
    fn event(self, i: usize, time: f64, count: usize) -> Event {
        if self == Self::Click {
            return Event {
                time,
                kind: if i.is_multiple_of(2) { 1 } else { 2 },
                point: [720, 460],
            };
        }
        let phase = i as f64 * 0.003;
        Event {
            time,
            kind: if self == Self::Drag && i == 0 {
                1
            } else if self == Self::Drag && i + 1 == count {
                2
            } else {
                0
            },
            point: [
                720 + (275. * phase.sin()) as i32,
                460 + (165. * (1.38 * phase).sin()) as i32,
            ],
        }
    }
}

fn cpu(thread: bool) -> Result<u64, String> {
    let [mut start, mut end, mut kernel, mut user] = [FILETIME::default(); 4];
    // SAFETY: pseudo handles are borrowed. Times are four stack outputs.
    let ok = unsafe {
        if thread {
            GetThreadTimes(
                GetCurrentThread(),
                &mut start,
                &mut end,
                &mut kernel,
                &mut user,
            )
        } else {
            GetProcessTimes(
                GetCurrentProcess(),
                &mut start,
                &mut end,
                &mut kernel,
                &mut user,
            )
        }
    };
    if ok == 0 {
        return Err(failed("CPU times"));
    }
    let raw = |t: FILETIME| ((t.dwHighDateTime as u64) << 32) | t.dwLowDateTime as u64;
    Ok(raw(kernel) + raw(user))
}
fn private() -> Result<usize, String> {
    let len = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
    let mut counter = PROCESS_MEMORY_COUNTERS_EX {
        cb: len,
        ..Default::default()
    };
    // SAFETY: the documented EX variant uses cb to identify the full buffer.
    if unsafe {
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut counter as *mut PROCESS_MEMORY_COUNTERS_EX).cast(),
            len,
        )
    } == 0
    {
        return Err(failed("Private bytes"));
    }
    // A compatibility layer can return 0 here and an unrelated system-wide
    // figure for PagefileUsage. Keep the primary measurement empty in that case.
    Ok(counter.PrivateUsage)
}
fn source(target: usize, scene: Scene, seconds: usize, epoch: Instant) -> Result<usize, String> {
    let timer = Clock::new()?;
    let count = scene.hz() * seconds;
    // Absolute fixture deadlines prevent host scheduler delay from changing
    // the number or order of generated events. Late samples can arrive in a burst.
    for index in 0..=count {
        let at = if index == count {
            seconds as f64
        } else {
            index as f64 / scene.hz() as f64
        };
        let wait = at - epoch.elapsed().as_secs_f64();
        // SAFETY: a private one-shot wait, followed by a message containing
        // scalar values. The sink outlives this thread.
        unsafe {
            if wait > 0. {
                let relative = -((wait * 10_000_000.).ceil() as i64);
                if SetWaitableTimer(timer.timer.0, &relative, 0, None, null(), 0) == 0
                    || WaitForSingleObject(timer.timer.0, INFINITE) != WAIT_OBJECT_0
                {
                    return Err(failed("Benchmark producer timer"));
                }
            }
            if index != count
                && PostMessageW(
                    target as HWND,
                    SAMPLE,
                    index,
                    epoch.elapsed().as_micros() as isize,
                ) == 0
            {
                return Err(failed("Posting fixture sample"));
            }
        }
    }
    Ok(count)
}

#[derive(Default)]
struct Stats {
    paints: u64,
    ticks: u64,
    received: usize,
    submitted: Vec<f64>,
    cost: Vec<f64>,
    queued: Vec<f64>,
    peak: usize,
}
fn percentiles(values: &mut [f64]) -> String {
    if values.is_empty() {
        return ",,".into();
    }
    values.sort_unstable_by(f64::total_cmp);
    let at = |q: usize| values[(q * values.len()).div_ceil(100) - 1];
    format!("{:.4},{:.4},{:.4}", at(50), at(95), at(99))
}
struct Fixture {
    window: OwnedWindow,
    desktop: Desktop,
    stage: Stage,
    options: Options,
    display: Display,
}
impl Fixture {
    fn collect(&mut self, scene: Scene, seconds: usize) -> Result<String, String> {
        let capacity = seconds * 600 + 512;
        let mut stats = Stats {
            submitted: Vec::with_capacity(capacity),
            cost: Vec::with_capacity(capacity),
            queued: Vec::with_capacity(capacity),
            ..Default::default()
        };
        let mut c = Controller::new(
            self.options,
            self.display,
            [720, 460],
            if scene == Scene::Sleep { -27. } else { -0.05 },
        );
        self.stage.invalidate();
        let initial = c.tick(-0.02);
        self.desktop.present(&self.stage.draw(&initial))?;
        if scene == Scene::Sleep && c.deadline().is_some() {
            return Err("Sleep was not settled".into());
        }
        let mut msg = MSG::default();
        // Drain creation and placement notifications before measurement.
        while unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } != 0 {
            unsafe {
                DispatchMessageW(&msg);
            }
        }
        self.desktop.counts = surface::Counts::default();
        let mut clock = Clock::new()?;
        stats.peak = private()?;
        let worker = cpu(true)?;
        let process = cpu(false)?;
        let target = self.window.0 as usize;
        let epoch = clock.epoch;
        let producer = thread::spawn(move || {
            let result = source(target, scene, seconds, epoch);
            // SAFETY: the sink is owned by the receiving thread.
            unsafe {
                PostMessageW(target as HWND, FINISHED, 0, 0);
            }
            result
        });
        let mut finished = false;
        let mut posted = None;
        while !finished {
            for _ in 0..256 {
                // SAFETY: messages are dequeued and dispatched on the owner thread.
                if unsafe { PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                    break;
                }
                match msg.message {
                    SAMPLE => {
                        if stats.received != msg.wParam {
                            return Err("Out-of-order fixture".into());
                        }
                        let t = clock.now();
                        c.event(
                            scene.event(msg.wParam, t, scene.hz() * seconds),
                            self.display,
                        );
                        posted = Some(msg.lParam as f64 * 1e-6);
                        stats.received += 1;
                    }
                    FINISHED => {
                        finished = true;
                        break;
                    }
                    _ => unsafe {
                        DispatchMessageW(&msg);
                    },
                }
            }
            let now = clock.now();
            if c.deadline().is_some_and(|t| t <= now) || (finished && posted.is_some()) {
                let tick = c.tick(now);
                let frame = self.stage.draw(&tick);
                self.desktop.present(&frame)?;
                let end = clock.now();
                stats.ticks += 1;
                stats.paints += u64::from(frame.paints);
                stats.cost.push((end - now) * 1000.);
                if let Some(t) = tick.latest {
                    stats.submitted.push((end - t) * 1000.);
                    if let Some(t) = posted.take() {
                        stats.queued.push((end - t) * 1000.);
                    }
                }
                if stats.ticks.is_multiple_of(16) {
                    stats.peak = stats.peak.max(private()?);
                }
            }
            if !finished {
                clock.wait(c.deadline())?;
            }
        }
        let sent = producer.join().map_err(|_| "Producer failed")??;
        let wall = clock.now();
        let cpu_percent = |units: u64| units as f64 / 100000. / wall;
        let worker = cpu_percent(cpu(true)?.saturating_sub(worker));
        let process = cpu_percent(cpu(false)?.saturating_sub(process));
        stats.peak = stats.peak.max(private()?);
        if sent != stats.received {
            return Err("Incorrect event count".into());
        }
        let expected = match scene {
            Scene::Drag => 2,
            Scene::Click => sent,
            _ => 0,
        };
        if c.edges != expected as u64 {
            return Err("A button edge was skipped".into());
        }
        if scene == Scene::Sleep && (stats.ticks != 0 || clock.timed != 0) {
            return Err("Sleeping renderer woke up".into());
        }
        let count = self.desktop.counts;
        let mib = if stats.peak == 0 {
            String::new()
        } else {
            format!("{:.3}", stats.peak as f64 / 1048576.)
        };
        let submitted = percentiles(&mut stats.submitted);
        let queued = percentiles(&mut stats.queued);
        let cost = percentiles(&mut stats.cost);
        Ok(format!("{},{wall:.4},{},{sent},{},{},{},{worker:.4},{process:.4},{mib},{},{},{},{},{},{},{},{submitted},{queued},{cost}",
            scene.name(),scene.hz(),stats.received,c.edges,c.coalesced,
            stats.ticks,stats.paints,count.uploads,count.positions,clock.wakes,clock.timed,stats.submitted.len()))
    }
}

pub(super) fn run(output: PathBuf) -> Result<(), String> {
    let seconds = std::env::args()
        .nth(3)
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(60)
        .clamp(1, 600);
    let options = Options {
        baked: std::env::args().any(|a| a == "baked"),
        ball: std::env::args().any(|a| a == "ball"),
        ..Options::default()
    };
    let mut file = std::fs::File::create(output).map_err(|e| e.to_string())?;
    let start = Instant::now();
    let window = host()?;
    let mut display = Monitors::new(window.0).at([0, 0]);
    let left = unsafe { GetSystemMetrics(SM_XVIRTUALSCREEN) } - 6000;
    let mut desktop = Desktop::new([left, 0])?;
    let mut stage = Stage::new(options.baked);
    display.bounds = [0, 0, 1920, 1080];
    let mut c = Controller::new(options, display, [720, 460], 0.);
    desktop.present(&stage.draw(&c.tick(0.)))?;
    let init = start.elapsed().as_secs_f64() * 1000.;
    let mut v = OSVERSIONINFOW {
        dwOSVersionInfoSize: size_of::<OSVERSIONINFOW>() as u32,
        ..Default::default()
    };
    unsafe {
        GetVersionExW(&mut v);
    }
    let cpu = std::env::var("PROCESSOR_IDENTIFIER")
        .unwrap_or_else(|_| "unknown".into())
        .replace([',', '\n', '\r'], " ");
    let mut fixture = Fixture {
        window,
        desktop,
        stage,
        options,
        display,
    };
    writeln!(file,"source,reported_build,cpu,mode,height,ball,dpi,hz,init_to_first_submit_ms,scene,wall_s,input_hz,sent,received,edges,coalesced,main_thread_cpu_pct,process_cpu_pct,sampled_peak_private_mib,frames,layer_paints,uploads,position_only,wait_returns,animation_timer_returns,samples,input_p50_ms,input_p95_ms,input_p99_ms,post_p50_ms,post_p95_ms,post_p99_ms,work_p50_ms,work_p95_ms,work_p99_ms").map_err(|e|e.to_string())?;
    for scene in [Scene::Sleep, Scene::Move, Scene::Click, Scene::Drag] {
        let row = fixture.collect(scene, seconds)?;
        writeln!(
            file,
            "synthetic-offscreen,{},{cpu},{},{},{},{},{},{init:.3},{row}",
            v.dwBuildNumber,
            if options.baked { "baked" } else { "mesh" },
            options.height,
            options.ball,
            display.dpi,
            display.hz
        )
        .map_err(|e| e.to_string())?;
        file.flush().map_err(|e| e.to_string())?;
    }
    Ok(())
}
