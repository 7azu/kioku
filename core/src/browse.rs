use anki::services::CardRenderingService;
use anki::services::CardsService;
use anki::services::SearchService;
use anki::services::StatsService;
use anki_proto::search as pb;
use serde::Serialize;

use crate::Result;
use crate::Store;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BrowseRow {
    pub card_id: i64,
    /// One text per entry of [`crate::BROWSER_COLUMNS`].
    pub cells: Vec<String>,
    /// `default`, `marked`, `suspended`, `buried` or `flag1` … `flag7`.
    pub state: &'static str,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardPreview {
    pub card_id: i64,
    pub note_id: i64,
    pub template_idx: u32,
    pub question: String,
    pub answer: String,
    pub css: String,
    pub question_audio: Vec<Option<String>>,
    pub answer_audio: Vec<Option<String>>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReviewEntry {
    pub time: i64,
    /// 0 learning, 1 review, 2 relearning, 3 filtered, 4 manual, 5 rescheduled.
    pub kind: i32,
    pub button: u32,
    pub interval_secs: u32,
    pub taken_secs: f32,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CardInfo {
    pub card_id: i64,
    pub note_id: i64,
    pub deck: String,
    pub notetype: String,
    pub card_type: String,
    pub added: i64,
    pub first_review: Option<i64>,
    pub latest_review: Option<i64>,
    pub due_date: Option<i64>,
    pub due_position: Option<i32>,
    pub interval_days: u32,
    pub ease_permille: u32,
    pub reviews: u32,
    pub lapses: u32,
    pub average_secs: f32,
    pub total_secs: f32,
    pub stability: Option<f32>,
    pub difficulty: Option<f32>,
    pub retrievability: Option<f32>,
    pub history: Vec<ReviewEntry>,
}

fn row_state(color: i32) -> &'static str {
    use pb::browser_row::Color;
    match Color::try_from(color).unwrap_or(Color::Default) {
        Color::Default => "default",
        Color::Marked => "marked",
        Color::Suspended => "suspended",
        Color::Buried => "buried",
        Color::FlagRed => "flag1",
        Color::FlagOrange => "flag2",
        Color::FlagGreen => "flag3",
        Color::FlagBlue => "flag4",
        Color::FlagPink => "flag5",
        Color::FlagTurquoise => "flag6",
        Color::FlagPurple => "flag7",
    }
}

impl Store {
    /// Ids of all cards matching an Anki search string. `sort_column` is one
    /// of Anki's column ids; without it, the newest notes come first.
    pub fn search_cards(
        &mut self,
        query: &str,
        sort_column: Option<String>,
        reverse: bool,
    ) -> Result<Vec<i64>> {
        let builtin = match sort_column {
            Some(column) => pb::sort_order::Builtin { column, reverse },
            None => pb::sort_order::Builtin {
                column: "noteCrt".into(),
                reverse: true,
            },
        };
        let out = SearchService::search_cards(
            self.col(),
            pb::SearchRequest {
                search: query.to_string(),
                order: Some(pb::SortOrder {
                    value: Some(pb::sort_order::Value::Builtin(builtin)),
                }),
            },
        )?;
        Ok(out.ids)
    }

    /// Table rows for the given cards. Cards that vanished in the meantime
    /// are skipped.
    pub fn browser_rows(&mut self, card_ids: Vec<i64>) -> Result<Vec<BrowseRow>> {
        let mut rows = Vec::with_capacity(card_ids.len());
        for card_id in card_ids {
            let Ok(row) = SearchService::browser_row_for_id(self.col(), card_id.into()) else {
                continue;
            };
            rows.push(BrowseRow {
                card_id,
                cells: row.cells.into_iter().map(|c| c.text).collect(),
                state: row_state(row.color),
            });
        }
        Ok(rows)
    }

    pub fn preview_card(&mut self, card_id: i64) -> Result<CardPreview> {
        let card = CardsService::get_card(self.col(), anki_proto::cards::CardId { cid: card_id })?;
        let rendered = CardRenderingService::render_existing_card(
            self.col(),
            anki_proto::card_rendering::RenderExistingCardRequest {
                card_id,
                browser: false,
                partial_render: false,
            },
        )?;
        let (question, question_audio) =
            self.prepare_side(crate::study::nodes_to_html(rendered.question_nodes), true)?;
        let (answer, answer_audio) =
            self.prepare_side(crate::study::nodes_to_html(rendered.answer_nodes), false)?;
        Ok(CardPreview {
            card_id,
            note_id: card.note_id,
            template_idx: card.template_idx,
            question: crate::study::strip_type_tags(&question),
            answer: crate::study::strip_type_tags(&answer),
            css: rendered.css,
            question_audio,
            answer_audio,
        })
    }

    pub fn card_info(&mut self, card_id: i64) -> Result<CardInfo> {
        let s = StatsService::card_stats(self.col(), anki_proto::cards::CardId { cid: card_id })?;
        Ok(CardInfo {
            card_id: s.card_id,
            note_id: s.note_id,
            deck: s.deck,
            notetype: s.notetype,
            card_type: s.card_type,
            added: s.added,
            first_review: s.first_review,
            latest_review: s.latest_review,
            due_date: s.due_date,
            due_position: s.due_position,
            interval_days: s.interval,
            ease_permille: s.ease,
            reviews: s.reviews,
            lapses: s.lapses,
            average_secs: s.average_secs,
            total_secs: s.total_secs,
            stability: s.memory_state.map(|m| m.stability),
            difficulty: s.memory_state.map(|m| m.difficulty),
            retrievability: s.fsrs_retrievability,
            history: s
                .revlog
                .into_iter()
                .map(|e| ReviewEntry {
                    time: e.time,
                    kind: e.review_kind,
                    button: e.button_chosen,
                    interval_secs: e.interval,
                    taken_secs: e.taken_secs,
                })
                .collect(),
        })
    }
}
