//! Builds a course deck from a JSON file of cards, one subdeck per lesson:
//! `cargo run -p kioku-core --example course_deck -- <data dir> <cards.json> <parent deck>`
//!
//! Running it again updates cards that changed and adds new ones; nothing is
//! duplicated and learning progress stays, because every card carries a key.
//!
//! Words and sentences are asked from German to Japanese only: that is what
//! the course tests, and it keeps the deck at one card per note. The first
//! run also gives the course its own study preset, so its daily pace does not
//! depend on (or starve) the other decks in the same folder.
use std::collections::BTreeMap;

use kioku_core::NoteInput;
use kioku_core::NotetypeSpec;
use kioku_core::Store;
use kioku_core::TemplateSpec;
use serde::Deserialize;

#[derive(Deserialize)]
struct Course {
    /// Lesson number -> title.
    lessons: BTreeMap<u32, String>,
    cards: Vec<Card>,
}

#[derive(Deserialize)]
struct Card {
    key: String,
    lesson: u32,
    kind: String,
    #[serde(default)]
    romaji: String,
    #[serde(default)]
    kana: String,
    #[serde(default)]
    de: String,
    #[serde(default)]
    note: String,
    #[serde(default)]
    front: String,
    #[serde(default)]
    back: String,
    #[serde(default)]
    example: String,
}

const CSS: &str = "\
.card { font-size: 22px; line-height: 1.5; text-align: center; }
.jp { font-size: 40px; line-height: 1.45; }
.ro { margin-top: 6px; font-size: 21px; opacity: 0.62; }
.de { font-size: 27px; }
.hint { margin-top: 14px; font-size: 15px; opacity: 0.55; }
.kind { margin-bottom: 18px; font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; opacity: 0.45; }
.rule { font-size: 23px; text-align: left; max-width: 34em; margin: 0 auto; }
.example { margin: 18px auto 0; max-width: 34em; text-align: left; font-size: 20px; opacity: 0.8; }
";

fn word_type() -> NotetypeSpec {
    let jp = r#"<div class="jp">{{Kana}}</div><div class="ro">{{Rōmaji}}</div>"#;
    let de = r#"<div class="de">{{Deutsch}}</div>"#;
    let hint = r#"{{#Hinweis}}<div class="hint">{{Hinweis}}</div>{{/Hinweis}}"#;
    let kind = r#"<div class="kind">{{Art}} · Lektion {{Lektion}}</div>"#;
    NotetypeSpec {
        name: "Japanisch Kurs".into(),
        fields: ["Kana", "Rōmaji", "Deutsch", "Hinweis", "Art", "Lektion", "ID"].map(String::from).to_vec(),
        templates: vec![TemplateSpec {
            name: "Sprechen".into(),
            front: format!("{kind}{de}"),
            back: format!("{{{{FrontSide}}}}<hr id=answer>{jp}{hint}"),
        }],
        css: CSS.into(),
    }
}

fn grammar_type() -> NotetypeSpec {
    NotetypeSpec {
        name: "Japanisch Kurs Grammatik".into(),
        fields: ["Frage", "Antwort", "Beispiel", "Lektion", "ID"].map(String::from).to_vec(),
        templates: vec![TemplateSpec {
            name: "Regel".into(),
            front: r#"<div class="kind">Grammatik · Lektion {{Lektion}}</div><div class="rule">{{Frage}}</div>"#.into(),
            back: r#"{{FrontSide}}<hr id=answer><div class="rule">{{Antwort}}</div>{{#Beispiel}}<div class="example">{{Beispiel}}</div>{{/Beispiel}}"#.into(),
        }],
        css: CSS.into(),
    }
}

