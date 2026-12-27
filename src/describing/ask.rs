// What the model is asked, and the form its answer has to have (build_prompt and build_schema of the script, with the lines of
// its steps: quality, info, geo). All of it at once: the model looks at every picture only one time.

use serde_json::{json, Value};

pub const QUALITY: [&str; 3] = ["good", "ok", "poor"];
pub const ISSUES: [&str; 10] = [
    "blurry",
    "motion_blur",
    "out_of_focus",
    "too_dark",
    "overexposed",
    "noisy",
    "low_contrast",
    "tilted",
    "eyes_closed",
    "cut_off",
];
pub const KINDS: [&str; 7] = ["photo", "screenshot", "document", "receipt", "meme", "drawing", "other"];
pub const SENSITIVE: [&str; 3] = ["id_document", "bank_card", "personal_document"];
pub const CATEGORIES: [&str; 34] = [
    "indoor",
    "outdoor",
    "day",
    "night",
    "city",
    "landscape",
    "beach",
    "mountain",
    "snow",
    "forest",
    "water",
    "garden",
    "home",
    "restaurant",
    "landmark",
    "selfie",
    "portrait",
    "group_photo",
    "child",
    "pet",
    "animal",
    "food",
    "drink",
    "plant",
    "vehicle",
    "architecture",
    "art",
    "sport",
    "birthday",
    "wedding",
    "party",
    "christmas",
    "travel",
    "concert",
];
/// The most tags that are kept.
pub const TAGS: usize = 15;
/// The longest description; two thirds of it are asked for, the rest is room for a model that writes more.
pub const LONGEST: usize = 1500;
const ASKED: usize = (LONGEST * 2 / 3 + 25) / 50 * 50;
/// Tokens of the answer.
pub const ANSWER: usize = 700 + (LONGEST - 500) / 2;

const CORE: &str = "Describe this photo for a searchable personal photo library. Reply in JSON.
title: a short title in {lang}, 3 to 6 words, naming the main subject, no full stop.
description: natural, well-written full sentences in {lang}, as a person would describe the photo to someone, at most about {desc_len} characters. Start with the main subject, whatever it is (a person, an animal, a vehicle, a building, a landscape, food, an object, a document …), and what is happening or what is notable about it. Then the other important things in the picture, then the background and the place (indoor/outdoor, city, beach, forest …). Mention light, weather, season or time of day only if clearly visible, and any clearly readable sign or text. For people: how many, roughly what age, what they do – never guess names. Name things concretely, but write flowing prose, not a list of keywords (the keywords go into the tags), and do not start with \"The image shows\" or similar. Only what is clearly visible: a simple photo gets a short description, never invent details to make it longer.
tags: 5 to {tag_max} short search keywords in {lang}, lowercase, singular, most important first, no duplicates, no full sentences (examples: {examples}).";

/// A file of the user with a question or a system prompt: empty lines and those that begin with # are left out.
pub fn of_file(text: &str) -> String {
    let lines = text.lines().map(str::trim_end).filter(|line| {
        let start = line.trim_start();
        !start.is_empty() && !start.starts_with('#')
    });
    filled(&lines.collect::<Vec<_>>().join("\n"))
}

fn filled(text: &str) -> String {
    text.replace("{lang}", "English")
        .replace("{tag_max}", &TAGS.to_string())
        .replace("{desc_max}", &LONGEST.to_string())
        .replace("{desc_len}", &ASKED.to_string())
        .replace("{examples}", "dog, beach, sunset, birthday, mountain, car")
}

/// `own`: the text of the user's file instead of the first part.
pub fn question(own: Option<&str>) -> String {
    let core = own.map(of_file).filter(|text| !text.is_empty()).unwrap_or_else(|| filled(CORE));
    let list = |all: &[&str]| all.join(", ");
    [
        core,
        "quality: the technical quality of the photo as a photo: good (sharp, well exposed), ok (usable with small flaws) or poor (clearly failed: very blurry, much too dark or bright, accidental shot).".into(),
        format!("issues: the clearly visible technical problems, only from this list: {}; an empty list if there is none. Do not guess: list a problem only when it is obvious.", list(&ISSUES)),
        format!("categories: 1 to 5 categories that clearly fit, only from this list: {} (indoor or outdoor and day or night only when clear; landmark: a famous sight; group_photo: three or more people posing).", list(&CATEGORIES)),
        "kind: what the image is: photo (a camera photo), screenshot, document (a photographed or scanned paper), receipt (a bill, receipt or invoice), meme, drawing (drawing, painting, graphic) or other.".into(),
        "people: how many people are clearly visible (0 if none; count faces and bodies, not posters or statues).".into(),
        "text: the clearly readable text in the image (signs, titles, documents), at most 200 characters, in its original language; an empty string if there is none. Never copy numbers of ID cards, bank cards or passwords – write [hidden] instead.".into(),
        format!("sensitive: personal data visible in the image, only from this list: {} (an identity card, passport or driving licence; a bank card; another document with personal data such as a contract, medical paper or tax form); an empty list if there is none.", list(&SENSITIVE)),
        "location: only if a famous landmark or a clearly readable place name shows where the photo was taken (e.g. Grand Canyon, Las Vegas Strip, Eiffel Tower, Lake Balaton), its name in the usual international or English form, with the city or region if certain; otherwise an empty string. Never guess from vague scenery.".into(),
    ]
    .join("\n")
}

pub fn schema() -> Value {
    let one_of = |all: &[&str]| json!({ "type": "string", "enum": all });
    let some_of = |all: &[&str]| json!({ "type": "array", "items": one_of(all) });
    let text = json!({ "type": "string" });
    // (The services in the internet want to be told that there is nothing else.)
    json!({
        "type": "object",
        "additionalProperties": false,
        "required": ["title", "description", "tags", "quality", "issues", "categories", "kind", "people", "text",
            "sensitive", "location"],
        "properties": {
            "title": text,
            "description": text,
            "tags": { "type": "array", "items": text },
            "quality": one_of(&QUALITY),
            "issues": some_of(&ISSUES),
            "categories": some_of(&CATEGORIES),
            "kind": one_of(&KINDS),
            "people": { "type": "integer" },
            "text": text,
            "sensitive": some_of(&SENSITIVE),
            "location": text,
        },
    })
}

/// The room for picture, question and answer in tokens. Always the same for one size of the pictures: another one would
/// load the model anew. (At least what the script takes.)
pub fn context(side: u32) -> usize {
    let pixels = if side == 0 { 6000 * 4000 } else { side as usize * side as usize };
    (pixels / (28 * 28) + 1600 + ANSWER).next_multiple_of(4096).clamp(8192, 65536)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_question_and_its_form() {
        let usual = question(None);
        assert!(!usual.contains('{') && usual.contains("at most about 1000 characters"), "{usual}");
        let form = schema();
        for name in form["required"].as_array().unwrap() {
            let name = name.as_str().unwrap();
            assert!(usual.contains(&format!("\n{name}: ")) && form["properties"][name].is_object(), "{name}");
        }
        let own = question(Some("# mine\n\nOnly the {lang} name of the animal.\r\n"));
        assert!(own.starts_with("Only the English name of the animal.\nquality: "));
        assert_eq!((context(1024), context(2048)), (8192, 8192));
        assert!(context(4096) > 20_000 && context(0) <= 65536);
    }
}
