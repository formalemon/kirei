//! Sending a desktop notification (`org.freedesktop.Notifications`), for
//! a command that has something to say when nobody is watching a terminal:
//! "Colour copied".

use std::collections::HashMap;

use zbus::Variant;

use crate::bus::{Result, Service};

/// Show a notification from `app`; returns its id. Nothing waits for it to
/// be read.
pub fn send(app: &str, summary: &str, body: &str) -> Result<u32> {
    show(&Note {
        transient: true,
        timeout: 4000,
        ..Note::new(app, summary, body)
    })
}

/// A notification with more to it than words: a picture, and buttons.
#[derive(Clone, Debug)]
pub struct Note<'a> {
    pub app: &'a str,
    pub summary: &'a str,
    pub body: &'a str,
    /// A picture file to show with it (the `image-path` hint).
    pub image_path: Option<&'a str>,
    /// A picture to show with it, as pixels: width, height, and R, G, B, A
    /// rows (the `image-data` hint).
    pub image: Option<(u32, u32, &'a [u8])>,
    /// Buttons, as key and label.
    pub actions: &'a [(&'a str, &'a str)],
    /// Not kept in the history once it's gone.
    pub transient: bool,
    /// How long it shows, in milliseconds; `-1` leaves it to the server.
    pub timeout: i32,
}

impl<'a> Note<'a> {
    pub fn new(app: &'a str, summary: &'a str, body: &'a str) -> Self {
        Self {
            app,
            summary,
            body,
            image_path: None,
            image: None,
            actions: &[],
            transient: false,
            timeout: -1,
        }
    }
}

/// Show `note`; returns its id. Nothing waits for it to be read.
pub fn show(note: &Note<'_>) -> Result<u32> {
    let mut hints: HashMap<&str, Variant<'_>> = HashMap::new();
    if note.transient {
        hints.insert("transient", Variant::from(true));
    }
    if let Some(path) = note.image_path {
        hints.insert("image-path", Variant::from(path));
    }
    if let Some((width, height, rgba)) = note.image {
        let raw = (
            width as i32,
            height as i32,
            (width * 4) as i32,
            true,
            8i32,
            4i32,
            rgba.to_vec(),
        );
        hints.insert("image-data", Variant::from(zbus::Structure::from(raw)));
    }
    let actions: Vec<&str> = note
        .actions
        .iter()
        .flat_map(|(key, label)| [*key, *label])
        .collect();
    Service::session("org.freedesktop.Notifications")?.call(
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        &(
            note.app,
            0u32,
            "",
            note.summary,
            note.body,
            actions,
            hints,
            note.timeout,
        ),
    )
}
