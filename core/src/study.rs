use std::sync::LazyLock;

use anki::services::CardRenderingService;
use anki::services::CardsService;
use anki::services::CollectionService;
use anki::services::DeckConfigService;
use anki::services::DecksService;
use anki::services::NotesService;
use anki::services::NotetypesService;
use anki::services::SchedulerService;
use anki::search::JoinSearches;
use anki::search::Negated;
use anki::search::SearchBuilder;
use anki::search::SearchNode;
use anki::search::SortMode;
use anki::search::StateKind;
use anki::timestamp::TimestampMillis;
use anki_proto::card_rendering as rp;
use anki_proto::scheduler as sp;
use regex::Captures;
use regex::Regex;
use serde::Deserialize;
use serde::Serialize;

use crate::Error;
use crate::Result;
use crate::Store;

static PLAY_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\[anki:play:([qa]):(\d+)\]").unwrap());
static TYPE_TAG: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[\[type:(.+?)\]\]").unwrap());
static BREAKS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(\n|<br ?/?>|</?div>)+").unwrap());

/// Placeholder the interface swaps for the typed-answer comparison.
pub const TYPE_ANSWER_SLOT: &str = r#"<div id="kioku-typeans"></div>"#;

pub(crate) struct Current {
    card_id: i64,
    note_id: i64,
    /// `None` in free practice: the card is shown but cannot be rated.
    states: Option<sp::SchedulingStates>,
    /// Expected text for a "type in the answer" card.
    type_expected: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum QueueKind {
    New,
    Learning,
    Review,
}

#[derive(Debug, Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QueueCounts {
    pub new: u32,
    pub learning: u32,
    pub review: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StudyCard {
    pub card_id: i64,
    pub note_id: i64,
    pub deck_name: String,
    /// 0-based index of the card template, for the `card1`, `card2` … class.
    pub template_idx: u32,
    pub question: String,
    pub answer: String,
    pub css: String,
    /// Media files referenced by `[sound:…]` on each side; `None` entries are
    /// tags that are not plain files (text to speech).
    pub question_audio: Vec<Option<String>>,
    pub answer_audio: Vec<Option<String>>,
    pub autoplay: bool,
    pub types_answer: bool,
    pub queue: QueueKind,
    pub counts: QueueCounts,
    /// Next interval for Again, Hard, Good, Easy.
    pub intervals: [String; 4],
    pub flag: u32,
    /// Upper bound for the recorded answer time.
    pub max_answer_secs: u32,
}

/// A card shown in free practice: both sides, nothing about scheduling.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PracticeCard {
    pub card_id: i64,
    pub note_id: i64,
    pub deck_name: String,
    pub template_idx: u32,
    pub question: String,
    pub answer: String,
    pub css: String,
    pub question_audio: Vec<Option<String>>,
    pub answer_audio: Vec<Option<String>>,
    pub autoplay: bool,
    pub types_answer: bool,
    pub flag: u32,
}

/// Both sides of a card as the card frame shows them, with what its deck
/// says about showing it.
struct Face {
    deck_name: String,
    question: String,
    answer: String,
    css: String,
    question_audio: Vec<Option<String>>,
    answer_audio: Vec<Option<String>>,
    type_expected: Option<String>,
    autoplay: bool,
    max_answer_secs: u32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Congrats {
    pub learn_remaining: u32,
    pub secs_until_next_learn: u32,
    pub review_remaining: bool,
    pub new_remaining: bool,
    pub have_buried: bool,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UndoState {
    /// Name of the action that was just undone or redone, if any.
    pub operation: String,
    /// Name of the action "undo" would revert next; empty if none.
    pub undo: String,
    pub redo: String,
}

#[derive(Debug, Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum CardAction {
    BuryCard,
    BuryNote,
    SuspendCard,
    SuspendNote,
}

pub(crate) fn nodes_to_html(nodes: Vec<rp::RenderedTemplateNode>) -> String {
    nodes
        .into_iter()
        .filter_map(|n| match n.value {
            Some(rp::rendered_template_node::Value::Text(t)) => Some(t),
            _ => None,
        })
        .collect()
}

/// Drop `[[type:…]]` markers where typing makes no sense (previews).
pub(crate) fn strip_type_tags(html: &str) -> String {
    TYPE_TAG.replace_all(html, "").into_owned()
}

fn audio_button(side: &str, idx: &str) -> String {
    format!(
        r#"<button type="button" class="kioku-audio" data-side="{side}" data-idx="{idx}" aria-label="Audio"><svg viewBox="0 0 24 24" width="18" height="18"><path d="M8 5.5v13l11-6.5z" fill="currentColor"/></svg></button>"#
    )
}

fn strip_isolates(s: &str) -> String {
    s.chars()
        .filter(|c| !matches!(c, '\u{2068}' | '\u{2069}'))
        .collect()
}

impl Store {
    /// Select the deck to study.
    pub fn start_study(&mut self, deck_id: i64) -> Result<()> {
        self.current = None;
        let _ = DecksService::set_current_deck(self.col(), anki_proto::decks::DeckId { did: deck_id })?;
        Ok(())
    }

