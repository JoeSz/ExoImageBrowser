// What a model has said about an encrypted picture. For all others it stands in the database; here nobody may read it there, so all of it is
// written into the picture itself, which is encrypted again: title, description and tags where they stand in every picture, and the rest (the
// text on the picture, the second language, the place) in a field of our own. That field also says which of the texts are those of the
// model: what the user has written instead stays.

use super::goals::{self, Gone, Rights};
use super::store::Store;
use crate::fields::Written;
use crate::index::{described_in, Described};
use crate::sealed;
use rusqlite::params;
use std::path::Path;

/// Letters of the text on a picture; a JPEG file has no more than 64 KB for all of its notes.
const LONGEST: usize = 6000;

/// None: no model has said anything, or the field is damaged.
pub fn said(written: &Written) -> Option<Described> {
    serde_json::from_str(&written.said).ok()
}

/// From the store (in the memory) into the picture. Nothing happens if all of it stands there already. Waits: about two seconds.
pub fn write(store: &mut Store, path: &Path, rights: &Rights) -> Result<(), String> {
    let text = |error: rusqlite::Error| error.to_string();
    let db = store.db();
    let mut new = described_in(db, path).ok_or("nothing is known about it")?;
    if let Some((end, _)) = new.text.char_indices().nth(LONGEST) {
        new.text.truncate(end);
    }
    let before = sealed::known(path).and_then(|known| said(&known.written));
    if before.as_ref() == Some(&new) {
        return Ok(());
    }
    let before = before.unwrap_or_default();
    db.execute(
        "UPDATE photos SET file_tags = ?2, file_title = ?3, file_desc = ?4 WHERE path = ?1",
        params![
            path.to_str(),
            [before.tags, before.tags2].concat().join(";"),
            before.title,
            before.description
        ],
    )
    .map_err(text)?;
    let row = goals::of_one(db, path).map_err(text)?.ok_or("nothing is known about it")?;
    let new = serde_json::to_string(&new).map_err(|error| error.to_string())?;
    match goals::to_file(db, &row, rights, Some(new)).map_err(text)? {
        Gone::Failed(why) => Err(why),
        _ => Ok(()),
    }
}
