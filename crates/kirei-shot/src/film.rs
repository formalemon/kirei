//! Rolling film: the screen, or a part of it, recorded into an MP4.
//!
//! The camera ([`crate::copy`]) takes a frame each time the screen changes;
//! a steady clock hands the newest to ffmpeg at the chosen rate, so a still
//! screen costs ffmpeg nothing new and a busy one is never ahead of time.
//! Over the screen, the viewfinder: the seconds counted down, stamped one
//! after another, then the region's corners marked just outside it (never
//! inside, where they would be filmed). The bar says how long it has run,
//! from a small file in the state directory, and stops it when clicked.

use std::{
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

use kirei_core::{Context, Easing, Transition, ipc, style::type_scale};
use kirei_ui::{Align, App, Canvas, Cx, Event, Paint, Proxy, Rect, SurfaceSpec, Text};

use crate::{
    config::ShotConfig,
    copy::{Camera, Shape},
    save,
};

/// The name the recorder listens by, and holds its lock as.
pub const NAME: &str = "kirei-shot-film";

/// What to record.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The screen, by name.
    pub output: Option<String>,
    /// x, y, width, height on it, in logical pixels; `None` for all of it.
    pub region: Option<[i32; 4]>,
    /// The sound the machine plays, too.
    pub sound: bool,
}

impl Plan {
    /// As arguments to `kirei-shot roll`.
    pub fn args(&self) -> Vec<String> {
        let mut args = vec!["roll".to_owned()];
        if let Some(output) = &self.output {
            args.extend(["--output".to_owned(), output.clone()]);
        }
        if let Some([x, y, w, h]) = self.region {
            args.extend(["--region".to_owned(), format!("{x},{y},{w},{h}")]);
        }
        if self.sound {
            args.push("--sound".to_owned());
        }
        args
    }
}

/// `X,Y,W,H` as a region.
pub fn parse_region(text: &str) -> Option<[i32; 4]> {
    let numbers: Vec<i32> = text.split(',').map(|n| n.trim().parse().ok()).collect::<Option<_>>()?;
    match numbers[..] {
        [x, y, w, h] if w > 0 && h > 0 => Some([x, y, w, h]),
        _ => None,
    }
}

/// ffmpeg's arguments for frames of `shape` at `fps`, into `path`.
pub fn ffmpeg_args(shape: Shape, fps: u32, quality: u32, sound: Option<&Path>, path: &Path) -> Vec<String> {
    let mut args: Vec<String> = [
        "-hide_banner", "-loglevel", "error", "-nostdin", "-y",
        "-f", "rawvideo",
        "-pixel_format", shape.ffmpeg_format(),
    ]
    .map(str::to_owned)
    .to_vec();
    args.extend([
        "-video_size".to_owned(),
        format!("{}x{}", shape.width, shape.height),
        "-framerate".to_owned(),
        fps.to_string(),
        "-i".to_owned(),
        "pipe:0".to_owned(),
    ]);
    if let Some(sound) = sound {
        // What the machine plays, as it comes through (see `carry_sound`).
        args.extend(["-f", "s16le", "-ar", "48000", "-ac", "2", "-i"].map(str::to_owned));
        args.push(sound.display().to_string());
    }
    // H.264 wants even sides; the screen's colours are BT.709's.
    let mut filters = Vec::new();
    if shape.flipped {
        filters.push("vflip".to_owned());
    }
    filters.push("crop=trunc(iw/2)*2:trunc(ih/2)*2:0:0".to_owned());
    filters.push("scale=out_color_matrix=bt709:out_range=tv".to_owned());
    filters.push("format=yuv420p".to_owned());
    filters.push("setparams=color_primaries=bt709:color_trc=bt709:colorspace=bt709:range=tv".to_owned());
    args.extend(["-vf".to_owned(), filters.join(",")]);
    args.extend(
        [
            "-c:v", "libx264", "-preset", "veryfast", "-crf",
        ]
        .map(str::to_owned),
    );
    args.push(quality.clamp(0, 51).to_string());
    args.extend(
        [
            "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709", "-color_range", "tv",
        ]
        .map(str::to_owned),
    );
    if sound.is_some() {
        args.extend(["-c:a", "aac", "-b:a", "192k"].map(str::to_owned));
    }
    args.extend(["-movflags".to_owned(), "+faststart".to_owned()]);
    args.push(path.display().to_string());
    args
}

