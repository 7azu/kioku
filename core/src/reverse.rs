//! Reverse cards: a deck studied the other way round.
//!
//! The note types of the deck get one more card type, "Reverse". It asks with
//! fields the user picks (as a rule those of the answer side) and answers
//! with the whole card. A marker field switches it on note by note, so only
//! the notes of the chosen deck get such cards. The new cards live in a deck
//! of their own, "<deck> (reverse)", with the same subdecks and limits, and
//! are scheduled on their own.

use std::sync::LazyLock;

use anki::search::JoinSearches;
use anki::search::SearchBuilder;
use anki::search::SearchNode;
use anki::search::SortMode;
use anki::search::TemplateKind;
use anki::services::CardsService;
use anki::services::DecksService;
use anki::services::NotesService;
use anki::services::NotetypesService;
use anki_proto::notetypes as pb;
use regex::Regex;
use serde::Deserialize;
use serde::Serialize;

use crate::DeckNode;
use crate::Error;
use crate::Result;
use crate::Store;

/// Field that switches the reverse card of a note on; always the last one.
pub const REVERSE_FIELD: &str = "Reverse";
/// Name of the card type this adds.
pub const REVERSE_TEMPLATE: &str = "Reverse";
const REVERSE_CSS: &str =
    "\n.kioku-rev { font-size: 28px; margin: 0.5em 0; }\n.kioku-rev:first-child { margin-top: 28px; }\n.kioku-rev ~ .kioku-rev { font-size: 20px; opacity: 0.8; }\n";