    /// The next card of the current deck, or `None` when nothing is left.
    pub fn next_card(&mut self) -> Result<Option<StudyCard>> {
        self.current = None;
        let queue = SchedulerService::get_queued_cards(
            self.col(),
            sp::GetQueuedCardsRequest {
                fetch_limit: 1,
                intraday_learning_only: false,
            },
        )?;
        let counts = QueueCounts {
            new: queue.new_count,
            learning: queue.learning_count,
            review: queue.review_count,
        };
        let Some(queued) = queue.cards.into_iter().next() else {
            return Ok(None);
        };
        let card = queued.card.ok_or_else(|| Error::other("queued card without card"))?;
        let states = queued
            .states
            .ok_or_else(|| Error::other("queued card without states"))?;
        let kind = match sp::queued_cards::Queue::try_from(queued.queue) {
            Ok(sp::queued_cards::Queue::New) => QueueKind::New,
            Ok(sp::queued_cards::Queue::Learning) => QueueKind::Learning,
            _ => QueueKind::Review,
        };

        let face = self.face(&card)?;

        let labels = SchedulerService::describe_next_states(self.col(), states.clone())?.vals;
        let mut intervals: [String; 4] = Default::default();
        for (slot, label) in intervals.iter_mut().zip(labels) {
            *slot = strip_isolates(&label);
        }

        self.current = Some(Current {
            card_id: card.id,
            note_id: card.note_id,
            states: Some(states),
            type_expected: face.type_expected.clone(),
        });

        Ok(Some(StudyCard {
            card_id: card.id,
            note_id: card.note_id,
            deck_name: face.deck_name,
            template_idx: card.template_idx,
            question: face.question,
            answer: face.answer,
            css: face.css,
            question_audio: face.question_audio,
            answer_audio: face.answer_audio,
            autoplay: face.autoplay,
            types_answer: face.type_expected.is_some(),
            queue: kind,
            counts,
            intervals,
            flag: card.flags,
            max_answer_secs: face.max_answer_secs,
        }))
    }

    /// Another day's worth of new cards, today, for the given decks: each of
    /// them and its subdecks forgets how many new cards were studied today, so
    /// it lets its daily number through once more. The decks above them make
    /// room for the cards this frees, so a folder shows them as due too. Only
    /// today's counters change; tomorrow starts as it always does.
    ///
    /// Returns how many new cards the given decks now have due, each studied
    /// on its own. Studied through a folder, the folder's other subdecks
    /// could take some of that room, so a session for chosen decks should go
    /// through them one by one.
    pub fn more_new(&mut self, decks: Vec<i64>) -> Result<u32> {
        self.current = None;
        fn subtree(node: &crate::DeckNode, out: &mut Vec<i64>) {
            for child in &node.children {
                subtree(child, out);
            }
            out.push(node.id);
        }
        let before = self.deck_tree()?;
        let chosen: std::collections::BTreeSet<i64> = decks.iter().copied().collect();
        // top to deck; a deck below another chosen one is covered by that one
        let paths: Vec<Vec<&crate::DeckNode>> = chosen
            .iter()
            .filter_map(|id| crate::decks::path_to(&before, *id))
            .filter(|path| !path[..path.len() - 1].iter().any(|above| decks.contains(&above.id)))
            .collect();

        // Subdecks first: where the limits of parent decks apply, giving a
        // subdeck its cards back takes them off its parents as well, and what
        // is then left on a parent is read afresh.
        for path in &paths {
            let mut ids = vec![];
            subtree(path[path.len() - 1], &mut ids);
            for did in ids {
                let studied = self.new_studied_today(did)?;
                if studied > 0 {
                    self.extend_new_limit(did, studied)?;
                }
            }
        }

        // What each deck above has to let through on top of what it did:
        // (level, id, due before) -> cards freed below it.
        let freed_tree = self.deck_tree()?;
        let mut above: std::collections::BTreeMap<(std::cmp::Reverse<u32>, i64, u32), u32> = Default::default();
        let mut due = 0;
        for path in &paths {
            let deck = path[path.len() - 1];
            let now = crate::decks::find_deck(&freed_tree, deck.id).map_or(0, |d| d.new_count);
            let freed = now.saturating_sub(deck.new_count);
            due += now;
            for parent in &path[..path.len() - 1] {
                *above
                    .entry((std::cmp::Reverse(parent.level), parent.id, parent.new_count))
                    .or_default() += freed;
            }
        }
        for ((_, did, due_before), freed) in above {
            let room = self.new_limit(did)? as i64 - self.new_studied_today(did)? as i64;
            let missing = (due_before + freed) as i64 - room;
            if missing > 0 {
                self.extend_new_limit(did, missing as i32)?;
            }
        }
        Ok(due)
    }

