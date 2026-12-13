//! The screen as it goes on: wlr-screencopy, one frame after another, each
//! but the first waiting for something on the screen to change. A
//! connection of its own, so it can run on a thread of its own.

use smithay_client_toolkit::{
    reexports::{
        client::{
            Connection, Dispatch, EventQueue, QueueHandle, WEnum,
            globals::{GlobalListContents, registry_queue_init},
            protocol::{
                wl_buffer::WlBuffer,
                wl_output::{self, WlOutput},
                wl_registry::WlRegistry,
                wl_shm,
            },
        },
        protocols_wlr::screencopy::v1::client::{
            zwlr_screencopy_frame_v1::{self, ZwlrScreencopyFrameV1},
            zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1,
        },
    },
    shm::{Shm, ShmHandler, raw::RawPool},
};

/// How a frame's pixels are laid out.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shape {
    /// In the screen's own pixels.
    pub width: u32,
    pub height: u32,
    /// Blue first (`B, G, R, x` in memory), as most screens are; otherwise
    /// red first.
    pub blue_first: bool,
    /// The rows come bottom first.
    pub flipped: bool,
}

impl Shape {
    /// ffmpeg's name for the pixels.
    pub fn ffmpeg_format(&self) -> &'static str {
        if self.blue_first { "bgr0" } else { "rgb0" }
    }

    pub fn bytes(&self) -> usize {
        self.width as usize * self.height as usize * 4
    }
}

#[derive(Default)]
struct Frame {
    buffer: Option<(wl_shm::Format, u32, u32, u32)>,
    described: bool,
    flipped: bool,
    ready: bool,
    failed: bool,
}

/// A buffer the compositor copies into, and what it was made for.
type Pool = (RawPool, WlBuffer, (wl_shm::Format, u32, u32, u32));

struct State {
    shm: Shm,
    names: Vec<Option<String>>,
    frame: Frame,
}

/// A camera on one screen, or a part of it.
pub struct Camera {
    queue: EventQueue<State>,
    state: State,
    manager: ZwlrScreencopyManagerV1,
    output: WlOutput,
    /// x, y, width, height, in the screen's logical pixels.
    region: Option<[i32; 4]>,
    cursor: bool,
    pool: Option<Pool>,
    first: bool,
}

impl Camera {
    /// A camera on the screen called `output` (or the first, for none or
    /// one that isn't there), on `region` of it, the pointer shown if
    /// `cursor`.
    pub fn open(output: Option<&str>, region: Option<[i32; 4]>, cursor: bool) -> Result<Self, String> {
        let conn = Connection::connect_to_env().map_err(|err| format!("no Wayland compositor: {err}"))?;
        let (globals, mut queue) = registry_queue_init::<State>(&conn).map_err(|err| err.to_string())?;
        let qh = queue.handle();
        let shm = Shm::bind(&globals, &qh).map_err(|err| format!("no wl_shm: {err}"))?;
        let manager: ZwlrScreencopyManagerV1 = globals
            .bind(&qh, 3..=3, ())
            .map_err(|err| format!("the compositor lacks wlr-screencopy: {err}"))?;
        let outputs: Vec<WlOutput> = globals
            .contents()
            .clone_list()
            .iter()
            .filter(|global| global.interface == "wl_output")
            .enumerate()
            .map(|(i, global)| globals.registry().bind::<WlOutput, _, _>(global.name, global.version.min(4), &qh, i))
            .collect();
        let mut state = State {
            shm,
            names: vec![None; outputs.len()],
            frame: Frame::default(),
        };
        queue.roundtrip(&mut state).map_err(|err| err.to_string())?;
        let index = output
            .and_then(|name| state.names.iter().position(|n| n.as_deref() == Some(name)))
            .unwrap_or(0);
        let output = outputs.get(index).cloned().ok_or("no screen to record")?;
        Ok(Self {
            queue,
            state,
            manager,
            output,
            region,
            cursor,
            pool: None,
            first: true,
        })
    }

    /// The next frame into `out`, packed rows of 4 bytes a pixel: the
    /// screen now, the first time, and after that once it changes.
    pub fn next(&mut self, out: &mut Vec<u8>) -> Result<Shape, String> {
        let qh = self.queue.handle();
        let overlay = i32::from(self.cursor);
        let frame = match self.region {
            Some([x, y, w, h]) => self.manager.capture_output_region(overlay, &self.output, x, y, w, h, &qh, ()),
            None => self.manager.capture_output(overlay, &self.output, &qh, ()),
        };
        self.state.frame = Frame::default();
        let result = self.take(&frame, out);
        frame.destroy();
        result
    }