/// What a finished recording comes to.
#[derive(Debug)]
pub struct Reel {
    pub path: PathBuf,
    pub length: Duration,
    /// The last frame, small: width, height, R, G, B, A.
    pub poster: Option<(u32, u32, Vec<u8>)>,
}

/// The sound's format on its way to ffmpeg: 48 kHz, two channels, 16 bits.
const RATE: u32 = 48_000;
const BYTES_PER_SECOND: u64 = RATE as u64 * 4;

/// Record `plan` into `path` until `stop` is set, then finish the file.
/// The sound the machine plays goes with it, silenced while `muted`.
/// `started` is told once the first frame is on its way, and whether the
/// film has a sound track at all.
pub fn record(
    plan: &Plan,
    config: &ShotConfig,
    path: &Path,
    stop: &Arc<AtomicBool>,
    muted: &Arc<AtomicBool>,
    started: impl FnOnce(bool),
) -> Result<Reel, String> {
    let mut camera = Camera::open(plan.output.as_deref(), plan.region, true)?;
    let mut first = Vec::new();
    let shape = camera.next(&mut first)?;
    if let Some(dir) = path.parent() {
        fs::create_dir_all(dir).map_err(|err| format!("cannot make {}: {err}", dir.display()))?;
    }
    let fps = config.fps();
    let log = ipc::socket("kirei-shot-ffmpeg").map(|sock| sock.with_extension("log"));
    let errors = log
        .as_ref()
        .and_then(|log| fs::File::create(log).ok())
        .map_or_else(Stdio::null, Stdio::from);
    // The sound comes through a pipe of its own, by name, from a thread
    // that can silence it at any moment.
    let fifo = sound_pipe();
    let mut ffmpeg = Command::new("ffmpeg")
        .args(ffmpeg_args(shape, fps, config.quality, fifo.as_deref(), path))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(errors)
        .spawn()
        .map_err(|err| match err.kind() {
            io::ErrorKind::NotFound => "ffmpeg is not installed (pacman -S ffmpeg)".to_owned(),
            _ => format!("cannot start ffmpeg: {err}"),
        })?;
    let Some(mut input) = ffmpeg.stdin.take() else {
        return Err("ffmpeg took no input".to_owned());
    };
    let began = Arc::new(OnceLock::new());
    let sound = fifo.as_ref().and_then(|fifo| {
        let (fifo, began) = (fifo.clone(), Arc::clone(&began));
        let (stop, muted) = (Arc::clone(stop), Arc::clone(muted));
        thread::Builder::new()
            .name("kirei-shot-sound".to_owned())
            .spawn(move || carry_sound(&fifo, &began, &stop, &muted))
            .ok()
    });

    // The newest frame, which the camera keeps swapping in.
    let newest = Arc::new(Mutex::new(first));
    {
        let newest = Arc::clone(&newest);
        let stop = Arc::clone(stop);
        // Waiting for the screen to change, it may never come back: it is
        // let go of when the program ends.
        let _ = thread::Builder::new().name("kirei-shot-camera".to_owned()).spawn(move || {
            let mut next = Vec::with_capacity(shape.bytes());
            while !stop.load(Ordering::Relaxed) {
                match camera.next(&mut next) {
                    Ok(now) if now == shape => {
                        if let Ok(mut newest) = newest.lock() {
                            std::mem::swap(&mut *newest, &mut next);
                        }
                    }
                    // The screen changed size, or went: the film ends.
                    _ => {
                        stop.store(true, Ordering::Relaxed);
                        return;
                    }
                }
            }
        });
    }

    started(sound.is_some());
    let start = Instant::now();
    let _ = began.set(start);
    let tick = Duration::from_secs_f64(1.0 / f64::from(fps));
    let mut written: u64 = 0;
    let mut failure = None;
    while !stop.load(Ordering::Relaxed) {
        // Every frame due by now, the newest each time: a screen at rest,
        // or a moment's hold-up, still comes out in its own time.
        let due = (start.elapsed().as_secs_f64() * f64::from(fps)) as u64 + 1;
        while written < due {
            let sent = newest.lock().map_err(|_| io::Error::other("camera")).and_then(|frame| input.write_all(&frame));
            if let Err(err) = sent {
                failure = Some(format!("ffmpeg stopped taking frames: {err}"));
                break;
            }
            written += 1;
        }
        if failure.is_some() {
            break;
        }
        let next = start + tick.mul_f64(written as f64);
        thread::sleep(next.saturating_duration_since(Instant::now()).min(tick));
    }
    stop.store(true, Ordering::Relaxed);
    let length = Duration::from_secs_f64(written as f64 / f64::from(fps));
    let poster = newest.lock().ok().map(|frame| poster(&frame, shape, 360));
    // No more frames, and the sound's pipe closed behind them: ffmpeg
    // writes the end of its file.
    drop(input);
    if let Some(sound) = sound {
        let _ = sound.join();
    }
    let finished = finish(&mut ffmpeg);
    if let Some(fifo) = fifo {
        let _ = fs::remove_file(fifo);
    }
    finished?;
    if let Some(failure) = failure {
        return Err(failure);
    }
    Ok(Reel {
        path: path.to_owned(),
        length,
        poster,
    })
}