    fn new_studied_today(&mut self, deck_id: i64) -> Result<i32> {
        Ok(SchedulerService::counts_for_deck_today(self.col(), anki_proto::decks::DeckId { did: deck_id })?.new)
    }

    fn extend_new_limit(&mut self, deck_id: i64, by: i32) -> Result<()> {
        SchedulerService::extend_limits(
            self.col(),
            sp::ExtendLimitsRequest {
                deck_id,
                new_delta: by,
                review_delta: 0,
            },
        )?;
        Ok(())
    }

    /// New cards a deck lets through per day: its limit for today if one is
    /// set, else its own limit, else its preset's.
    pub(crate) fn new_limit(&mut self, deck_id: i64) -> Result<u32> {
        let all = DeckConfigService::get_deck_configs_for_update(
            self.col(),
            anki_proto::decks::DeckId { did: deck_id },
        )?;
        let current = all.current_deck.unwrap_or_default();
        let limits = current.limits.unwrap_or_default();
        if let (true, Some(today)) = (limits.new_today_active, limits.new_today) {
            return Ok(today);
        }
        if let Some(own) = limits.new {
            return Ok(own);
        }
        Ok(all
            .all_config
            .into_iter()
            .filter_map(|c| c.config)
            .find(|c| c.id == current.config_id)
            .and_then(|c| c.config)
            .map_or(0, |c| c.new_per_day))
    }

    /// The cards lying directly in the given decks (`None`: in any deck) that
    /// have been studied before and are not suspended: what free practice
    /// goes through. In no particular order.
    pub fn practice_cards(&mut self, decks: Option<Vec<i64>>) -> Result<Vec<i64>> {
        let mut search = SearchBuilder::all([
            SearchNode::State(StateKind::New).negated(),
            SearchNode::State(StateKind::Suspended).negated(),
        ]);
        if let Some(decks) = decks {
            if decks.is_empty() {
                return Ok(vec![]);
            }
            let ids: Vec<String> = decks.iter().map(|id| id.to_string()).collect();
            search = search.and(SearchNode::DeckIdsWithoutChildren(ids.join(",")));
        }
        let ids = self.col().search_cards(search, SortMode::NoOrder)?;
        Ok(ids.into_iter().map(|id| id.0).collect())
    }

    /// A card for free practice. Showing it writes nothing, and it cannot be
    /// rated, so its scheduling stays exactly as it is.
    pub fn practice_card(&mut self, card_id: i64) -> Result<PracticeCard> {
        self.current = None;
        let card = CardsService::get_card(self.col(), anki_proto::cards::CardId { cid: card_id })?;
        let face = self.face(&card)?;
        self.current = Some(Current {
            card_id: card.id,
            note_id: card.note_id,
            states: None,
            type_expected: face.type_expected.clone(),
        });
        Ok(PracticeCard {
            card_id: card.id,
            note_id: card.note_id,
            deck_name: face.deck_name,
            template_idx: card.template_idx,
            question: face.question,
            answer: face.answer,
            css: face.css,
            question_audio: face.question_audio,
            answer_audio: face.answer_audio,
            autoplay: face.autoplay,
            types_answer: face.type_expected.is_some(),
            flag: card.flags,
        })
    }

