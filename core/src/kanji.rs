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

/// A note with kanji, its fields as plain text.
struct KanjiNote {
    nid: i64,
    notetype_id: i64,
    sort_idx: usize,
    fields: Vec<String>,
}

/// The field of each note type that holds the word being learned.
///
/// That is the sort field when it carries kanji on at least half of the
/// type's notes. Many shared decks sort by a number or by the reading in
/// kana, though (Core 2000 by its index, a course deck by the kana). Then
/// it is the field in which kanji first turn up on most notes: the word
/// comes before its example sentence.
fn word_fields(notes: &[KanjiNote]) -> HashMap<i64, usize> {
    #[derive(Default)]
    struct Count {
        notes: u32,
        in_sort: u32,
        first: HashMap<usize, u32>,
    }
    let mut counts: HashMap<i64, Count> = HashMap::new();
    let mut out: HashMap<i64, usize> = HashMap::new();
    for note in notes {
        out.insert(note.notetype_id, note.sort_idx);
        let Some(first) = note.fields.iter().position(|f| f.chars().any(is_kanji)) else {
            continue;
        };
        let count = counts.entry(note.notetype_id).or_default();
        count.notes += 1;
        if note.fields.get(note.sort_idx).is_some_and(|f| f.chars().any(is_kanji)) {
            count.in_sort += 1;
        }
        *count.first.entry(first).or_default() += 1;
    }
    for (notetype_id, count) in counts {
        if count.in_sort * 2 >= count.notes {
            continue;
        }
        // most notes first, then the earlier field
        let best = count.first.into_iter().max_by_key(|&(idx, n)| (n, std::cmp::Reverse(idx)));
        if let Some((idx, _)) = best {
            out.insert(notetype_id, idx);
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
    /// searched (example sentences included); otherwise only the field that
    /// holds the word being learned (see [`word_fields`]).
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

        // First pass: the notes with kanji, as plain text. Fields without
        // kanji stay empty, except the sort field, which names the note.
        let mut sort_fields: HashMap<i64, usize> = HashMap::new();
        let mut notes: Vec<KanjiNote> = Vec::new();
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
            let mut fields = Vec::with_capacity(note.fields.len());
            for (i, raw) in note.fields.iter().enumerate() {
                fields.push(if i == sort_idx || raw.chars().any(is_kanji) {
                    self.plain_text(raw)?
                } else {
                    String::new()
                });
            }
            notes.push(KanjiNote {
                nid,
                notetype_id: note.notetype_id,
                sort_idx,
                fields,
            });
        }
        let word_idx = word_fields(&notes);

        let mut index: HashMap<char, usize> = HashMap::new();
        let mut stats: Vec<KanjiStat> = Vec::new();
        let mut interval_sums: Vec<u64> = Vec::new();

        for note in notes {
            let field = |i: usize| note.fields.get(i).map(String::as_str).unwrap_or("");
            let word = field(word_idx[&note.notetype_id]);
            let found = if all_fields {
                kanji_in(&note.fields.join("\n"))
            } else {
                kanji_in(word)
            };
            if found.is_empty() {
                continue;
            }
            // The sort field names the note, unless it is only a number.
            let name = field(note.sort_idx);
            let name = if name.chars().any(char::is_alphabetic) { name } else { word };
            let nid = note.nid;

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

            let short: String = name.chars().take(MAX_WORD_CHARS).collect();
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