/// A named pipe for the sound, in the runtime directory; `None` where one
/// can't be made, and the film is silent.
fn sound_pipe() -> Option<PathBuf> {
    let path = ipc::socket("kirei-shot-sound")?.with_extension("pipe");
    let _ = fs::remove_file(&path);
    rustix::fs::mknodat(rustix::fs::CWD, &path, rustix::fs::FileType::Fifo, rustix::fs::Mode::from_raw_mode(0o600), 0)
        .ok()
        .map(|()| path)
}

/// Carry the sound the machine plays (its default output's monitor, read
/// by an ffmpeg of its own) into `fifo` until `stop`: silence in its
/// place while `muted`, and silence too if it can't be heard at all.
/// The sound is set against the film's clock: what was played when the
/// first frame was taken comes at its start.
fn carry_sound(fifo: &Path, began: &OnceLock<Instant>, stop: &AtomicBool, muted: &AtomicBool) {
    // Waits until ffmpeg opens its end.
    let Ok(mut out) = fs::OpenOptions::new().write(true).open(fifo) else {
        return;
    };
    let mut listener = Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-nostdin", "-f", "pulse", "-fragment_size", "3840", "-i", "@DEFAULT_MONITOR@"])
        .args(["-f", "s16le", "-ac", "2", "-ar", &RATE.to_string(), "-"])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok();
    let mut heard = listener.as_mut().and_then(|listener| listener.stdout.take());
    let mut chunk = vec![0u8; 3840];
    let mut sent: u64 = 0;
    // Bytes of sound the film's clock has reached, on whole samples.
    let due = || {
        let since = began.get().map_or(Duration::ZERO, Instant::elapsed);
        (since.as_secs_f64() * BYTES_PER_SECOND as f64) as u64 / 4 * 4
    };
    while !stop.load(Ordering::Relaxed) {
        let read = heard.as_mut().map(|heard| io::Read::read(heard, &mut chunk));
        let result = match read {
            Some(Ok(n)) if n > 0 => {
                // The first sound: silence before it, back to the first frame.
                if sent == 0 {
                    let lead = due();
                    let gap = vec![0u8; lead as usize];
                    if out.write_all(&gap).is_err() {
                        break;
                    }
                    sent += lead;
                }
                if muted.load(Ordering::Relaxed) {
                    chunk[..n].fill(0);
                }
                sent += n as u64;
                out.write_all(&chunk[..n])
            }
            // Nothing to hear: silence, in time with the film.
            _ => {
                heard = None;
                thread::sleep(Duration::from_millis(20));
                let gap = due().saturating_sub(sent);
                sent += gap;
                out.write_all(&vec![0u8; gap as usize])
            }
        };
        if result.is_err() {
            break;
        }
    }
    if let Some(mut listener) = listener {
        let _ = listener.kill();
        let _ = listener.wait();
    }
}

/// Wait for ffmpeg to write the end of its file.
fn finish(ffmpeg: &mut Child) -> Result<(), String> {
    let give_up = Instant::now() + Duration::from_secs(20);
    loop {
        match ffmpeg.try_wait() {
            Ok(Some(status)) if status.success() => return Ok(()),
            Ok(Some(status)) => return Err(format!("ffmpeg failed ({status})")),
            Ok(None) if Instant::now() > give_up => {
                let _ = ffmpeg.kill();
                return Err("ffmpeg would not finish".to_owned());
            }
            Ok(None) => thread::sleep(Duration::from_millis(30)),
            Err(err) => return Err(err.to_string()),
        }
    }
}

