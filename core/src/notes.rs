use anki::services::NotesService;
use anki::services::NotetypesService;
use anki_proto::notes as pb;
use serde::Deserialize;
use serde::Serialize;

use crate::Error;
use crate::Result;
use crate::Store;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NotetypeName {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FieldInfo {
    pub name: String,
    pub rtl: bool,
    pub plain_text: bool,
    pub sticky: bool,
}

/// A note together with what the editor needs to know about its type.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteView {
    /// 0 for a note that has not been added yet.
    pub id: i64,
    pub notetype_id: i64,
    pub notetype_name: String,
    pub is_cloze: bool,
    pub field_info: Vec<FieldInfo>,
    pub fields: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NoteInput {
    pub id: i64,
    pub notetype_id: i64,
    pub fields: Vec<String>,
    pub tags: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AddingDefaults {
    pub deck_id: i64,
    pub notetype_id: i64,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FieldsCheck {
    Ok,
    Empty,
    Duplicate,
    MissingCloze,
    NotetypeNotCloze,
    FieldNotCloze,
}

impl Store {
    pub fn notetype_names(&mut self) -> Result<Vec<NotetypeName>> {
        let names = NotetypesService::get_notetype_names(self.col())?;
        Ok(names
            .entries
            .into_iter()
            .map(|e| NotetypeName {
                id: e.id,
                name: e.name,
            })
            .collect())
    }

    pub fn adding_defaults(&mut self) -> Result<AddingDefaults> {
        let out = NotesService::defaults_for_adding(
            self.col(),
            pb::DefaultsForAddingRequest {
                home_deck_of_current_review_card: 0,
            },
        )?;
        Ok(AddingDefaults {
            deck_id: out.deck_id,
            notetype_id: out.notetype_id,
        })
    }

    fn note_view(&mut self, note: pb::Note) -> Result<NoteView> {
        let notetype = NotetypesService::get_notetype(
            self.col(),
            anki_proto::notetypes::NotetypeId {
                ntid: note.notetype_id,
            },
        )?;
        let is_cloze = notetype.config.as_ref().is_some_and(|c| {
            c.kind == anki_proto::notetypes::notetype::config::Kind::Cloze as i32
        });
        // the field that switches the reverse card on is kept out of the editor
        let mut note = note;
        let mut shown = notetype.fields;
        if shown.last().is_some_and(|f| f.name == crate::REVERSE_FIELD) && note.fields.len() == shown.len() {
            shown.pop();
            note.fields.pop();
        }
        Ok(NoteView {
            id: note.id,
            notetype_id: note.notetype_id,
            notetype_name: notetype.name,
            is_cloze,
            field_info: shown
                .into_iter()
                .map(|f| {
                    let config = f.config.unwrap_or_default();
                    FieldInfo {
                        name: f.name,
                        rtl: config.rtl,
                        plain_text: config.plain_text,
                        sticky: config.sticky,
                    }
                })
                .collect(),
            fields: note.fields,
            tags: note.tags,
        })
    }

    /// An empty note of the given type, ready for the editor.
    pub fn new_note(&mut self, notetype_id: i64) -> Result<NoteView> {
        let note = NotesService::new_note(
            self.col(),
            anki_proto::notetypes::NotetypeId { ntid: notetype_id },
        )?;
        self.note_view(note)
    }

    pub fn get_note(&mut self, note_id: i64) -> Result<NoteView> {
        let note = NotesService::get_note(self.col(), pb::NoteId { nid: note_id })?;
        self.note_view(note)
    }

    fn has_reverse_field(&mut self, notetype_id: i64) -> Result<bool> {
        let notetype =
            NotetypesService::get_notetype(self.col(), anki_proto::notetypes::NotetypeId { ntid: notetype_id })?;
        Ok(notetype.fields.last().is_some_and(|f| f.name == crate::REVERSE_FIELD))
    }

    fn to_proto(&mut self, input: NoteInput) -> Result<pb::Note> {
        let mut note = if input.id == 0 {
            NotesService::new_note(
                self.col(),
                anki_proto::notetypes::NotetypeId {
                    ntid: input.notetype_id,
                },
            )?
        } else {
            NotesService::get_note(self.col(), pb::NoteId { nid: input.id })?
        };
        let mut fields = input.fields;
        // the field that switches the reverse card on is not shown or
        // described anywhere; it keeps what it holds
        if fields.len() + 1 == note.fields.len() && self.has_reverse_field(note.notetype_id)? {
            fields.push(note.fields.last().cloned().unwrap_or_default());
        }
        if note.fields.len() != fields.len() {
            return Err(Error::other("The fields do not match the note type."));
        }
        note.fields = fields;
        note.tags = input.tags;
        Ok(note)
    }

    pub fn check_note(&mut self, input: NoteInput) -> Result<FieldsCheck> {
        use pb::note_fields_check_response::State;
        let note = self.to_proto(input)?;
        let out = NotesService::note_fields_check(self.col(), note)?;
        Ok(match State::try_from(out.state) {
            Ok(State::Empty) => FieldsCheck::Empty,
            Ok(State::Duplicate) => FieldsCheck::Duplicate,
            Ok(State::MissingCloze) => FieldsCheck::MissingCloze,
            Ok(State::NotetypeNotCloze) => FieldsCheck::NotetypeNotCloze,
            Ok(State::FieldNotCloze) => FieldsCheck::FieldNotCloze,
            _ => FieldsCheck::Ok,
        })
    }

    /// Add a note to a deck and return its id.
    pub fn add_note(&mut self, input: NoteInput, deck_id: i64) -> Result<i64> {
        let note = self.to_proto(NoteInput { id: 0, ..input })?;
        let out = NotesService::add_note(
            self.col(),
            pb::AddNoteRequest {
                note: Some(note),
                deck_id,
            },
        )?;
        Ok(out.note_id)
    }

    pub fn update_note(&mut self, input: NoteInput) -> Result<()> {
        if input.id == 0 {
            return Err(Error::other("This note has not been added yet."));
        }
        let note = self.to_proto(input)?;
        let _ = NotesService::update_notes(
            self.col(),
            pb::UpdateNotesRequest {
                notes: vec![note],
                skip_undo_entry: false,
            },
        )?;
        Ok(())
    }

    /// Delete the notes that own the given cards, with all their cards.
    pub fn remove_notes_of_cards(&mut self, card_ids: Vec<i64>) -> Result<u32> {
        self.current = None;
        let out = NotesService::remove_notes(
            self.col(),
            pb::RemoveNotesRequest {
                note_ids: vec![],
                card_ids,
            },
        )?;
        Ok(out.count)
    }
}
