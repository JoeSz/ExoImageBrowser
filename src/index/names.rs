// Looking for file names on the disk itself: in folders the index does not know (yet). Only what the name and the path tell
// can be found that way: words, ext:, folder:, media:.

use super::query::{self, Field, Term};
use super::words::{self, fold};
use super::{endings, is_left_out};
use crate::decode;
use crate::dirs::{self, Entry};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// So often it tells what there is so far.
const PAUSE: Duration = Duration::from_millis(500);
/// More that are only similar help nobody.
const MOST_SIMILAR: usize = 300;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Named {
    pub files: Vec<Entry>,
    /// Only similar: for the case that nothing fits exactly. They come at the end.
    pub similar: Vec<Entry>,
    pub done: bool,
}

/// How many letters may be wrong in a word of this length.
fn wrong(letters: usize) -> usize {
    match letters {
        0..=3 => 0,
        4..=7 => 1,
        _ => 2,
    }
}

/// Whether a word of the text begins like this one, but for a letter or two that are wrong, missing, too many or have changed
/// places. Both are folded already.
pub fn similar(word: &str, text: &str) -> bool {
    let word: Vec<char> = word.chars().collect();
    let most = wrong(word.len());
    if most == 0 {
        return false;
    }
    text.split(|c: char| !c.is_alphanumeric())
        .filter(|other| other.len() + most >= word.len())
        .any(|other| apart(&word, other, most))
}

/// Line after line: the way from the word so far to every beginning of the other one.
fn apart(word: &[char], other: &str, most: usize) -> bool {
    let other: Vec<char> = other.chars().take(word.len() + most).collect();
    let (mut before, mut last): (Vec<usize>, Vec<usize>) = (vec![], (0..=other.len()).collect());
    for (i, c) in word.iter().enumerate() {
        let mut line = vec![i + 1];
        for (j, d) in other.iter().enumerate() {
            let mut best = (last[j] + usize::from(c != d)).min(last[j + 1] + 1).min(line[j] + 1);
            if i > 0 && j > 0 && *c == other[j - 1] && word[i - 1] == *d {
                best = best.min(before[j - 1] + 1);
            }
            line.push(best);
        }
        (before, last) = (last, line);
    }
    last.into_iter().min().is_some_and(|least| least <= most)
}

/// Whether there is a word in the search that may be written wrong.
pub fn has_words(terms: &[Term]) -> bool {
    terms.iter().any(|term| term.field.is_none() && !term.not && wrong(term.value.chars().count()) > 0)
}

/// The conditions like in the index: every word; of a field any value; nothing with a minus.
fn fits(terms: &[Term], file: &Path, name: &str, also_similar: bool) -> bool {
    let one = |term: &Term| {
        let value = fold(&term.value);
        match term.field {
            None => name.contains(&value) || (also_similar && !term.not && similar(&value, name)),
            Some(Field::Folder) => fold(&file.parent().unwrap_or(file).to_string_lossy()).contains(&value),
            Some(Field::Ending) => {
                let own = fold(&file.extension().unwrap_or_default().to_string_lossy());
                endings(value.trim_start_matches('.')).contains(&own.as_str())
            }
            Some(Field::Media) => match words::codes(&term.value, query::codes_of(Field::Media)).first() {
                Some(code) => decode::is_video(file) == (*code == "video"),
                None => false,
            },
            Some(_) => false,
        }
    };
    terms.iter().all(|term| match term.field {
        _ if term.not => !one(term),
        None => one(term),
        field => terms.iter().any(|other| other.field == field && !other.not && one(other)),
    })
}

/// Goes through the folder and everything below. `go_on`: it is still wanted.
pub fn look(
    folder: &Path,
    text: &str,
    exclude: &[String],
    go_on: impl Fn() -> bool,
    mut tell: impl FnMut(Named),
) {
    let terms = query::parse(text);
    let words = has_words(&terms);
    let mut found = Named::default();
    let mut told = (Instant::now(), 0);
    let mut todo: Vec<PathBuf> = vec![folder.to_path_buf()];
    while let Some(dir) = todo.pop() {
        if !go_on() {
            return;
        }
        // (One that cannot be read has nothing to show.)
        let Ok(listing) = dirs::list(&dir, decode::is_shown) else { continue };
        // (Not through links: they may lead in a circle.)
        let inside = listing.folders.into_iter().rev();
        todo.extend(inside.filter(|inside| !is_left_out(inside, exclude) && !inside.is_symlink()));
        for file in listing.files {
            let name = fold(&file.path.strip_prefix(folder).unwrap_or(&file.path).to_string_lossy());
            if fits(&terms, &file.path, &name, false) {
                found.files.push(file);
            } else if words && found.similar.len() < MOST_SIMILAR && fits(&terms, &file.path, &name, true) {
                found.similar.push(file);
            }
        }
        if told.1 < found.files.len() && told.0.elapsed() > PAUSE {
            tell(Named { files: found.files.clone(), ..Named::default() });
            told = (Instant::now(), found.files.len());
        }
    }
    found.done = true;
    tell(found);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::testing::Temp;

    #[test]
    fn a_letter_or_two_may_be_wrong() {
        for (word, text) in [
            ("balatn", "img balaton 2024"),
            ("prak", "a parkban"),
            ("tengrpart", "tengerparton.jpg"),
            ("naplemnte", "2024/naplementek"),
            ("parkk", "park"),
        ] {
            assert!(similar(word, text), "{word} in {text}");
        }
        for (word, text) in [("park", "kert"), ("tó", "ta"), ("balaton", "ballon"), ("img_1", "")] {
            assert!(!similar(word, text), "{word} in {text}");
        }
    }

    fn found(folder: &Path, text: &str) -> (Vec<String>, Vec<String>) {
        let mut last = Named::default();
        look(folder, text, &["@eaDir".to_string()], || true, |named| last = named);
        assert!(last.done);
        let names = |files: &[Entry]| files.iter().map(Entry::name).collect();
        (names(&last.files), names(&last.similar))
    }

    #[test]
    fn names_are_found_without_an_index() {
        let dir = Temp::new();
        for name in [
            "Kép a Parkban.jpg",
            "x/városipark.png",
            "x/tó.jpg",
            "x/y/film.mp4",
            "x/park.txt",
            "@eaDir/park.jpg",
        ] {
            dir.file(name, b"x");
        }
        let exact = |text: &str| found(dir.root(), text).0;
        assert_eq!(exact("park"), ["Kép a Parkban.jpg", "városipark.png"]);
        assert_eq!(exact("kep PARK"), ["Kép a Parkban.jpg"]);
        assert_eq!(exact("park -varosi"), ["Kép a Parkban.jpg"]);
        assert_eq!(exact("x/ ext:jpg ext:mp4"), ["tó.jpg", "film.mp4"]);
        assert_eq!((exact("media:video").len(), exact("").len()), (1, 4));
        // What only the index could know fits none; and similar ones are told apart.
        assert_eq!(found(dir.root(), "park stars:4"), (vec![], vec![]));
        assert_eq!(found(dir.root(), "prak"), (vec![], vec!["Kép a Parkban.jpg".to_string()]));
        look(dir.root(), "park", &[], || false, |_| panic!("nobody wants it any more"));
    }
}