/// A frame made small, `side` pixels across at most, as R, G, B, A.
pub fn poster(frame: &[u8], shape: Shape, side: u32) -> (u32, u32, Vec<u8>) {
    let (w, h) = (shape.width.max(1), shape.height.max(1));
    let step = (w.max(h)).div_ceil(side).max(1);
    let (pw, ph) = (w / step, h / step);
    let mut rgba = Vec::with_capacity((pw * ph * 4) as usize);
    for y in 0..ph {
        let sy = if shape.flipped { h - 1 - y * step } else { y * step };
        for x in 0..pw {
            let at = ((sy * w + x * step) * 4) as usize;
            let Some(p) = frame.get(at..at + 4) else {
                rgba.extend_from_slice(&[0, 0, 0, 255]);
                continue;
            };
            if shape.blue_first {
                rgba.extend_from_slice(&[p[2], p[1], p[0], 255]);
            } else {
                rgba.extend_from_slice(&[p[0], p[1], p[2], 255]);
            }
        }
    }
    (pw, ph, rgba)
}

/// Tell the bar a recording is rolling (or, with `None`, that it isn't),
/// and whether its sound is silenced (`None`: it takes no sound).
fn tell_bar(paths: &kirei_core::Paths, path: Option<&Path>, muted: Option<bool>) {
    match path {
        Some(path) => {
            let film = kirei_core::film::Film {
                since: kirei_core::awake::unix_now(),
                path: path.to_owned(),
                muted,
            };
            let _ = film.write(paths);
        }
        None => kirei_core::film::Film::clear(paths),
    }
}

/// Silence the sound, or bring it back, and tell the bar so; whether it
/// is silenced now.
fn toggle_mute(paths: &kirei_core::Paths, muted: &AtomicBool) -> bool {
    let now = !muted.fetch_xor(true, Ordering::Relaxed);
    if let Some(film) = kirei_core::film::Film::read(paths)
        && film.muted.is_some()
    {
        let _ = kirei_core::film::Film { muted: Some(now), ..film }.write(paths);
    }
    now
}

/// A length as a clock reads it: `0:42`, `12:05`, `1:02:09`.
pub fn clock(seconds: u64) -> String {
    let (h, m, s) = (seconds / 3600, seconds / 60 % 60, seconds % 60);
    if h > 0 { format!("{h}:{m:02}:{s:02}") } else { format!("{m}:{s:02}") }
}

/// Say the film is in, or what went wrong.
fn announce(result: &Result<Reel, String>) {
    match result {
        Ok(reel) => {
            let open = format!("kirei:open:{}", reel.path.display());
            let show = format!("kirei:show:{}", reel.path.display());
            let body = format!("{} · {}", clock(reel.length.as_secs()), save::pretty(&reel.path));
            let actions = [(open.as_str(), "Open"), (show.as_str(), "Show in Files")];
            let note = kirei_sys::notify::Note {
                image: reel.poster.as_ref().map(|(w, h, rgba)| (*w, *h, rgba.as_slice())),
                actions: &actions,
                ..kirei_sys::notify::Note::new(save::APP, "Recording saved", &body)
            };
            let _ = kirei_sys::notify::show(&note);
        }
        Err(err) => {
            let _ = kirei_sys::notify::send(save::APP, "The recording stopped", err);
        }
    }
}