/// Field text is HTML; the data is plain text.
fn html(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('\n', "<br>")
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(dir), Some(file), Some(parent)) = (args.next(), args.next(), args.next()) else {
        return Err("usage: course_deck <data dir> <cards.json> <parent deck>".into());
    };
    let course: Course = serde_json::from_str(&std::fs::read_to_string(&file)?)?;
    let mut store = Store::open(&dir)?;
    let words = store.ensure_notetype(&word_type())?;
    let grammar = store.ensure_notetype(&grammar_type())?;

    // decks in lesson order, so the lessons also sort that way
    let mut decks = BTreeMap::new();
    for (lesson, title) in &course.lessons {
        let name = format!("{parent}::L{lesson:02} {title}");
        decks.insert(*lesson, store.ensure_deck(&name)?);
    }

    let (mut added, mut updated, mut same) = (0, 0, 0);
    for card in &course.cards {
        let deck = *decks.get(&card.lesson).ok_or_else(|| format!("no title for lesson {}", card.lesson))?;
        let lesson = card.lesson.to_string();
        let (notetype_id, fields, tag) = match card.kind.as_str() {
            "grammar" => (
                grammar,
                vec![html(&card.front), html(&card.back), html(&card.example), lesson, card.key.clone()],
                "grammatik",
            ),
            kind @ ("vocab" | "sentence") => {
                let (label, tag) = if kind == "vocab" { ("Wort", "vokabel") } else { ("Satz", "satz") };
                (
                    words,
                    vec![
                        html(&card.kana),
                        html(&card.romaji),
                        html(&card.de),
                        html(&card.note),
                        label.to_string(),
                        lesson,
                        card.key.clone(),
                    ],
                    tag,
                )
            }
            other => return Err(format!("unknown kind {other:?} ({})", card.key).into()),
        };
        let tags = vec!["sauseschritt".to_string(), format!("L{:02}", card.lesson), tag.to_string()];
        match store.find_notes(&format!("\"ID:{}\"", card.key))?.first() {
            None => {
                store.add_note(NoteInput { id: 0, notetype_id, fields, tags }, deck)?;
                added += 1;
            }
            Some(&id) => {
                let existing = store.get_note(id)?;
                if existing.fields == fields {
                    same += 1;
                } else {
                    store.update_note(NoteInput { id, notetype_id, fields, tags })?;
                    updated += 1;
                }
            }
        }
    }
    // Study pace, set once: later changes made in the app are left alone.
    const PRESET: &str = "Uni-Kurs";
    const NEW_PER_DAY: u32 = 25;
    const NO_REVIEW_CAP: u32 = 9999;
    let course_deck = store.ensure_deck(&parent)?;
    let mut pace = String::new();
    if store.use_preset(course_deck, PRESET, true)? {
        let mut options = store.deck_options(course_deck)?;
        options.new_per_day = NEW_PER_DAY;
        options.reviews_per_day = NO_REVIEW_CAP;
        store.set_deck_options(options)?;
        pace = format!("preset {PRESET}: {NEW_PER_DAY} new cards a day");
        // The folder above caps the total, so it has to make room for the
        // course on top of what its other decks get.
        if let Some((top, _)) = parent.split_once("::") {
            let folder = store.ensure_deck(top)?;
            let mut options = store.deck_options(folder)?;
            let total = NEW_PER_DAY + options.new_per_day;
            options.deck_new_limit = Some(options.deck_new_limit.unwrap_or(0).max(total));
            options.deck_review_limit = Some(NO_REVIEW_CAP);
            store.set_deck_options(options)?;
            pace.push_str(&format!("; folder {top}: up to {total} new cards a day"));
        }
    }

    // Collect the report first and print it only after the collection is
    // closed, so a closed pipe can never leave the collection open.
    let mut report = vec![format!("{added} added, {updated} updated, {same} unchanged")];
    if !pace.is_empty() {
        report.push(pace);
    }
    for deck in store.deck_tree()? {
        if deck.path == parent || parent.starts_with(&format!("{}::", deck.path)) {
            report.push(format!("{} ({} cards)", deck.path, deck.total));
            for child in &deck.children {
                report.push(format!("  {} ({} cards)", child.name, child.total));
                for sub in &child.children {
                    report.push(format!("    {} ({} cards)", sub.name, sub.total));
                }
            }
        }
    }
    store.close()?;
    use std::io::Write;
    let _ = writeln!(std::io::stdout(), "{}", report.join("\n"));
    Ok(())
}
