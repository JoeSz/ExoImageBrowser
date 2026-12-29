// Numbers and dates as people read them.

use chrono::{DateTime, Local};
use std::path::Path;
use std::time::SystemTime;

/// Decimal comma in Hungarian and German.
pub fn size(bytes: u64, comma: bool) -> String {
    let mut value = bytes as f64;
    let mut unit = "B";
    for next in ["KB", "MB", "GB", "TB"] {
        if value < 1000.0 {
            break;
        }
        value /= 1024.0;
        unit = next;
    }
    let text = if unit == "B" || value >= 99.95 {
        format!("{value:.0} {unit}")
    } else {
        format!("{value:.1} {unit}")
    };
    if comma {
        text.replace('.', ",")
    } else {
        text
    }
}

pub fn date(time: SystemTime) -> String {
    DateTime::<Local>::from(time).format("%Y-%m-%d %H:%M").to_string()
}

/// With seconds, like in the viewer.
pub fn exact_date(time: SystemTime) -> String {
    DateTime::<Local>::from(time).format("%Y-%m-%d %H:%M:%S").to_string()
}

/// "JPG", from the ending of the name.
pub fn kind(path: &Path) -> String {
    let inside = crate::sealed::name_inside(path);
    inside.as_deref().unwrap_or(path).extension().unwrap_or_default().to_string_lossy().to_uppercase()
}

#[cfg(test)]
mod tests {
    #[test]
    fn sizes() {
        let size = |n| super::size(n, true);
        assert_eq!(
            [size(0), size(999), size(1536), size(5_452_595), size(250 << 20)],
            ["0 B", "999 B", "1,5 KB", "5,2 MB", "250 MB"]
        );
    }
}