/// `kirei-shot roll`: count down, record until told to stop, and say
/// where it went.
pub fn roll(plan: Plan) -> Result<(), String> {
    let _only = match ipc::only(NAME) {
        ipc::Only::Mine(guard) => guard,
        ipc::Only::Taken => return Err("a recording is already rolling".to_owned()),
    };
    let mut ctx = Context::load();
    let config: ShotConfig = ctx.section("shot");
    ctx.report_warnings("kirei-shot");
    let path = save::name_for(&config.videos_dir(), "Recording", "mp4");
    let appearance = ctx.config.appearance.clone();
    let state_dir = ctx.paths.clone();
    let finder = Viewfinder::new(ctx, config.clone(), plan.clone(), path.clone());
    let outcome = Arc::clone(&finder.outcome);
    let ran = kirei_ui::run(finder, &appearance);
    tell_bar(&state_dir, None, None);
    let result = outcome.lock().ok().and_then(|mut outcome| outcome.take());
    let result = match (ran, result) {
        (_, Some(result)) => result,
        // No viewfinder to be had: record without one.
        (Err(err), None) => {
            eprintln!("kirei-shot: no viewfinder ({err}); recording without one");
            let stop = Arc::new(AtomicBool::new(false));
            let muted = Arc::new(AtomicBool::new(!plan.sound));
            let (heard, hush, paths) = (Arc::clone(&stop), Arc::clone(&muted), state_dir.clone());
            let _ = ipc::listen(NAME, move |word| {
                match word {
                    "stop" => heard.store(true, Ordering::Relaxed),
                    "mute" => {
                        toggle_mute(&paths, &hush);
                    }
                    _ => {}
                }
                true
            });
            let result = record(&plan, &config, &path, &stop, &muted, |sound| {
                tell_bar(&state_dir, Some(&path), sound.then(|| muted.load(Ordering::Relaxed)));
            });
            tell_bar(&state_dir, None, None);
            result
        }
        (Ok(()), None) => Err("the recording never started".to_owned()),
    };
    announce(&result);
    result.map(drop)
}

/// `kirei-shot mute`: silence the recording's sound, or bring it back.
pub fn mute() -> bool {
    ipc::tell(NAME, "mute")
}

/// `kirei-shot stop`: stop the recording, if one is rolling.
pub fn stop() -> bool {
    ipc::tell(NAME, "stop")
}

/// Whether a recording is rolling.
pub fn is_rolling() -> bool {
    ipc::is_listening(NAME)
}

#[derive(Debug)]
pub enum Message {
    Stop,
    /// The first frame is on its way to ffmpeg, with sound or without.
    Rolling { sound: bool },
    /// The sound was silenced, or brought back.
    Muted,
    /// The film is finished (or failed).
    Done,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Phase {
    /// Counting down from `seconds`, since then.
    Counting { since: Instant, seconds: u32 },
    /// The count is over and the last number gone: a breath for the
    /// screen to show it gone before the first frame is taken.
    Clearing,
    Rolling { since: Instant },
    /// Told to stop: ffmpeg is finishing the file.
    Finishing { since: Instant },
}

/// The countdown and the region's corners, over the screen and taking no
/// input.
struct Viewfinder {
    ctx: Context,
    config: ShotConfig,
    plan: Plan,
    path: PathBuf,
    phase: Phase,
    stop: Arc<AtomicBool>,
    /// The sound is silenced, for now.
    muted: Arc<AtomicBool>,
    /// The film takes sound at all.
    sound: bool,
    outcome: Arc<Mutex<Option<Result<Reel, String>>>>,
    proxy: Option<Proxy<Message>>,
    /// The region is the whole screen, as the last frame found.
    whole: bool,
}

/// How long each number of the countdown stays.
const SECOND: Duration = Duration::from_secs(1);

impl Viewfinder {
    fn new(ctx: Context, config: ShotConfig, plan: Plan, path: PathBuf) -> Self {
        let seconds = if ctx.motion.is_enabled() || config.countdown > 0 { config.countdown } else { 0 };
        let muted = Arc::new(AtomicBool::new(!plan.sound));
        Self {
            ctx,
            config,
            plan,
            path,
            phase: Phase::Counting { since: Instant::now(), seconds },
            stop: Arc::new(AtomicBool::new(false)),
            muted,
            sound: false,
            outcome: Arc::new(Mutex::new(None)),
            proxy: None,
            whole: false,
        }
    }

    /// The region on this surface, if it is less than the whole screen.
    fn region(&self, bounds: Rect) -> Option<Rect> {
        let [x, y, w, h] = self.plan.region?;
        let rect = Rect::new(x as f32, y as f32, w as f32, h as f32);
        let whole = rect.x <= bounds.x && rect.y <= bounds.y && rect.right() >= bounds.right() && rect.bottom() >= bounds.bottom();
        (!whole).then_some(rect)
    }

