// Texts for searching: without accents and capitals, and the names of what photo-describe writes as codes.
// In a search the code and its name in every language of the program are good: cat:beach, kat:tengerpart, kat:strand.

/// "Balatonfüred" and "BALATONFURED" are the same.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars().flat_map(char::to_lowercase) {
        match c {
            c if c.is_ascii() => out.push(c),
            // Accents that stand alone (file names of macOS).
            '\u{300}'..='\u{36f}' => {}
            'à'..='å' | 'ā' | 'ă' | 'ą' => out.push('a'),
            'ç' | 'ć' | 'ĉ' | 'ċ' | 'č' => out.push('c'),
            'ď' | 'đ' => out.push('d'),
            'è'..='ë' | 'ē' | 'ĕ' | 'ė' | 'ę' | 'ě' => out.push('e'),
            'ĝ' | 'ğ' | 'ġ' | 'ģ' => out.push('g'),
            'ì'..='ï' | 'ĩ' | 'ī' | 'ĭ' | 'į' | 'ı' => out.push('i'),
            'ĺ' | 'ļ' | 'ľ' | 'ł' => out.push('l'),
            'ñ' | 'ń' | 'ņ' | 'ň' => out.push('n'),
            'ò'..='ö' | 'ø' | 'ō' | 'ŏ' | 'ő' => out.push('o'),
            'ŕ' | 'ř' => out.push('r'),
            'ś' | 'ŝ' | 'ş' | 'š' | 'ș' => out.push('s'),
            'ţ' | 'ť' | 'ț' => out.push('t'),
            'ù'..='ü' | 'ũ' | 'ū' | 'ŭ' | 'ů' | 'ű' | 'ų' => out.push('u'),
            'ý' | 'ÿ' => out.push('y'),
            'ź' | 'ż' | 'ž' => out.push('z'),
            'ß' => out.push_str("ss"),
            'æ' => out.push_str("ae"),
            'œ' => out.push_str("oe"),
            c => out.push(c),
        }
    }
    out
}

/// The languages of the program, in the order of the names below.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Language {
    Hu,
    De,
    #[default]
    En,
}

impl Language {
    pub fn of(code: &str) -> Language {
        match code {
            "hu" => Language::Hu,
            "de" => Language::De,
            _ => Language::En,
        }
    }
}

/// A code, and its name in Hungarian, German and English.
pub type Named = (&'static str, [&'static str; 3]);

pub const QUALITY: &[Named] = &[
    ("good", ["jó", "gut", "good"]),
    ("ok", ["közepes", "mittel", "ok"]),
    ("poor", ["gyenge", "schwach", "poor"]),
];

pub const ISSUES: &[Named] = &[
    ("blurry", ["elmosódott", "verschwommen", "blurry"]),
    ("motion_blur", ["bemozdult", "verwackelt", "motion blur"]),
    ("out_of_focus", ["életlen", "unscharf", "out of focus"]),
    ("too_dark", ["sötét", "zu dunkel", "too dark"]),
    ("overexposed", ["beégett", "überbelichtet", "overexposed"]),
    ("noisy", ["zajos", "verrauscht", "noisy"]),
    ("low_contrast", ["fakó", "kontrastarm", "low contrast"]),
    ("tilted", ["ferde", "schief", "tilted"]),
    ("eyes_closed", ["csukott szem", "Augen zu", "eyes closed"]),
    ("cut_off", ["levágott", "abgeschnitten", "cut off"]),
];

/// What photo-describe warns of.
pub const SENSITIVE: &[Named] = &[
    ("id_document", ["személyi okmány", "Ausweis", "identity document"]),
    ("bank_card", ["bankkártya", "Bankkarte", "bank card"]),
    ("personal_document", ["személyes papír", "persönliches Dokument", "personal document"]),
];

pub const KINDS: &[Named] = &[
    ("photo", ["fotó", "Foto", "photo"]),
    ("screenshot", ["képernyőkép", "Bildschirmfoto", "screenshot"]),
    ("document", ["dokumentum", "Dokument", "document"]),
    ("receipt", ["számla / nyugta", "Rechnung / Beleg", "receipt"]),
    ("meme", ["mém", "Meme", "meme"]),
    ("drawing", ["rajz", "Zeichnung", "drawing"]),
    ("other", ["egyéb", "Sonstiges", "other"]),
];

