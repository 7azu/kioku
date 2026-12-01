//! Which kanji appear on the cards, and how well they are known.

use std::collections::HashMap;

use anki::services::CardRenderingService;
use anki::services::NotesService;
use anki::services::NotetypesService;
use anki::services::SearchService;
use anki::services::StatsService;
use anki_proto::stats::revlog_entry::ReviewKind;
use serde::Serialize;

use crate::Result;
use crate::Store;

const MAX_WORDS: usize = 6;
const MAX_WORD_CHARS: usize = 14;

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct KanjiStat {
    pub kanji: String,
    pub notes: u32,
    pub cards: u32,
    /// Cards that were answered at least once.
    pub seen_cards: u32,
    /// Answers on those cards by button: Again, Hard, Good, Easy.
    pub buttons: [u32; 4],
    /// Mean interval in days of the seen cards.
    pub avg_interval_days: f32,
    /// Unix seconds of the first answer on any of the cards.
    pub first_seen: Option<i64>,
    /// A few words (sort fields) that contain the kanji.
    pub words: Vec<String>,
}

/// CJK unified ideographs, including extension A and the compatibility block.
pub fn is_kanji(c: char) -> bool {
    matches!(c, '\u{4e00}'..='\u{9fff}' | '\u{3400}'..='\u{4dbf}' | '\u{f900}'..='\u{faff}')
}

/// Distinct kanji of a text, in order of appearance.
pub fn kanji_in(text: &str) -> Vec<char> {
    let mut out = Vec::new();
    for c in text.chars().filter(|c| is_kanji(*c)) {
        if !out.contains(&c) {
            out.push(c);
        }
    }
    out
}

/// What the cards of one note contribute to each kanji on it.
#[derive(Default)]
struct NoteTotals {
    cards: u32,
    seen_cards: u32,
    buttons: [u32; 4],
    interval_sum: u64,
    first_seen: Option<i64>,
}

impl Store {
    pub(crate) fn plain_text(&mut self, html: &str) -> Result<String> {
        let text = CardRenderingService::strip_av_tags(self.col(), html.to_string().into())?.val;
        let text = anki::text::strip_html(&text);
        Ok(anki::text::decode_entities(&text).trim().to_string())
    }

    /// Statistics per kanji. With `all_fields` every field of a note is
    /// searched (example sentences included); otherwise only the field the
    /// note is sorted by, which is the word being learned.
    ///
    /// Kanji that were studied come first, in the order they were first met;
    /// the others follow in the order their notes were added.
    pub fn kanji_grid(&mut self, all_fields: bool) -> Result<Vec<KanjiStat>> {
        let mut note_ids = SearchService::search_notes(
            self.col(),
            anki_proto::search::SearchRequest {
                search: String::new(),
                order: Some(anki_proto::search::SortOrder {
                    value: Some(anki_proto::search::sort_order::Value::None(
                        anki_proto::generic::Empty {},
                    )),
                }),
            },
        )?
        .ids;
        note_ids.sort_unstable();

        let mut sort_fields: HashMap<i64, usize> = HashMap::new();
        let mut index: HashMap<char, usize> = HashMap::new();
        let mut stats: Vec<KanjiStat> = Vec::new();
        let mut interval_sums: Vec<u64> = Vec::new();

        for nid in note_ids {
            let note = NotesService::get_note(self.col(), anki_proto::notes::NoteId { nid })?;
            // cheap check first: most notes of a mixed collection have no kanji
            if !note.fields.iter().any(|f| f.chars().any(is_kanji)) {
                continue;
            }
            let sort_idx = match sort_fields.get(&note.notetype_id) {
                Some(idx) => *idx,
                None => {
                    let notetype = NotetypesService::get_notetype(
                        self.col(),
                        anki_proto::notetypes::NotetypeId {
                            ntid: note.notetype_id,
                        },
                    )?;
                    let idx = notetype.config.map(|c| c.sort_field_idx as usize).unwrap_or(0);
                    sort_fields.insert(note.notetype_id, idx);
                    idx
                }
            };
            let word = self.plain_text(note.fields.get(sort_idx).map(String::as_str).unwrap_or(""))?;
            let searched = if all_fields {
                self.plain_text(&note.fields.join("\n"))?
            } else {
                word.clone()
            };
            let found = kanji_in(&searched);
            if found.is_empty() {
                continue;
            }

            let mut totals = NoteTotals::default();
            let card_ids = NotesService::cards_of_note(self.col(), anki_proto::notes::NoteId { nid })?.cids;
            for cid in card_ids {
                let card = StatsService::card_stats(self.col(), anki_proto::cards::CardId { cid })?;
                totals.cards += 1;
                let mut answered = false;
                for entry in &card.revlog {
                    let rated = matches!(
                        ReviewKind::try_from(entry.review_kind),
                        Ok(ReviewKind::Learning | ReviewKind::Review | ReviewKind::Relearning | ReviewKind::Filtered)
                    );
                    if rated && (1..=4).contains(&entry.button_chosen) {
                        totals.buttons[entry.button_chosen as usize - 1] += 1;
                        answered = true;
                    }
                }
                if answered {
                    totals.seen_cards += 1;
                    totals.interval_sum += card.interval as u64;
                    totals.first_seen = match (totals.first_seen, card.first_review) {
                        (Some(a), Some(b)) => Some(a.min(b)),
                        (a, b) => a.or(b),
                    };
                }
            }

            let short: String = word.chars().take(MAX_WORD_CHARS).collect();
            for c in found {
                let at = *index.entry(c).or_insert_with(|| {
                    stats.push(KanjiStat {
                        kanji: c.to_string(),
                        ..Default::default()
                    });
                    interval_sums.push(0);
                    stats.len() - 1
                });
                let stat = &mut stats[at];
                stat.notes += 1;
                stat.cards += totals.cards;
                stat.seen_cards += totals.seen_cards;
                for (sum, n) in stat.buttons.iter_mut().zip(totals.buttons) {
                    *sum += n;
                }
                interval_sums[at] += totals.interval_sum;
                stat.first_seen = match (stat.first_seen, totals.first_seen) {
                    (Some(a), Some(b)) => Some(a.min(b)),
                    (a, b) => a.or(b),
                };
                if stat.words.len() < MAX_WORDS && !short.is_empty() && !stat.words.contains(&short) {
                    stat.words.push(short.clone());
                }
            }
        }

        for (stat, sum) in stats.iter_mut().zip(interval_sums) {
            if stat.seen_cards > 0 {
                stat.avg_interval_days = sum as f32 / stat.seen_cards as f32;
            }
        }
        // Stable sort: unseen kanji keep the order in which their notes were added.
        stats.sort_by_key(|s| (s.first_seen.is_none(), s.first_seen.unwrap_or(0)));
        Ok(stats)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_kanji_once_and_in_order() {
        assert_eq!(kanji_in("日本語の日本"), vec!['日', '本', '語']);
        assert_eq!(kanji_in("ひらがな カタカナ abc 123 々"), Vec::<char>::new());
        assert_eq!(kanji_in("食[た]べる"), vec!['食']);
    }
}