    fn face(&mut self, card: &anki_proto::cards::Card) -> Result<Face> {
        let rendered = CardRenderingService::render_existing_card(
            self.col(),
            rp::RenderExistingCardRequest {
                card_id: card.id,
                browser: false,
                partial_render: false,
            },
        )?;
        let (question, question_audio) =
            self.prepare_side(nodes_to_html(rendered.question_nodes), true)?;
        let (answer, answer_audio) = self.prepare_side(nodes_to_html(rendered.answer_nodes), false)?;

        let type_expected = self.type_answer_expected(&question, card)?;
        let types_answer = type_expected.is_some();
        let question = TYPE_TAG
            .replace_all(&question, |_: &Captures| {
                if types_answer {
                    r#"<input type="text" id="typeans" autocomplete="off" autocapitalize="off" spellcheck="false">"#
                } else {
                    ""
                }
            })
            .into_owned();
        let answer = TYPE_TAG
            .replace_all(&answer, |_: &Captures| if types_answer { TYPE_ANSWER_SLOT } else { "" })
            .into_owned();

        let home_deck = if card.original_deck_id != 0 {
            card.original_deck_id
        } else {
            card.deck_id
        };
        let deck = DecksService::get_deck(self.col(), anki_proto::decks::DeckId { did: card.deck_id })?;
        let config = self.deck_config_for(home_deck)?;

        Ok(Face {
            deck_name: deck.name,
            question,
            answer,
            css: rendered.css,
            question_audio,
            answer_audio,
            type_expected,
            autoplay: !config.disable_autoplay,
            max_answer_secs: config.cap_answer_time_to_secs.max(1),
        })
    }

    /// Replace `[sound:…]` tags with play buttons and list the files.
    pub(crate) fn prepare_side(&mut self, html: String, question_side: bool) -> Result<(String, Vec<Option<String>>)> {
        let out = CardRenderingService::extract_av_tags(
            self.col(),
            rp::ExtractAvTagsRequest {
                text: html,
                question_side,
            },
        )?;
        let files = out
            .av_tags
            .into_iter()
            .map(|tag| match tag.value {
                Some(rp::av_tag::Value::SoundOrVideo(name)) => Some(name),
                _ => None,
            })
            .collect();
        let html = PLAY_TAG
            .replace_all(&out.text, |c: &Captures| audio_button(&c[1], &c[2]))
            .into_owned();
        Ok((html, files))
    }

    /// For a card with `[[type:Field]]`, the text the user is expected to type.
    fn type_answer_expected(
        &mut self,
        question: &str,
        card: &anki_proto::cards::Card,
    ) -> Result<Option<String>> {
        let Some(spec) = TYPE_TAG.captures(question).map(|c| c[1].to_string()) else {
            return Ok(None);
        };
        let (cloze, field) = match spec.strip_prefix("cloze:") {
            Some(rest) => (true, rest),
            None => (false, spec.as_str()),
        };
        let field = field.strip_prefix("nc:").unwrap_or(field);

        let note = NotesService::get_note(self.col(), anki_proto::notes::NoteId { nid: card.note_id })?;
        let notetype = NotetypesService::get_notetype(
            self.col(),
            anki_proto::notetypes::NotetypeId {
                ntid: note.notetype_id,
            },
        )?;
        let Some(idx) = notetype.fields.iter().position(|f| f.name == field) else {
            return Ok(None);
        };
        let mut text = note.fields.get(idx).cloned().unwrap_or_default();
        if cloze {
            text = CardRenderingService::extract_cloze_for_typing(
                self.col(),
                rp::ExtractClozeForTypingRequest {
                    text,
                    ordinal: card.template_idx + 1,
                },
            )?
            .val;
        }
        let text = CardRenderingService::strip_av_tags(self.col(), text.into())?.val;
        let text = BREAKS.replace_all(&text, " ");
        let text = anki::text::strip_html(&text);
        let text = anki::text::decode_entities(&text);
        Ok(Some(text.replace('\u{a0}', " ").trim().to_string()))
    }

    /// HTML comparing what was typed against the expected answer.
    pub fn compare_typed(&mut self, provided: &str) -> Result<String> {
        let Some(expected) = self.current.as_ref().and_then(|c| c.type_expected.clone()) else {
            return Ok(String::new());
        };
        Ok(CardRenderingService::compare_answer(
            self.col(),
            rp::CompareAnswerRequest {
                expected,
                provided: provided.to_string(),
                combining: true,
            },
        )?
        .val)
    }

    fn deck_config_for(&mut self, deck_id: i64) -> Result<anki_proto::deck_config::deck_config::Config> {
        let deck = DecksService::get_deck(self.col(), anki_proto::decks::DeckId { did: deck_id })?;
        let config_id = match deck.kind {
            Some(anki_proto::decks::deck::Kind::Normal(normal)) => normal.config_id,
            _ => 1,
        };
        let config = DeckConfigService::get_deck_config(
            self.col(),
            anki_proto::deck_config::DeckConfigId { dcid: config_id },
        )?;
        Ok(config.config.unwrap_or_default())
    }

