//! What there is to set, page by page.

/// A value as a setting holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Lit {
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(&'static str),
}

impl Lit {
    pub fn value(self) -> toml::Value {
        match self {
            Self::Bool(b) => toml::Value::Boolean(b),
            Self::Int(i) => toml::Value::Integer(i),
            Self::Float(f) => toml::Value::Float(f),
            Self::Str(s) => toml::Value::String(s.to_owned()),
        }
    }

    /// Whether `value` is this, as near as a float can say.
    pub fn is(self, value: &toml::Value) -> bool {
        match (self, value) {
            (Self::Bool(a), toml::Value::Boolean(b)) => a == *b,
            (Self::Int(a), toml::Value::Integer(b)) => a == *b,
            (Self::Float(a), toml::Value::Float(b)) => (a - b).abs() < 1e-6,
            (Self::Float(a), toml::Value::Integer(b)) => (a - *b as f64).abs() < 1e-6,
            (Self::Str(a), toml::Value::String(b)) => a == b,
            _ => false,
        }
    }
}

/// How a setting is set.
#[derive(Clone, Copy, Debug)]
pub enum Control {
    /// On or off.
    Switch,
    /// One of a few, side by side.
    Choice(&'static [(&'static str, Lit)]),
}

/// One setting: a key in a table, what it means, and how it's set.
#[derive(Clone, Copy, Debug)]
pub struct Setting {
    pub label: &'static str,
    pub detail: &'static str,
    pub section: &'static str,
    pub key: &'static str,
    /// What it is when nothing says otherwise.
    pub default: Lit,
    pub control: Control,
}

/// A page of settings.
#[derive(Debug)]
pub struct Page {
    pub id: &'static str,
    pub title: &'static str,
    pub blurb: &'static str,
    /// It starts with the themes, as cards.
    pub themes: bool,
    pub settings: &'static [Setting],
}

const MINUTES: &[(&str, Lit)] = &[
    ("2 min", Lit::Int(120)),
    ("5 min", Lit::Int(300)),
    ("10 min", Lit::Int(600)),
    ("30 min", Lit::Int(1800)),
    ("Never", Lit::Int(0)),
];

pub const PAGES: &[Page] = &[
    Page {
        id: "look",
        title: "Look",
        blurb: "One palette for the whole desktop: the bar, the terminal, GTK, Firefox, niri.",
        themes: true,
        settings: &[],
    },
    Page {
        id: "motion",
        title: "Motion",
        blurb: "Snappy keeps every move under a fifth of a second. Rich takes its time.",
        themes: false,
        settings: &[
            Setting {
                label: "Style",
                detail: "Auto is rich in the performance power profile, snappy otherwise",
                section: "motion",
                key: "style",
                default: Lit::Str("auto"),
                control: Control::Choice(&[
                    ("Auto", Lit::Str("auto")),
                    ("Snappy", Lit::Str("snappy")),
                    ("Rich", Lit::Str("rich")),
                ]),
            },
            Setting {
                label: "Animate",
                detail: "Off makes every change instant",
                section: "motion",
                key: "enabled",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
            Setting {
                label: "Pace",
                detail: "How long every motion takes",
                section: "motion",
                key: "speed",
                default: Lit::Float(1.0),
                control: Control::Choice(&[
                    ("Quick", Lit::Float(0.75)),
                    ("Normal", Lit::Float(1.0)),
                    ("Slow", Lit::Float(1.5)),
                ]),
            },
        ],
    },
    Page {
        id: "bar",
        title: "Bar",
        blurb: "Workspaces as little maps, the cat's stage, the readings, and the clock.",
        themes: false,
        settings: &[
            Setting {
                label: "Control centre on hover",
                detail: "Rest the pointer on the readings to open it; a click always does",
                section: "bar",
                key: "control_center",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
            Setting {
                label: "What's playing",
                detail: "The clock fills with sea while something plays",
                section: "bar",
                key: "now_playing",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
            Setting {
                label: "Calendar",
                detail: "The month under the clock while the pointer rests there",
                section: "bar",
                key: "calendar",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
        ],
    },
    Page {
        id: "notifications",
        title: "Notifications",
        blurb: "What may interrupt you, and when.",
        themes: false,
        settings: &[Setting {
            label: "Do not disturb",
            detail: "Notifications wait quietly in the history",
            section: "notify",
            key: "do_not_disturb",
            default: Lit::Bool(false),
            control: Control::Switch,
        }],
    },
    Page {
        id: "lock",
        title: "Lock & sleep",
        blurb: "When the screen locks, goes dark, and the machine sleeps.",
        themes: false,
        settings: &[
            Setting {
                label: "Lock after",
                detail: "Without a key or the pointer",
                section: "lock",
                key: "idle_after",
                default: Lit::Int(300),
                control: Control::Choice(MINUTES),
            },
            Setting {
                label: "Screen off after",
                detail: "On the lock screen",
                section: "lock",
                key: "screen_off_after",
                default: Lit::Int(30),
                control: Control::Choice(&[
                    ("30 s", Lit::Int(30)),
                    ("1 min", Lit::Int(60)),
                    ("5 min", Lit::Int(300)),
                    ("Never", Lit::Int(0)),
                ]),
            },
            Setting {
                label: "Sleep after",
                detail: "On the lock screen",
                section: "lock",
                key: "suspend_after",
                default: Lit::Int(0),
                control: Control::Choice(&[
                    ("15 min", Lit::Int(900)),
                    ("30 min", Lit::Int(1800)),
                    ("1 h", Lit::Int(3600)),
                    ("Never", Lit::Int(0)),
                ]),
            },
            Setting {
                label: "Lock before sleep",
                detail: "So waking always asks",
                section: "lock",
                key: "before_sleep",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
            Setting {
                label: "Wallpaper behind the clock",
                detail: "Off is the theme's ground alone",
                section: "lock",
                key: "wallpaper",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
            Setting {
                label: "Save power while locked",
                detail: "The low-power profile until you're back",
                section: "lock",
                key: "power_saver",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
        ],
    },
    Page {
        id: "night",
        title: "Night light",
        blurb: "The screens warm from sunset to sunrise, worked out from your timezone.",
        themes: false,
        settings: &[
            Setting {
                label: "Follow the sun",
                detail: "Off keeps the screens as they are",
                section: "dusk",
                key: "follow_sun",
                default: Lit::Bool(true),
                control: Control::Switch,
            },
            Setting {
                label: "Warmth",
                detail: "How warm at night",
                section: "dusk",
                key: "warmth",
                default: Lit::Int(3500),
                control: Control::Choice(&[
                    ("Gentle", Lit::Int(4500)),
                    ("Warm", Lit::Int(3500)),
                    ("Ember", Lit::Int(2700)),
                ]),
            },
        ],
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_default_is_one_of_its_choices() {
        for page in PAGES {
            for setting in page.settings {
                match setting.control {
                    Control::Switch => assert!(matches!(setting.default, Lit::Bool(_))),
                    Control::Choice(choices) => assert!(
                        choices.iter().any(|(_, lit)| *lit == setting.default),
                        "{}",
                        setting.label
                    ),
                }
            }
        }
    }
}
