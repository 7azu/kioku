//! Building blocks for creating decks from data: note types, decks and
//! notes that can be found again by a key.

use anki::services::CardsService;
use anki::services::DecksService;
use anki::services::SchedulerService;
use anki::services::NotetypesService;
use anki::services::SearchService;
use anki_proto::notetypes as pb;
use serde::Deserialize;

use crate::Error;
use crate::Result;
use crate::Store;

#[derive(Debug, Clone, Deserialize)]
pub struct TemplateSpec {
    pub name: String,
    pub front: String,
    pub back: String,
}

/// A note type as a deck generator describes it.
#[derive(Debug, Clone, Deserialize)]
pub struct NotetypeSpec {
    pub name: String,
    pub fields: Vec<String>,
    pub templates: Vec<TemplateSpec>,
    pub css: String,
}

fn template(spec: &TemplateSpec) -> pb::notetype::Template {
    pb::notetype::Template {
        name: spec.name.clone(),
        config: Some(pb::notetype::template::Config {
            q_format: spec.front.clone(),
            a_format: spec.back.clone(),
            ..Default::default()
        }),
        ..Default::default()
    }
}

impl Store {
    /// Id of the note type with this name. It is created if missing; an
    /// existing one keeps its fields and gets the templates and CSS of `spec`
    /// (cards of a template that `spec` no longer has are deleted).
    /// Fails if a type of that name exists with other fields, rather than
    /// reshaping notes someone else made.
    pub fn ensure_notetype(&mut self, spec: &NotetypeSpec) -> Result<i64> {
        let existing = NotetypesService::get_notetype_names(self.col())?
            .entries
            .into_iter()
            .find(|e| e.name == spec.name);
        let Some(entry) = existing else {
            let notetype = pb::Notetype {
                name: spec.name.clone(),
                config: Some(pb::notetype::Config {
                    css: spec.css.clone(),
                    ..Default::default()
                }),
                fields: spec
                    .fields
                    .iter()
                    .map(|name| pb::notetype::Field {
                        name: name.clone(),
                        config: Some(Default::default()),
                        ..Default::default()
                    })
                    .collect(),
                templates: spec.templates.iter().map(template).collect(),
                ..Default::default()
            };
            return Ok(NotetypesService::add_notetype(self.col(), notetype)?.id);
        };

        let mut notetype = NotetypesService::get_notetype(self.col(), pb::NotetypeId { ntid: entry.id })?;
        // reverse cards add a field and a card type of their own; both stay
        let fields: Vec<&str> = notetype
            .fields
            .iter()
            .map(|f| f.name.as_str())
            .filter(|name| *name != crate::REVERSE_FIELD)
            .collect();
        if fields != spec.fields.iter().map(String::as_str).collect::<Vec<_>>() {
            return Err(Error::other(format!(
                "The note type “{}” already exists with other fields.",
                spec.name
            )));
        }
        // Templates are matched by name: one that is no longer described is
        // removed together with its cards, a new one gets cards for all notes.
        let reverse = notetype.templates.iter().find(|t| t.name == crate::REVERSE_TEMPLATE).cloned();
        let mut changed = notetype.templates.len() != spec.templates.len() + usize::from(reverse.is_some());
        let mut templates = Vec::with_capacity(spec.templates.len() + 1);
        for want in &spec.templates {
            match notetype.templates.iter().find(|t| t.name == want.name) {
                Some(have) => {
                    let mut have = have.clone();
                    let config = have.config.get_or_insert_with(Default::default);
                    if config.q_format != want.front || config.a_format != want.back {
                        config.q_format = want.front.clone();
                        config.a_format = want.back.clone();
                        changed = true;
                    }
                    templates.push(have);
                }
                None => {
                    templates.push(template(want));
                    changed = true;
                }
            }
        }
        templates.extend(reverse);
        notetype.templates = templates;
        let config = notetype.config.get_or_insert_with(Default::default);
        // the styles of the reverse card follow the described ones
        let own = config.css.find("\n.kioku-rev").map(|at| config.css[at..].to_string()).unwrap_or_default();
        if config.css != format!("{}{own}", spec.css) {
            config.css = format!("{}{own}", spec.css);
            changed = true;
        }
        if changed {
            let _ = NotetypesService::update_notetype(self.col(), notetype)?;
        }
        Ok(entry.id)
    }

    /// Id of the deck with this full name (`A::B`), created with its parents
    /// if it does not exist yet.
    pub fn ensure_deck(&mut self, name: &str) -> Result<i64> {
        let found = DecksService::get_deck_id_by_name(self.col(), name.to_string().into());
        match found {
            Ok(id) if id.did != 0 => Ok(id.did),
            _ => self.create_deck(name),
        }
    }

    /// Ids of the notes matching an Anki search.
    pub fn find_notes(&mut self, search: &str) -> Result<Vec<i64>> {
        let out = SearchService::search_notes(
            self.col(),
            anki_proto::search::SearchRequest {
                search: search.to_string(),
                order: Some(anki_proto::search::SortOrder {
                    value: Some(anki_proto::search::sort_order::Value::None(
                        anki_proto::generic::Empty {},
                    )),
                }),
            },
        )?;
        Ok(out.ids)
    }

    /// Shuffles the new cards matching an Anki search among the queue
    /// positions they already hold, so groups of cards added one after the
    /// other stay in their order but come in random order within. Returns
    /// how many cards were shuffled.
    pub fn shuffle_new(&mut self, search: &str) -> Result<usize> {
        let out = SearchService::search_cards(
            self.col(),
            anki_proto::search::SearchRequest {
                search: format!("({search}) is:new"),
                order: Some(anki_proto::search::SortOrder {
                    value: Some(anki_proto::search::sort_order::Value::Custom("c.due asc".into())),
                }),
            },
        )?;
        let Some(&first) = out.ids.first() else {
            return Ok(0);
        };
        let start = CardsService::get_card(self.col(), anki_proto::cards::CardId { cid: first })?.due;
        let _ = SchedulerService::sort_cards(
            self.col(),
            anki_proto::scheduler::SortCardsRequest {
                card_ids: out.ids.clone(),
                starting_from: start.max(0) as u32,
                step_size: 1,
                randomize: true,
                shift_existing: false,
            },
        )?;
        Ok(out.ids.len())
    }
}
