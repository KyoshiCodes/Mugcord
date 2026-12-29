//! The Mugcord terminal banner: an ASCII-art wordmark, a root beer mug, and the
//! Mug color scheme (root beer brown, cream, caramel gold).

/// Root beer brown, for the mug body.
const ROOTBEER: u8 = 52;
/// Caramel gold, for the wordmark.
const CARAMEL: u8 = 178;
/// Cream (off-white), for the foam, the fizz and the tag line.
const CREAM: u8 = 223;

const RESET: &str = "\x1b[0m";

fn fg(color: u8) -> String {
    format!("\x1b[38;5;{color}m")
}

/// The wordmark, one string per line.
pub const WORDMARK: &[&str] = &[
    r"    /\/\   __ _ _ __   __ _  ___ _ __  /\/|",
    r"   /    \ / _` | '_ \ / _` |/ _ \ '__|/    \",
    r"  / /\/\ \ (_| | | | | (_| |  __/ |  / /\/\ \",
    r"  \/    \/\__,_|_| |_|\__, |\___|_|  \/    \/ ",
    r"                      |___/                   ",
];

/// The mug: fizz, foam head, glass and handle, one string per line.
pub const MUG: &[&str] = &[
    r"       *    .    *    .",
    r"    .     fizz     *",
    r"      *     .    *",
    r"     _____________",
    r"    / ~ ~ ~ ~ ~ \______",
    r"   |  foam head  |     |",
    r"   |-------------|     |",
    r"   |  root beer  |     |",
    r"   |  root beer  |     |",
    r"   |  root beer  |     |",
    r"    \____________/____/",
    r"   (~~~~~~~~~~~~~~~~~~)",
];

/// Short user-facing notes for this build: shown under the art and kept in PATCH_NOTES.md.
pub const WHATS_NEW: &[&str] = &[
    "MugcordAi now defaults to NVIDIA Nemotron 3.5 Super VL 120B (cloud only, nothing is downloaded)",
    "Bring your own NVIDIA key: /mugcord ai key <key> in Discord, or NVIDIA_API_KEY",
    "Setup asks about MugcordAi and Jarvis HUD; unticked plugins stay off",
    "Remaining Phoecord labels are now Mugcord (Flow service MugcordFlow, folder Mugcord Flow)",
];

/// The version line under the tag line.
pub fn version_line() -> String {
    format!("Mugcord v{}", env!("CARGO_PKG_VERSION"))
}

/// One full banner: the wordmark, the mug under it, the tag line, the version and what's new.
pub fn banner() -> String {
    let mut out = String::new();
    for line in WORDMARK {
        out.push_str(&format!(
            "{caramel}{line}{reset}\n",
            caramel = fg(CARAMEL),
            reset = RESET
        ));
    }
    out.push('\n');
    for line in MUG {
        out.push_str(&format!(
            "{brown}{line}{reset}\n",
            brown = fg(ROOTBEER),
            reset = RESET
        ));
    }
    out.push_str(&format!(
        "{cream}{tag}{reset}\n",
        cream = fg(CREAM),
        tag = tag_line(),
        reset = RESET
    ));
    out.push_str(&format!(
        "{cream}{version}{reset}\n",
        cream = fg(CREAM),
        version = version_line(),
        reset = RESET
    ));
    out.push_str(&format!(
        "{cream}What's new:{reset}\n",
        cream = fg(CREAM),
        reset = RESET
    ));
    for line in WHATS_NEW {
        out.push_str(&format!("  - {line}\n"));
    }
    out
}

/// The tag line under the art.
pub fn tag_line() -> String {
    "Mugcord — frosty sips & plugins".to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// ANSI SGR sequences: ESC [ ... m
    fn strip(s: &str) -> String {
        let mut out = String::new();
        let mut chars = s.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                for n in chars.by_ref() {
                    if n == 'm' {
                        break;
                    }
                }
            } else {
                out.push(c);
            }
        }
        out
    }

    #[test]
    fn banner_shows_the_wordmark_in_plain_text() {
        let plain = strip(&banner());
        assert!(plain.contains("Mugcord"), "{plain}");
        assert!(plain.contains("frosty sips"), "{plain}");
    }

    #[test]
    fn banner_uses_the_root_beer_palette() {
        let b = banner();
        for code in [ROOTBEER, CARAMEL, CREAM] {
            assert!(b.contains(&format!("\x1b[38;5;{code}m")), "missing {code}");
        }
    }

    #[test]
    fn banner_shows_the_version_and_patch_notes() {
        let plain = strip(&banner());
        assert!(plain.contains(&version_line()), "{plain}");
        assert!(plain.contains("What's new:"), "{plain}");
        let notes = include_str!("../../../PATCH_NOTES.md");
        for line in WHATS_NEW {
            assert!(notes.contains(line), "PATCH_NOTES.md is missing: {line}");
        }
        assert!(!plain.contains("PhoeCord"), "{plain}");
    }

    #[test]
    fn wordmark_and_mug_keep_their_lines() {
        assert_eq!(WORDMARK.len(), 5);
        assert_eq!(MUG.len(), 12);
    }
}
