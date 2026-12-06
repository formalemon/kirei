//! A still of what each screen shows right now, taken through
//! wlr-screencopy, for the theme switch to wipe away. Nothing reaches the
//! clipboard or the disk, and the pointer is left out.

use smithay_client_toolkit::{
    reexports::{
        client::{
            Connection, Dispatch, QueueHandle, WEnum,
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

/// One screen's picture, in its own pixels, premultiplied RGBA.
#[derive(Clone, Debug)]
pub struct Still {
    /// Connector name (\`eDP-1\`), when the compositor gives one.
    pub name: Option<String>,
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

#[derive(Default)]
struct Frame {
    /// Format, width, height, stride: the first the compositor offers that
    /// we read.
    buffer: Option<(wl_shm::Format, u32, u32, u32)>,
    described: bool,
    flipped: bool,
    ready: bool,
    failed: bool,
}

struct Grab {
    shm: Shm,
    names: Vec<Option<String>>,
    frames: Vec<Frame>,
}

/// Every screen's picture now; empty when the compositor can't say.
pub fn stills() -> Vec<Still> {
    take().unwrap_or_default()
}

fn take() -> Option<Vec<Still>> {
    let conn = Connection::connect_to_env().ok()?;
    let (globals, mut queue) = registry_queue_init::<Grab>(&conn).ok()?;
    let qh = queue.handle();
    let shm = Shm::bind(&globals, &qh).ok()?;
    let manager: ZwlrScreencopyManagerV1 = globals.bind(&qh, 3..=3, ()).ok()?;
    let outputs: Vec<WlOutput> = globals
        .contents()
        .clone_list()
        .iter()
        .filter(|global| global.interface == "wl_output")
        .enumerate()
        .map(|(i, global)| {
            globals
                .registry()
                .bind::<WlOutput, _, _>(global.name, global.version.min(4), &qh, i)
        })
        .collect();
    let mut grab = Grab {
        shm,
        names: vec![None; outputs.len()],
        frames: outputs.iter().map(|_| Frame::default()).collect(),
    };
    queue.roundtrip(&mut grab).ok()?;
    let frames: Vec<ZwlrScreencopyFrameV1> = outputs
        .iter()
        .enumerate()
        .map(|(i, output)| manager.capture_output(0, output, &qh, i))
        .collect();
    while grab.frames.iter().any(|f| !f.described && !f.failed) {
        queue.blocking_dispatch(&mut grab).ok()?;
    }
    let mut pools = Vec::new();
    for (i, frame) in frames.iter().enumerate() {
        let Some((format, w, h, stride)) = grab.frames[i].buffer else {
            grab.frames[i].failed = true;
            pools.push(None);
            continue;
        };
        let mut pool = RawPool::new((stride * h) as usize, &grab.shm).ok()?;
        let buffer = pool.create_buffer(0, w as i32, h as i32, stride as i32, format, (), &qh);
        frame.copy(&buffer);
        pools.push(Some((pool, buffer)));
    }
    while grab.frames.iter().any(|f| !f.ready && !f.failed) {
        queue.blocking_dispatch(&mut grab).ok()?;
    }
    let mut stills = Vec::new();
    for (i, pool) in pools.into_iter().enumerate() {
        let (Some((mut pool, buffer)), Frame { buffer: Some((_, w, h, stride)), ready: true, flipped, .. }) =
            (pool, &grab.frames[i])
        else {
            continue;
        };
        let (w, h, stride) = (*w, *h, *stride as usize);
        let bytes = pool.mmap();
        let mut rgba = vec![0u8; (w * h * 4) as usize];
        for y in 0..h as usize {
            let from = if *flipped { h as usize - 1 - y } else { y };
            let row = &bytes[from * stride..from * stride + w as usize * 4];
            let out = &mut rgba[y * w as usize * 4..(y + 1) * w as usize * 4];
            // XRGB/ARGB little-endian: B, G, R, X in memory.
            for (o, p) in out.as_chunks_mut::<4>().0.iter_mut().zip(row.as_chunks::<4>().0) {
                o[0] = p[2];
                o[1] = p[1];
                o[2] = p[0];
                o[3] = 255;
            }
        }
        buffer.destroy();
        stills.push(Still { name: grab.names[i].clone(), width: w, height: h, rgba });
    }
    for frame in frames {
        frame.destroy();
    }
    Some(stills)
}

impl ShmHandler for Grab {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
smithay_client_toolkit::delegate_dispatch2!(Grab);

impl Dispatch<WlRegistry, GlobalListContents> for Grab {
    fn event(_: &mut Self, _: &WlRegistry, _: <WlRegistry as smithay_client_toolkit::reexports::client::Proxy>::Event, _: &GlobalListContents, _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<WlOutput, usize> for Grab {
    fn event(grab: &mut Self, _: &WlOutput, event: wl_output::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        if let wl_output::Event::Name { name } = event {
            grab.names[*i] = Some(name);
        }
    }
}

impl Dispatch<WlBuffer, ()> for Grab {
    fn event(_: &mut Self, _: &WlBuffer, _: <WlBuffer as smithay_client_toolkit::reexports::client::Proxy>::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrScreencopyManagerV1, ()> for Grab {
    fn event(_: &mut Self, _: &ZwlrScreencopyManagerV1, _: <ZwlrScreencopyManagerV1 as smithay_client_toolkit::reexports::client::Proxy>::Event, (): &(), _: &Connection, _: &QueueHandle<Self>) {}
}

impl Dispatch<ZwlrScreencopyFrameV1, usize> for Grab {
    fn event(grab: &mut Self, _: &ZwlrScreencopyFrameV1, event: zwlr_screencopy_frame_v1::Event, i: &usize, _: &Connection, _: &QueueHandle<Self>) {
        let frame = &mut grab.frames[*i];
        match event {
            zwlr_screencopy_frame_v1::Event::Buffer { format: WEnum::Value(format), width, height, stride } => {
                if frame.buffer.is_none()
                    && matches!(format, wl_shm::Format::Xrgb8888 | wl_shm::Format::Argb8888)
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