    /// Rate the current card: 1 = Again, 2 = Hard, 3 = Good, 4 = Easy.
    pub fn answer_card(&mut self, card_id: i64, rating: u8, millis_taken: u32) -> Result<()> {
        let current = self
            .current
            .take()
            .filter(|c| c.card_id == card_id)
            .ok_or_else(|| Error::other("It is no longer this card's turn."))?;
        let states = current
            .states
            .ok_or_else(|| Error::other("Free practice does not rate cards."))?;
        let (new_state, rating) = match rating {
            1 => (states.again, sp::card_answer::Rating::Again),
            2 => (states.hard, sp::card_answer::Rating::Hard),
            3 => (states.good, sp::card_answer::Rating::Good),
            4 => (states.easy, sp::card_answer::Rating::Easy),
            other => return Err(Error::other(format!("unknown rating {other}"))),
        };
        let _ = SchedulerService::answer_card(
            self.col(),
            sp::CardAnswer {
                card_id,
                current_state: states.current,
                new_state,
                rating: rating as i32,
                answered_at_millis: TimestampMillis::now().0,
                milliseconds_taken: millis_taken,
            },
        )?;
        Ok(())
    }

    /// Bury or suspend the card that is currently shown.
    pub fn act_on_current(&mut self, action: CardAction) -> Result<()> {
        let current = self
            .current
            .take()
            .ok_or_else(|| Error::other("No card is active."))?;
        use sp::bury_or_suspend_cards_request::Mode;
        let (card_ids, note_ids, mode) = match action {
            CardAction::BuryCard => (vec![current.card_id], vec![], Mode::BuryUser),
            CardAction::BuryNote => (vec![], vec![current.note_id], Mode::BuryUser),
            CardAction::SuspendCard => (vec![current.card_id], vec![], Mode::Suspend),
            CardAction::SuspendNote => (vec![], vec![current.note_id], Mode::Suspend),
        };
        let _ = SchedulerService::bury_or_suspend_cards(
            self.col(),
            sp::BuryOrSuspendCardsRequest {
                card_ids,
                note_ids,
                mode: mode as i32,
            },
        )?;
        Ok(())
    }

    pub fn set_flag(&mut self, card_ids: Vec<i64>, flag: u32) -> Result<()> {
        let _ = CardsService::set_flag(
            self.col(),
            anki_proto::cards::SetFlagRequest { card_ids, flag },
        )?;
        Ok(())
    }

    pub fn suspend_cards(&mut self, card_ids: Vec<i64>) -> Result<()> {
        let _ = SchedulerService::bury_or_suspend_cards(
            self.col(),
            sp::BuryOrSuspendCardsRequest {
                card_ids,
                note_ids: vec![],
                mode: sp::bury_or_suspend_cards_request::Mode::Suspend as i32,
            },
        )?;
        Ok(())
    }

    /// Bring suspended or buried cards back.
    pub fn restore_cards(&mut self, card_ids: Vec<i64>) -> Result<()> {
        let _ = SchedulerService::restore_buried_and_suspended_cards(
            self.col(),
            anki_proto::cards::CardIds { cids: card_ids },
        )?;
        Ok(())
    }

    /// State of the current deck once the queue is empty.
    pub fn congrats(&mut self) -> Result<Congrats> {
        let info = SchedulerService::congrats_info(self.col())?;
        Ok(Congrats {
            learn_remaining: info.learn_remaining,
            secs_until_next_learn: info.secs_until_next_learn,
            review_remaining: info.review_remaining,
            new_remaining: info.new_remaining,
            have_buried: info.have_sched_buried || info.have_user_buried,
        })
    }

    pub fn unbury_deck(&mut self, deck_id: i64) -> Result<()> {
        let _ = SchedulerService::unbury_deck(
            self.col(),
            sp::UnburyDeckRequest {
                deck_id,
                mode: sp::unbury_deck_request::Mode::All as i32,
            },
        )?;
        Ok(())
    }

    pub fn undo_state(&mut self) -> Result<UndoState> {
        let status = CollectionService::get_undo_status(self.col())?;
        Ok(UndoState {
            operation: String::new(),
            undo: status.undo,
            redo: status.redo,
        })
    }

    pub fn undo(&mut self) -> Result<UndoState> {
        self.current = None;
        let out = CollectionService::undo(self.col())?;
        Ok(undo_state(out))
    }

    pub fn redo(&mut self) -> Result<UndoState> {
        self.current = None;
        let out = CollectionService::redo(self.col())?;
        Ok(undo_state(out))
    }
}

fn undo_state(out: anki_proto::collection::OpChangesAfterUndo) -> UndoState {
    let status = out.new_status.unwrap_or_default();
    UndoState {
        operation: out.operation,
        undo: status.undo,
        redo: status.redo,
    }
}