    fn start_recording(&mut self) {
        let (plan, config, path) = (self.plan.clone(), self.config.clone(), self.path.clone());
        let (stop, outcome) = (Arc::clone(&self.stop), Arc::clone(&self.outcome));
        let muted = Arc::clone(&self.muted);
        let state_dir = self.ctx.paths.clone();
        let Some(proxy) = self.proxy.clone() else {
            return;
        };
        let _ = thread::Builder::new().name("kirei-shot-film".to_owned()).spawn(move || {
            let rolling = proxy.clone();
            let result = record(&plan, &config, &path, &stop, &muted, |sound| {
                tell_bar(&state_dir, Some(&path), sound.then(|| muted.load(Ordering::Relaxed)));
                rolling.send(Message::Rolling { sound });
            });
            if let Ok(mut outcome) = outcome.lock() {
                *outcome = Some(result);
            }
            proxy.send(Message::Done);
        });
    }
}

impl App for Viewfinder {
    type Message = Message;

    fn surface(&self) -> SurfaceSpec {
        SurfaceSpec {
            keyboard: kirei_ui::Keyboard::None,
            exclusive_zone: -1,
            output: self.plan.output.clone(),
            ..SurfaceSpec::new("kirei-shot-viewfinder", kirei_ui::Layer::Overlay, kirei_ui::Anchor::FILL)
        }
    }

    fn start(&mut self, proxy: Proxy<Message>, cx: &mut Cx<'_>) {
        // Seen, never touched: clicks go through to what is filmed.
        cx.set_input_region(Some(Rect::new(0.0, 0.0, 0.0, 0.0)));
        let heard = proxy.clone();
        let hush = Arc::clone(&self.muted);
        let paths = self.ctx.paths.clone();
        if let Err(err) = ipc::listen(NAME, move |word| {
            match word {
                "stop" => {
                    heard.send(Message::Stop);
                }
                "mute" => {
                    toggle_mute(&paths, &hush);
                    heard.send(Message::Muted);
                }
                _ => {}
            }
            true
        }) {
            eprintln!("kirei-shot: cannot listen for stop: {err}");
        }
        self.proxy = Some(proxy);
        match self.phase {
            Phase::Counting { seconds: 0, .. } => {
                self.phase = Phase::Clearing;
                cx.wake_in(Duration::from_millis(1));
            }
            Phase::Counting { seconds, .. } => {
                self.phase = Phase::Counting { since: Instant::now(), seconds };
                cx.wake_in(SECOND * seconds);
            }
            _ => {}
        }
        cx.redraw();
    }

    fn event(&mut self, event: Event<Message>, cx: &mut Cx<'_>) {
        match event {
            Event::Message(Message::Stop) => {
                self.stop.store(true, Ordering::Relaxed);
                match self.phase {
                    // Stopped before it started: nothing to keep.
                    Phase::Counting { .. } | Phase::Clearing => {
                        if let Ok(mut outcome) = self.outcome.lock() {
                            *outcome = Some(Err("stopped before it started".to_owned()));
                        }
                        cx.exit();
                    }
                    Phase::Rolling { since } => {
                        self.phase = Phase::Finishing { since };
                        cx.redraw();
                    }
                    Phase::Finishing { .. } => {}
                }
            }
            Event::Message(Message::Muted) => cx.redraw(),
            Event::Message(Message::Rolling { sound }) => {
                self.sound = sound;
                if let Phase::Rolling { .. } = self.phase {
                    self.phase = Phase::Rolling { since: Instant::now() };
                }
                cx.redraw();
            }
            Event::Message(Message::Done) => cx.exit(),
            Event::Wake => match self.phase {
                Phase::Counting { since, seconds } if since.elapsed() >= SECOND * seconds => {
                    self.phase = Phase::Clearing;
                    cx.redraw();
                    // A frame or two for the last number to leave the screen.
                    cx.wake_in(Duration::from_millis(80));
                }
                Phase::Clearing => {
                    self.start_recording();
                    self.phase = Phase::Rolling { since: Instant::now() };
                    // The whole screen: nothing to mark that wouldn't be
                    // filmed, so nothing shown at all.
                    if self.plan.region.is_none() || self.whole {
                        cx.set_visible(false);
                    }
                    cx.redraw();
                }
                _ => cx.redraw(),
            },
            _ => {}
        }
    }

