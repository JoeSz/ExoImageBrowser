// Tags that come from the fields of the answer and from the picture itself, in English as the script writes them (q_label,
// k_label, c_label, date_tags and place_tags).

use super::answer::Answer;

/// `taken`: "2024:07:15 14:03:22". `place`: what is known about where it was.
pub fn all(answer: &Answer, taken: &str, south: bool, place: &str) -> Vec<String> {
    let words = |code: &str| code.replace('_', " ");
    let mut tags = answer.tags.clone();
    let mut add = |tag: String| {
        if !tag.is_empty() && !tags.contains(&tag) {
            tags.push(tag);
        }
    };
    if !answer.quality.is_empty() {
        add(format!("quality: {}", answer.quality));
    }
    answer.issues.iter().for_each(|issue| add(format!("issue: {}", words(issue))));
    answer.categories.iter().for_each(|category| add(words(category)));
    if !matches!(answer.kind.as_str(), "" | "photo") {
        add(format!("type: {}", answer.kind));
    }
    match answer.people {
        Some(n @ 1..=5) => add(format!("people: {n}")),
        Some(6..) => add("people: 6+".into()),
        _ => {}
    }
    answer.sensitive.iter().for_each(|what| add(format!("sensitive: {}", words(what))));
    crate::describe::day_words(taken, south, "en").into_iter().for_each(&mut add);
    add(place.replace(['|', '/', ';', ','], " "));
    tags
}

/// The day in the name of a file: IMG_20240501_123456, Screenshot_2024-05-01-12-34-56, IMG-20240501-WA0001 (only the day).
pub fn day_in(name: &str) -> Option<String> {
    let signs: Vec<char> = name.chars().collect();
    (0..signs.len()).find_map(|start| {
        if start > 0 && signs[start - 1].is_ascii_digit() {
            return None;
        }
        let mut at = start;
        let mut number = |digits: usize, between: &[char]| {
            if at > start && signs.get(at).is_some_and(|sign| between.contains(sign)) {
                at += 1;
            }
            let text: String = signs.get(at..at + digits)?.iter().collect();
            at += digits;
            text.bytes().all(|b| b.is_ascii_digit()).then(|| text.parse::<u32>().ok())?
        };
        let (year, month) = (number(4, &[])?, number(2, &['-', '_', '.'])?);
        let day = number(2, &['-', '_', '.'])?;
        let date = chrono::NaiveDate::from_ymd_opt(year as i32, month, day)
            .filter(|_| (1900..2100).contains(&year))?;
        let hour = number(2, &['-', '_', '.', ' ']);
        let time = hour.zip(number(2, &['-', '_', '.'])).zip(number(2, &['-', '_', '.']));
        let time = time.and_then(|((h, m), s)| chrono::NaiveTime::from_hms_opt(h, m, s));
        let rest: String = signs[start..].iter().collect();
        let sent = rest.len() >= 11 && rest.contains("WA");
        let time = time.or_else(|| sent.then(|| chrono::NaiveTime::from_hms_opt(12, 0, 0)).flatten())?;
        Some(date.and_time(time).format("%Y:%m:%d %H:%M:%S").to_string())
    })
}

/// The name says for sure that it is a picture of a screen.
pub fn is_screenshot(path: &std::path::Path) -> bool {
    let path = path.to_string_lossy().to_lowercase();
    ["screenshot", "screen shot", "képernyőkép", "bildschirmfoto"].iter().any(|word| path.contains(word))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_of_the_fields() {
        let answer = Answer {
            tags: vec!["dog".into(), "beach".into()],
            quality: "ok".into(),
            issues: vec!["too_dark".into()],
            categories: vec!["beach".into(), "group_photo".into()],
            kind: "screenshot".into(),
            people: Some(7),
            sensitive: vec!["bank_card".into()],
            ..Answer::default()
        };
        let tags = all(&answer, "2024:07:15 14:03:22", false, "Siófok, Hungary");
        assert_eq!(
            tags.join("|"),
            "dog|beach|quality: ok|issue: too dark|group photo|type: screenshot|people: 6+|sensitive: bank card|2024|july|\
             summer|Siófok  Hungary"
        );
    }

    #[test]
    fn days_in_names() {
        let day = |name: &str| day_in(name).unwrap_or_default();
        assert_eq!(day("IMG_20240501_123456.jpg"), "2024:05:01 12:34:56");
        assert_eq!(day("PXL_20240501_123456789.jpg"), "2024:05:01 12:34:56");
        assert_eq!(day("Screenshot_2024-05-01-12-34-56.png"), "2024:05:01 12:34:56");
        assert_eq!(day("IMG-20240501-WA0001.jpg"), "2024:05:01 12:00:00");
        for name in ["IMG_1234.jpg", "20241301_123456.jpg", "99920240501_123456.jpg", "2024-05-01.jpg"] {
            assert_eq!(day(name), "", "{name}");
        }
    }
}