/// `{{Field}}`, `{{#Field}}`, `{{furigana:Field}}` …: the whole reference and
/// the field name.
static FIELD_REF: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\{\{\s*([#^/]?)\s*((?:[\w-]+:)*)([^{}:]+?)\s*\}\}").unwrap());
static ANSWER_LINE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#"(?i)<hr\s+id\s*=\s*["']?answer["']?\s*/?>"#).unwrap());
static TYPE_REF: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\{\{\s*type:[^{}]*\}\}").unwrap());
const SPECIAL: [&str; 8] = ["FrontSide", "Tags", "Type", "Deck", "Subdeck", "Card", "CardFlag", "CardID"];

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseField {
    pub name: String,
    /// What the field holds in one of the deck's notes, as plain text.
    pub sample: String,
    /// Proposed for the question of the reverse card.
    pub suggested: bool,
}

/// A note type used in a deck, with what its reverse card could ask with.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseType {
    pub notetype_id: i64,
    pub name: String,
    /// Notes of this type in the deck and its subdecks.
    pub notes: u32,
    /// The type already has a reverse card type; `suggested` shows its fields.
    pub exists: bool,
    pub fields: Vec<ReverseField>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseChoice {
    pub notetype_id: i64,
    /// Fields the reverse card asks with, in the order of the note type.
    pub fields: Vec<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReverseResult {
    /// Reverse cards that are new with this call.
    pub cards: u32,
    /// Full name of the deck they are in.
    pub deck: String,
}

/// Names of the fields a template side refers to, in order, without repeats.
fn fields_in(format: &str) -> Vec<String> {
    let mut out: Vec<String> = vec![];
    for c in FIELD_REF.captures_iter(format) {
        let name = c[3].to_string();
        if !SPECIAL.contains(&name.as_str()) && !out.contains(&name) {
            out.push(name);
        }
    }
    out
}

/// Runs of text that would give a question away if they showed up on the
/// other side: words of four letters and more, and any two non-ASCII
/// characters in a row (kana, kanji).
fn telling_parts(text: &str) -> Vec<String> {
    let mut out = vec![];
    let mut run = String::new();
    let mut ascii = true;
    let mut flush = |run: &mut String, ascii: bool| {
        let enough = if ascii { run.chars().count() >= 4 } else { run.chars().count() >= 2 };
        if enough {
            out.push(run.to_lowercase());
        }
        run.clear();
    };
    for ch in text.chars() {
        let part_of_word = ch.is_alphanumeric();
        if !part_of_word || (ch.is_ascii() != ascii && !run.is_empty()) {
            flush(&mut run, ascii);
        }
        if part_of_word {
            ascii = ch.is_ascii();
            run.push(ch);
        }
    }
    flush(&mut run, ascii);
    out
}

fn base_template(notetype: &pb::Notetype) -> Option<&pb::notetype::Template> {
    notetype.templates.iter().find(|t| t.name != REVERSE_TEMPLATE)
}

fn subtree<'a>(node: &'a DeckNode, out: &mut Vec<&'a DeckNode>) {
    out.push(node);
    for child in &node.children {
        subtree(child, out);
    }
}

impl Store {
    fn notes_of_type_in(&mut self, deck_id: i64, notetype_id: i64) -> Result<Vec<i64>> {
        let search = SearchBuilder::from(SearchNode::from_deck_id(deck_id, true))
            .and(SearchNode::NotetypeId(notetype_id.into()));
        Ok(self.col().search_notes(search, SortMode::NoOrder)?.into_iter().map(|id| id.0).collect())
    }

    /// The note types of a deck (with its subdecks) that can get reverse
    /// cards, each with a proposal for what to ask with.
    pub fn reverse_plan(&mut self, deck_id: i64) -> Result<Vec<ReverseType>> {
        let names = NotetypesService::get_notetype_names(self.col())?.entries;
        let mut out = vec![];
        for entry in names {
            let mut notes = self.notes_of_type_in(deck_id, entry.id)?;
            if notes.is_empty() {
                continue;
            }
            notes.sort_unstable();
            let notetype = NotetypesService::get_notetype(self.col(), pb::NotetypeId { ntid: entry.id })?;
            let cloze = notetype.config.as_ref().is_some_and(|c| c.kind == pb::notetype::config::Kind::Cloze as i32);
            let Some(base) = base_template(&notetype).and_then(|t| t.config.as_ref()) else {
                continue;
            };
            if cloze {
                continue;
            }
            let sample = NotesService::get_note(self.col(), anki_proto::notes::NoteId { nid: notes[0] })?;
            let mut texts = vec![];
            for field in &sample.fields {
                texts.push(self.plain_text(field)?);
            }

            let current = notetype
                .templates
                .iter()
                .find(|t| t.name == REVERSE_TEMPLATE)
                .and_then(|t| t.config.as_ref())
                .map(|c| fields_in(&c.q_format));
            // what the card asks with now, and what only its answer adds
            let asked = fields_in(&base.q_format);
            let answer = ANSWER_LINE.split(&base.a_format).last().unwrap_or_default().to_string();
            let answered: Vec<String> = fields_in(&answer).into_iter().filter(|f| !asked.contains(f)).collect();
            let mut telling = vec![];
            for (field, text) in notetype.fields.iter().zip(&texts) {
                if asked.contains(&field.name) {
                    telling.extend(telling_parts(text));
                }
            }

            let fields = notetype
                .fields
                .iter()
                .zip(&texts)
                .filter(|(field, _)| field.name != REVERSE_FIELD)
                .map(|(field, text)| {
                    let lower = text.to_lowercase();
                    let suggested = match &current {
                        Some(now) => now.contains(&field.name),
                        None => {
                            answered.contains(&field.name)
                                && text.chars().any(char::is_alphabetic)
                                && !telling.iter().any(|part| lower.contains(part))
                        }
                    };
                    ReverseField {
                        name: field.name.clone(),
                        sample: text.chars().take(90).collect(),
                        suggested,
                    }
                })
                .collect();
            out.push(ReverseType {
                notetype_id: entry.id,
                name: entry.name,
                notes: notes.len() as u32,
                exists: current.is_some(),
                fields,
            });
        }
        Ok(out)
    }

    /// Give the notes of a deck (with its subdecks) reverse cards that ask
    /// with the chosen fields, and put those cards into "<deck> (reverse)".
    /// Calling it again changes what the cards ask with and takes in notes
    /// that came later; cards that exist keep their scheduling.
    pub fn add_reverse(&mut self, deck_id: i64, choices: Vec<ReverseChoice>) -> Result<ReverseResult> {
        self.current = None;
        let tree = self.deck_tree()?;
        let root = crate::decks::find_deck(&tree, deck_id).ok_or_else(|| Error::other("Deck not found."))?;
        let mut decks = vec![];
        subtree(root, &mut decks);
        let mirror = |path: &str| format!("{} (reverse){}", root.path, &path[root.path.len()..]);
        // A folder above that lets through exactly what its decks add up to
        // goes on doing so once the reverse deck stands next to this one.
        let parent = crate::decks::path_to(&tree, deck_id).and_then(|p| p.iter().rev().nth(1).map(|d| d.id));
        let mut keeps_sum = None;
        if let Some(parent) = parent {
            let own = self.deck_options(parent)?.deck_new_limit;
            let sum: u32 = self.subdeck_limits(parent)?.iter().map(|l| l.new_per_day).sum();
            if own == Some(sum) {
                keeps_sum = Some((parent, sum));
            }
        }

        let mut ords = vec![];
        for choice in choices.iter().filter(|c| !c.fields.is_empty()) {
            let mut notetype =
                NotetypesService::get_notetype(self.col(), pb::NotetypeId { ntid: choice.notetype_id })?;
            let base = base_template(&notetype)
                .and_then(|t| t.config.clone())
                .ok_or_else(|| Error::other("This note type has no card to reverse."))?;
            let known: Vec<&str> = notetype.fields.iter().map(|f| f.name.as_str()).collect();
            if let Some(unknown) = choice.fields.iter().find(|f| !known.contains(&f.as_str()) || *f == REVERSE_FIELD) {
                return Err(Error::other(format!("The note type has no field “{unknown}”.")));
            }

            // question: the chosen fields, each shown the way the card shows it elsewhere
            let both = format!("{}{}", base.q_format, base.a_format);
            let mut question = format!("{{{{#{REVERSE_FIELD}}}}}");
            for field in notetype.fields.iter().filter(|f| choice.fields.contains(&f.name)) {
                let name = &field.name;
                let shown = FIELD_REF
                    .captures_iter(&both)
                    .find(|c| c[1].is_empty() && &c[3] == name.as_str() && !c[2].starts_with("type:"))
                    .map_or_else(|| format!("{{{{{name}}}}}"), |c| c[0].to_string());
                question.push_str(&format!(
                    "{{{{#{name}}}}}<div class=\"kioku-rev\">{shown}</div>{{{{/{name}}}}}"
                ));
            }
            question.push_str(&format!("{{{{/{REVERSE_FIELD}}}}}"));
            // answer: the whole card as it is, below the question
            let whole = base.a_format.replace("{{FrontSide}}", &base.q_format);
            let whole = ANSWER_LINE.replace_all(&whole, "<hr>");
            let whole = TYPE_REF.replace_all(&whole, "");
            let answer = format!("{{{{FrontSide}}}}<hr id=answer>{whole}");

            if !notetype.fields.iter().any(|f| f.name == REVERSE_FIELD) {
                notetype.fields.push(pb::notetype::Field {
                    name: REVERSE_FIELD.to_string(),
                    config: Some(Default::default()),
                    ..Default::default()
                });
            }
            match notetype.templates.iter_mut().find(|t| t.name == REVERSE_TEMPLATE) {
                Some(have) => {
                    let config = have.config.get_or_insert_with(Default::default);
                    config.q_format = question;
                    config.a_format = answer;
                }
                None => notetype.templates.push(pb::notetype::Template {
                    name: REVERSE_TEMPLATE.to_string(),
                    config: Some(pb::notetype::template::Config {
                        q_format: question,
                        a_format: answer,
                        ..Default::default()
                    }),
                    ..Default::default()
                }),
            }
            let config = notetype.config.get_or_insert_with(Default::default);
            if !config.css.contains(".kioku-rev") {
                config.css.push_str(REVERSE_CSS);
            }
            let _ = NotetypesService::update_notetype(self.col(), notetype)?;

            // switch it on for the notes of this deck; saving them makes the cards
            let notetype =
                NotetypesService::get_notetype(self.col(), pb::NotetypeId { ntid: choice.notetype_id })?;
            let marker = notetype.fields.iter().position(|f| f.name == REVERSE_FIELD).unwrap_or(0);
            let ord = notetype.templates.iter().position(|t| t.name == REVERSE_TEMPLATE).unwrap_or(0);
            let mut changed = vec![];
            for nid in self.notes_of_type_in(deck_id, choice.notetype_id)? {
                let mut note = NotesService::get_note(self.col(), anki_proto::notes::NoteId { nid })?;
                if note.fields.get(marker).is_some_and(|f| f.is_empty()) {
                    note.fields[marker] = "1".to_string();
                    changed.push(note);
                }
            }
            if !changed.is_empty() {
                let _ = NotesService::update_notes(
                    self.col(),
                    anki_proto::notes::UpdateNotesRequest {
                        notes: changed,
                        skip_undo_entry: true,
                    },
                )?;
            }
            ords.push((choice.notetype_id, ord as u16));
        }

        // The reverse deck mirrors the deck: same subdecks, presets and limits.
        let mut cards = 0;
        for deck in decks {
            let name = mirror(&deck.path);
            let existing = DecksService::get_deck_id_by_name(self.col(), name.clone().into())
                .map(|id| id.did)
                .unwrap_or(0);
            let target = if existing != 0 {
                existing
            } else {
                let id = self.create_deck(&name)?;
                let options = self.deck_options(deck.id)?;
                self.use_preset(id, &options.preset_name, false)?;
                if options.deck_new_limit.is_some() {
                    self.set_new_limit(id, options.deck_new_limit)?;
                }
                if let (true, Some((parent, sum))) = (deck.id == root.id, keeps_sum) {
                    let added = self.new_limit(id)?;
                    self.set_new_limit(parent, Some(sum + added))?;
                }
                id
            };
            let mut found = vec![];
            for (notetype_id, ord) in &ords {
                let search = SearchBuilder::from(SearchNode::DeckIdsWithoutChildren(deck.id.to_string()))
                    .and(SearchNode::NotetypeId((*notetype_id).into()))
                    .and(SearchNode::CardTemplate(TemplateKind::Ordinal(*ord)));
                found.extend(self.col().search_cards(search, SortMode::NoOrder)?.into_iter().map(|id| id.0));
            }
            if !found.is_empty() {
                cards += found.len() as u32;
                let _ = CardsService::set_deck(
                    self.col(),
                    anki_proto::cards::SetDeckRequest {
                        card_ids: found,
                        deck_id: target,
                    },
                )?;
            }
        }
        Ok(ReverseResult {
            cards,
            deck: mirror(&root.path),
        })
    }
}