    fn draw(&mut self, canvas: &mut Canvas<'_>, now: Instant) -> Paint {
        let bounds = canvas.bounds();
        let colors = self.ctx.theme.colors.clone();
        let region = self.region(bounds);
        self.whole = region.is_none();
        match self.phase {
            Phase::Counting { since, seconds } => {
                let elapsed = now.saturating_duration_since(since);
                let n = seconds.saturating_sub((elapsed.as_secs_f32()) as u32);
                let into = elapsed.as_secs_f32().fract();
                let area = region.unwrap_or(bounds);
                if let Some(region) = region {
                    corners(canvas, region, self.ctx.accent());
                }
                count(canvas, &self.ctx, area, n, into);
                Paint::Animating
            }
            Phase::Clearing => {
                if let Some(region) = region {
                    corners(canvas, region, self.ctx.accent());
                }
                Paint::Idle
            }
            Phase::Rolling { since } | Phase::Finishing { since } => {
                let Some(region) = region else {
                    return Paint::Idle;
                };
                let lit = matches!(self.phase, Phase::Rolling { .. });
                corners(canvas, region, if lit { colors.love } else { colors.subtle });
                let run = now.saturating_duration_since(since);
                let muted = self.sound.then(|| self.muted.load(Ordering::Relaxed));
                tag(canvas, &self.ctx, region, bounds, &clock(run.as_secs()), lit, run, muted == Some(true));
                // The dot blinks with the seconds; drawn again as they turn.
                Paint::After(Duration::from_millis(u64::from(500 - run.subsec_millis() % 500)))
            }
        }
    }
}


/// The region's corners, marked just outside it: an L at each, inked.
fn corners(canvas: &mut Canvas<'_>, region: Rect, color: kirei_core::Rgba) {
    let ink = kirei_core::look::ink();
    let (gap, long, thick) = (5.0f32, 22.0f32, 4.0f32);
    let outer = region.inset(-(gap + thick));
    let long = long.min(outer.w / 2.0).min(outer.h / 2.0);
    for (x, y, dx, dy) in [
        (outer.x, outer.y, 1.0, 1.0),
        (outer.right(), outer.y, -1.0, 1.0),
        (outer.x, outer.bottom(), 1.0, -1.0),
        (outer.right(), outer.bottom(), -1.0, -1.0),
    ] {
        let across = Rect::new(if dx > 0.0 { x } else { x - long }, if dy > 0.0 { y } else { y - thick }, long, thick);
        let down = Rect::new(if dx > 0.0 { x } else { x - thick }, if dy > 0.0 { y } else { y - long }, thick, long);
        for bar in [across, down] {
            canvas.fill(bar.inset(-1.5), 0.0, ink);
        }
        for bar in [across, down] {
            canvas.fill(bar, 0.0, color);
        }
    }
}

/// The countdown's number `n`, `into` (`0..1`) its second: stamped down
/// onto its shadow from up and to the left, then lifted off as the next
/// comes.
fn count(canvas: &mut Canvas<'_>, ctx: &Context, area: Rect, n: u32, into: f32) {
    if n == 0 {
        return;
    }
    let colors = &ctx.theme.colors;
    let side = 132.0f32.min(area.w * 0.6).min(area.h * 0.6).max(40.0);
    let rest = area.centered(side, side);
    let land = ctx.motion.apply(Transition::new(220, Easing::OutCubic)).duration.as_secs_f32();
    let leave = ctx.motion.apply(Transition::new(150, Easing::InCubic)).duration.as_secs_f32();
    let (offset, opacity) = if land > 0.0 && into < land {
        let t = Easing::OutCubic.apply(into / land);
        (16.0 * (1.0 - t), t.min(1.0))
    } else if leave > 0.0 && into > 1.0 - leave {
        let t = Easing::InCubic.apply((into - (1.0 - leave)) / leave);
        (-10.0 * t, 1.0 - t)
    } else {
        (0.0, 1.0)
    };
    let card = rest.translate(-offset, -offset);
    canvas.with_opacity(opacity, |canvas| {
        // The shadow stays where the card will land.
        canvas.fill(rest.translate(6.0, 6.0), 0.0, ctx.accent());
        canvas.fill(card, 0.0, colors.surface);
        canvas.ink(card, 0.0);
        let digits = n.to_string();
        let text = Text::new(&digits, side * 0.62, colors.text).bold().tabular();
        canvas.text_in(&text, card, Align::Center);
    });
}

/// The time it has run, on a D-shaped tag above the region's top-left
/// corner (or under its bottom-left, where there is no room above), a
/// dot blinking in it.
/// The recording's tag: a blinking dot, the time it has run, and a
/// silenced speaker while its sound is `muted`.
#[allow(clippy::too_many_arguments)]
fn tag(canvas: &mut Canvas<'_>, ctx: &Context, region: Rect, bounds: Rect, time: &str, lit: bool, run: Duration, muted: bool) {
    let colors = &ctx.theme.colors;
    let size = ctx.config.appearance.font_size * type_scale::SMALL;
    let words = Text::new(time, size, colors.text).bold().tabular();
    let width = canvas.measure(&words).w;
    let (h, pad, dot) = (24.0, 9.0, 8.0);
    let hush = if muted { 6.0 + 14.0 } else { 0.0 };
    let w = pad + dot + 7.0 + width + hush + pad + h / 2.0;
    let above = region.y - 9.0 - 6.0 - h;
    let y = if above >= bounds.y + 4.0 { above } else { (region.bottom() + 9.0 + 6.0).min(bounds.bottom() - h - 4.0) };
    let rect = Rect::new(region.x - 9.0, y, w, h);
    canvas.fill_d(rect.translate(3.0, 3.0), kirei_core::look::cast());
    canvas.fill_d(rect, colors.surface);
    canvas.stroke_d(rect, kirei_core::look::ink());
    let blink = !ctx.motion.is_enabled() || run.subsec_millis() < 500;
    let dot_rect = Rect::new(rect.x + pad, rect.y + (h - dot) / 2.0, dot, dot);
    if lit && blink {
        canvas.fill(dot_rect, 0.0, colors.love);
    } else {
        canvas.fill(dot_rect, 0.0, colors.love.alpha(0.3));
    }
    canvas.text_in(&words, Rect::new(dot_rect.right() + 7.0, rect.y, width + 2.0, h), Align::Start);
    if muted {
        let at = dot_rect.right() + 7.0 + width + 6.0;
        let figure = kirei_core::style::Figure::SpeakerMuted;
        kirei_ui::figure::draw(canvas, figure, (at, rect.y + (h - 14.0) / 2.0), 14.0, kirei_ui::figure::Look::new(colors.subtle));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn regions_and_plans_say_themselves() {
        assert_eq!(parse_region("10,20,300,200"), Some([10, 20, 300, 200]));
        assert_eq!(parse_region("10,20,0,200"), None);
        assert_eq!(parse_region("10,20,30"), None);
        let plan = Plan {
            output: Some("eDP-1".to_owned()),
            region: Some([1, 2, 3, 4]),
            sound: true,
        };
        assert_eq!(plan.args(), ["roll", "--output", "eDP-1", "--region", "1,2,3,4", "--sound"]);
    }

    #[test]
    fn ffmpeg_is_told_the_frames_shape() {
        let shape = Shape { width: 1366, height: 768, blue_first: true, flipped: false };
        let args = ffmpeg_args(shape, 60, 20, None, Path::new("/tmp/a.mp4"));
        let joined = args.join(" ");
        assert!(joined.contains("-pixel_format bgr0 -video_size 1366x768 -framerate 60 -i pipe:0"), "{joined}");
        assert!(!joined.contains("s16le"));
        assert!(joined.ends_with("/tmp/a.mp4"));
        let flipped = Shape { flipped: true, blue_first: false, ..shape };
        let joined = ffmpeg_args(flipped, 30, 20, Some(Path::new("/run/s.pipe")), Path::new("/tmp/a.mp4")).join(" ");
        assert!(joined.contains("rgb0") && joined.contains("vflip") && joined.contains("-i /run/s.pipe"), "{joined}");
    }

    #[test]
    fn lengths_read_as_a_clock() {
        assert_eq!(clock(0), "0:00");
        assert_eq!(clock(42), "0:42");
        assert_eq!(clock(725), "12:05");
        assert_eq!(clock(3729), "1:02:09");
    }

    #[test]
    fn a_poster_is_small_and_the_right_way_up() {
        // 4 × 2, blue first: top row blue, bottom row red.
        let shape = Shape { width: 4, height: 2, blue_first: true, flipped: true };
        let mut frame = Vec::new();
        frame.extend([255u8, 0, 0, 0].repeat(4));
        frame.extend([0u8, 0, 255, 0].repeat(4));
        let (w, h, rgba) = poster(&frame, shape, 2);
        assert_eq!((w, h), (2, 1));
        // Flipped: the bottom row in memory is the top of the picture.
        assert_eq!(&rgba[..4], &[255, 0, 0, 255]);
    }
}