pub const CATEGORIES: &[Named] = &[
    ("indoor", ["beltér", "drinnen", "indoor"]),
    ("outdoor", ["kültér", "draußen", "outdoor"]),
    ("day", ["nappal", "Tag", "day"]),
    ("night", ["éjszaka", "Nacht", "night"]),
    ("city", ["város", "Stadt", "city"]),
    ("landscape", ["táj", "Landschaft", "landscape"]),
    ("beach", ["tengerpart", "Strand", "beach"]),
    ("mountain", ["hegy", "Berg", "mountain"]),
    ("snow", ["hó", "Schnee", "snow"]),
    ("forest", ["erdő", "Wald", "forest"]),
    ("water", ["víz", "Wasser", "water"]),
    ("garden", ["kert", "Garten", "garden"]),
    ("home", ["otthon", "Zuhause", "home"]),
    ("restaurant", ["étterem", "Restaurant", "restaurant"]),
    ("landmark", ["nevezetesség", "Sehenswürdigkeit", "landmark"]),
    ("selfie", ["szelfi", "Selfie", "selfie"]),
    ("portrait", ["portré", "Porträt", "portrait"]),
    ("group_photo", ["csoportkép", "Gruppenbild", "group photo"]),
    ("child", ["gyerek", "Kind", "child"]),
    ("pet", ["háziállat", "Haustier", "pet"]),
    ("animal", ["állat", "Tier", "animal"]),
    ("food", ["étel", "Essen", "food"]),
    ("drink", ["ital", "Getränk", "drink"]),
    ("plant", ["növény", "Pflanze", "plant"]),
    ("vehicle", ["jármű", "Fahrzeug", "vehicle"]),
    ("architecture", ["építészet", "Architektur", "architecture"]),
    ("art", ["művészet", "Kunst", "art"]),
    ("sport", ["sport", "Sport", "sport"]),
    ("birthday", ["születésnap", "Geburtstag", "birthday"]),
    ("wedding", ["esküvő", "Hochzeit", "wedding"]),
    ("party", ["buli", "Party", "party"]),
    ("christmas", ["karácsony", "Weihnachten", "christmas"]),
    ("travel", ["utazás", "Reise", "travel"]),
    ("concert", ["koncert", "Konzert", "concert"]),
];

pub const SEASONS: &[Named] = &[
    ("spring", ["tavasz", "Frühling", "spring"]),
    ("summer", ["nyár", "Sommer", "summer"]),
    ("autumn", ["ősz", "Herbst", "autumn"]),
    ("winter", ["tél", "Winter", "winter"]),
];

pub const MONTHS: &[Named] = &[
    ("01", ["január", "Januar", "january"]),
    ("02", ["február", "Februar", "february"]),
    ("03", ["március", "März", "march"]),
    ("04", ["április", "April", "april"]),
    ("05", ["május", "Mai", "may"]),
    ("06", ["június", "Juni", "june"]),
    ("07", ["július", "Juli", "july"]),
    ("08", ["augusztus", "August", "august"]),
    ("09", ["szeptember", "September", "september"]),
    ("10", ["október", "Oktober", "october"]),
    ("11", ["november", "November", "november"]),
    ("12", ["december", "Dezember", "december"]),
];

pub const YES_NO: &[Named] = &[("yes", ["igen", "ja", "yes"]), ("no", ["nem", "nein", "no"])];
pub const MEDIA: &[Named] =
    &[("picture", ["kép", "Bild", "picture"]), ("video", ["videó", "Video", "video"])];
/// A described picture without a visible fault.
pub const NO_ISSUE: Named = ("none", ["nincs", "keine", "none"]);

/// The name of a code; an unknown one as it is.
pub fn name<'a>(code: &'a str, names: &[Named], language: Language) -> &'a str {
    names.iter().find(|(known, _)| *known == code).map_or(code, |(_, names)| names[language as usize])
}

/// What was typed -> the codes: the whole name if there is one, otherwise all that begin with it.
pub fn codes(typed: &str, names: &[Named]) -> Vec<&'static str> {
    let typed = fold(typed);
    let all = |fits: &dyn Fn(&str) -> bool| -> Vec<&'static str> {
        names
            .iter()
            .filter(|(code, names)| fits(code) || names.iter().any(|n| fits(&fold(n))))
            .map(|n| n.0)
            .collect()
    };
    let whole = all(&|name| name == typed);
    if whole.is_empty() && !typed.is_empty() {
        all(&|name| name.starts_with(&typed))
    } else {
        whole
    }
}

/// "07" -> "summer"
pub fn season(month: &str) -> Option<&'static str> {
    Some(match month {
        "03" | "04" | "05" => "spring",
        "06" | "07" | "08" => "summer",
        "09" | "10" | "11" => "autumn",
        "12" | "01" | "02" => "winter",
        _ => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accents_and_capitals_do_not_matter() {
        assert_eq!(fold("Árvíztűrő TÜKÖRFÚRÓGÉP"), "arvizturo tukorfurogep");
        assert_eq!(fold("Straße e\u{301}t Łódź"), "strasse et lodz");
        assert_eq!(fold("写真 1"), "写真 1");
    }

    #[test]
    fn codes_in_every_language() {
        assert_eq!(codes("tengerpart", CATEGORIES), ["beach"]);
        assert_eq!(codes("Strand", CATEGORIES), ["beach"]);
        assert_eq!(codes("állat", CATEGORIES), ["animal"]);
        assert_eq!(codes("elet", ISSUES), ["out_of_focus"]);
        // "Tag" is the German day, not everything that begins like it.
        assert_eq!(codes("tag", CATEGORIES), ["day"]);
        assert!(codes("nothing", KINDS).is_empty() && codes("", KINDS).is_empty());
        assert_eq!(name("beach", CATEGORIES, Language::Hu), "tengerpart");
        assert_eq!(name("new_code", CATEGORIES, Language::De), "new_code");
    }
}
