//! Where a shot goes: a PNG in the pictures folder, the clipboard, and a
//! word to say so.

use std::{
    fs,
    io,
    os::unix::process::CommandExt,
    path::{Path, PathBuf},
    process::Stdio,
};

/// The program name notifications come from.
pub const APP: &str = "Screenshots";

/// A file in `dir` called after now, as niri names its screenshots:
/// `Screenshot from 2026-12-13 09-41-07.png`, and `… (2).png` should
/// that be taken.
pub fn name_for(dir: &Path, what: &str, extension: &str) -> PathBuf {
    let now = jiff::Zoned::now();
    let stamp = jiff::fmt::strtime::format("%Y-%m-%d %H-%M-%S", &now).unwrap_or_else(|_| "now".to_owned());
    let mut path = dir.join(format!("{what} from {stamp}.{extension}"));
    let mut n = 2;
    while path.exists() {
        path = dir.join(format!("{what} from {stamp} ({n}).{extension}"));
        n += 1;
    }
    path
}

/// `rgba` (`width × height`, opaque) as a PNG: RGB, as a screen has no
/// see-through parts.
pub fn png(width: u32, height: u32, rgba: &[u8]) -> io::Result<Vec<u8>> {
    let mut rgb = Vec::with_capacity(rgba.len() / 4 * 3);
    for pixel in rgba.as_chunks::<4>().0 {
        rgb.extend_from_slice(&pixel[..3]);
    }
    let mut bytes = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut bytes, width, height);
        encoder.set_color(png::ColorType::Rgb);
        encoder.set_depth(png::BitDepth::Eight);
        // Fast: a screen compresses well anyway, and the shot is wanted now.
        encoder.set_compression(png::Compression::Fast);
        let mut writer = encoder.write_header().map_err(io::Error::other)?;
        writer.write_image_data(&rgb).map_err(io::Error::other)?;
    }
    Ok(bytes)
}

/// Keep a shot: write it into `dir` and put it on the clipboard. Returns
/// where it went.
pub fn write(dir: &Path, width: u32, height: u32, rgba: &[u8]) -> Result<PathBuf, String> {
    fs::create_dir_all(dir).map_err(|err| format!("cannot make {}: {err}", dir.display()))?;
    let bytes = png(width, height, rgba).map_err(|err| format!("cannot encode the picture: {err}"))?;
    let path = name_for(dir, "Screenshot", "png");
    fs::write(&path, &bytes).map_err(|err| format!("cannot write {}: {err}", path.display()))?;
    hold(&path);
    Ok(path)
}

/// Say a shot was kept at `path`: the picture itself, with Open and Show in
/// Files (which kirei-notify adds to a picture of yours).
pub fn announce(path: &Path, width: u32, height: u32) {
    let body = format!("{width} × {height}, copied · {}", pretty(path));
    let note = kirei_sys::notify::Note {
        image_path: path.to_str(),
        ..kirei_sys::notify::Note::new(APP, "Screenshot saved", &body)
    };
    let _ = kirei_sys::notify::show(&note);
}

/// Put the picture at `path` on the clipboard, from a copy of this program
/// that stays to serve it until something else is copied.
pub fn hold(path: &Path) {
    let _ = kirei_core::exe::again()
        .arg("hold")
        .arg(path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .process_group(0)
        .spawn();
}

/// `kirei-shot hold PATH`: serve the PNG at `path` on the clipboard.
pub fn serve(path: &Path) -> Result<(), String> {
    let bytes = fs::read(path).map_err(|err| format!("cannot read {}: {err}", path.display()))?;
    kirei_ui::clipboard::hold(vec![("image/png".to_owned(), bytes)]).map_err(|err| err.to_string())
}

/// A path as people say it: `~/Pictures/…` rather than `/home/…`.
pub fn pretty(path: &Path) -> String {
    let home = std::env::var_os("HOME").map(PathBuf::from);
    match home.as_deref().and_then(|home| path.strip_prefix(home).ok()) {
        Some(rest) => format!("~/{}", rest.display()),
        None => path.display().to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_shot_is_a_png_of_its_pixels() {
        let rgba: Vec<u8> = [[255u8, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255], [9, 9, 9, 255]].concat();
        let bytes = png(2, 2, &rgba).unwrap();
        let decoder = png::Decoder::new(std::io::Cursor::new(bytes));
        let mut reader = decoder.read_info().unwrap();
        let mut out = vec![0; reader.output_buffer_size().unwrap()];
        let info = reader.next_frame(&mut out).unwrap();
        assert_eq!((info.width, info.height), (2, 2));
        assert_eq!(&out[..12], &[255, 0, 0, 0, 255, 0, 0, 0, 255, 9, 9, 9]);
    }

    #[test]
    fn names_never_clash() {
        let dir = std::env::temp_dir().join(format!("kirei-shot-names-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let first = name_for(&dir, "Screenshot", "png");
        assert!(first.file_name().unwrap().to_string_lossy().starts_with("Screenshot from "));
        fs::write(&first, b"").unwrap();
        let second = name_for(&dir, "Screenshot", "png");
        assert_ne!(first, second);
        let _ = fs::remove_dir_all(&dir);
    }
}