    fn take(&mut self, frame: &ZwlrScreencopyFrameV1, out: &mut Vec<u8>) -> Result<Shape, String> {
        let qh = self.queue.handle();
        while !self.state.frame.described && !self.state.frame.failed {
            self.dispatch()?;
        }
        let Some(key @ (format, width, height, stride)) = self.state.frame.buffer else {
            return Err("the compositor offers no picture this camera reads".to_owned());
        };
        if self.pool.as_ref().is_none_or(|(_, _, had)| *had != key) {
            if let Some((_, buffer, _)) = self.pool.take() {
                buffer.destroy();
            }
            let mut pool = RawPool::new((stride * height) as usize, &self.state.shm).map_err(|err| err.to_string())?;
            let buffer = pool.create_buffer(0, width as i32, height as i32, stride as i32, format, (), &qh);
            self.pool = Some((pool, buffer, key));
        }
        let Some((pool, buffer, _)) = self.pool.as_mut() else {
            return Err("no buffer".to_owned());
        };
        if self.first {
            frame.copy(buffer);
        } else {
            frame.copy_with_damage(buffer);
        }
        while !self.state.frame.ready && !self.state.frame.failed {
            self.queue
                .blocking_dispatch(&mut self.state)
                .map_err(|err| format!("the compositor went away: {err}"))?;
        }
        if self.state.frame.failed {
            return Err("the compositor would not copy the screen".to_owned());
        }
        self.first = false;
        let (w, h, stride) = (width as usize, height as usize, stride as usize);
        let bytes = pool.mmap();
        out.clear();
        out.reserve(w * h * 4);
        for row in 0..h {
            out.extend_from_slice(&bytes[row * stride..row * stride + w * 4]);
        }
        Ok(Shape {
            width,
            height,
            blue_first: matches!(format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888),
            flipped: self.state.frame.flipped,
        })
    }

    fn dispatch(&mut self) -> Result<(), String> {
        self.queue
            .blocking_dispatch(&mut self.state)
            .map(drop)
            .map_err(|err| format!("the compositor went away: {err}"))
    }
}

impl Drop for Camera {
    fn drop(&mut self) {
        if let Some((_, buffer, _)) = self.pool.take() {
            buffer.destroy();
        }
    }
}

impl ShmHandler for State {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
smithay_client_toolkit::delegate_dispatch2!(State);

impl Dispatch<WlRegistry, GlobalListContents> for State {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as smithay_client_toolkit::reexports::client::Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlOutput, usize> for State {
    fn event(state: &mut Self, _: &WlOutput, event: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            state.names[*i] = Some(name);
        }
    }
}

impl Dispatch<WlBuffer, ()> for State {
    fn event(_: &mut Self, _: &WlBuffer, _: <WlBuffer as smithay_client_toolkit::reexports::client::Proxy>::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for State {
    fn event(_: &mut Self, _: &ZwlrScreencopyManagerV1, _: <ZwlrScreencopyManagerV1 as smithay_client_toolkit::reexports::client::Proxy>::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrScreencopyFrameV1, ()> for State {
    fn event(state: &mut Self, _: &ZwlrScreencopyFrameV1, event: zwlr_screencopy_frame_v1::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {
        let frame = &mut state.frame;
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer { format: WEnum::Value(format), width, height, stride } => {
                if frame.buffer.is_none()
                    && matches!(
                        format,
                        wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888 | wl_shm::Format::Xbgr8888 | wl_shm::Format::Abgr8888
                    )
                {
                    frame.buffer = Some((format, width, height, stride));
                }
            }
            zwlr_screencopy_frame_v1::Event::BufferDone => frame.described = true,
            zwlr_screencopy_frame_v1::Event::Flags { flags: WEnum::Value(flags) } => {
                frame.flipped = flags.contains(zwlr_screencopy_frame_v1::Flags::YInvert);
            }
            zwlr_screencopy_frame_v1::Event::Ready { .. } => frame.ready = true,
            zwlr_screencopy_frame_v1::Event::Failed => frame.failed = true,
            _ => {}
        }
    }
}
