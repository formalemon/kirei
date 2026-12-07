//! The text consoles as a theme target: their sixteen colours.
//!
//! The kernel keeps one palette for every virtual console, and only root
//! may change it. So kirei writes the theme's palette where root can pick
//! it up — `vtrgb` in the state directory, in the format `setvtrgb` reads
//! (three lines: red, green, blue, sixteen numbers each) — and two systemd
//! units, set up once (step 7 of `config/system/README.md`), hand it to
//! `setvtrgb` at boot and every time it changes. A theme switch reaches the
//! consoles at once. Without the units the file is written and nothing
//! reads it.
//!
//! The colours are the terminal's, except that black is the base colour,
//! so a console's background is the desktop's: base, love, pine, gold,
//! foam, iris, rose, text, then muted and the same seven again.

use kirei_core::Rgba;

use super::{Job, Outcome};

/// The file, in the state directory.
pub const FILE: &str = "vtrgb";

pub fn apply(job: &Job<'_>) -> Result<Outcome, String> {
    if !job.host.has_program("setvtrgb") {
        return Ok(Outcome::absent("no setvtrgb (it comes with kbd)"));
    }
    job.generate(FILE, &render(job))?;
    Ok(Outcome::done("colours written for setvtrgb"))
}

/// The palette as `setvtrgb` reads it.
fn render(job: &Job<'_>) -> String {
    let c = job.colors();
    let seven = [c.love, c.pine, c.gold, c.foam, c.iris, c.rose, c.text];
    let all: Vec<Rgba> = std::iter::once(c.base)
        .chain(seven)
        .chain(std::iter::once(c.muted))
        .chain(seven)
        .collect();
    let line = |channel: fn(&Rgba) -> u8| {
        all.iter()
            .map(|color| channel(color).to_string())
            .collect::<Vec<_>>()
            .join(",")
    };
    format!("{}\n{}\n{}\n", line(|c| c.r), line(|c| c.g), line(|c| c.b))
}

#[cfg(test)]
mod tests {
    use super::{super::sandbox::Sandbox, *};

    #[test]
    fn sixteen_colours_a_line_as_setvtrgb_reads_them() {
        let sandbox = Sandbox::new("console-render");
        let night = render(&sandbox.job("vapor-sunset"));
        assert_eq!(
            night,
            "27,255,127,255,159,165,255,251,126,255,127,255,159,165,255,251\n\
             21,143,156,211,240,200,179,239,112,143,156,211,240,200,179,239\n\
             48,171,240,165,224,255,217,255,166,171,240,165,224,255,217,255\n"
        );
        // By day the background is the day's base.
        let day = render(&sandbox.job("strawberry-milk"));
        let firsts: Vec<&str> = day.lines().map(|line| line.split(',').next().unwrap()).collect();
        assert_eq!(firsts, ["255", "244", "245"]);
    }

    #[test]
    fn written_only_where_setvtrgb_is() {
        let mut sandbox = Sandbox::new("console-apply");
        assert!(apply(&sandbox.job("vapor-sunset")).unwrap().absent);
        assert!(!sandbox.ctx.paths.state_dir.join(FILE).exists());
        sandbox.install("setvtrgb");
        let outcome = apply(&sandbox.job("strawberry-milk")).unwrap();
        assert!(!outcome.absent && outcome.step.is_none(), "{outcome:?}");
        assert!(sandbox.read(".local/state/kirei/vtrgb").starts_with("255,"));
    }
}
