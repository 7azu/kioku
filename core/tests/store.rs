use kioku_core::NoteInput;
use kioku_core::QueueKind;
use kioku_core::Store;

fn store() -> (tempfile::TempDir, Store) {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(dir.path().join("data")).unwrap();
    (dir, store)
}

/// The plain front/back note type: two fields, one card, no cloze. Among the
/// stock types that match, it has the shortest name.
fn basic_notetype(store: &mut Store) -> i64 {
    let mut candidates = vec![];
    for nt in store.notetype_names().unwrap() {
        let blank = store.new_note(nt.id).unwrap();
        if blank.fields.len() == 2 && !blank.is_cloze {
            candidates.push(nt);
        }
    }
    candidates.sort_by_key(|nt| nt.name.chars().count());
    candidates.first().expect("a two-field note type").id
}

/// Add a front/back note to a deck, creating the deck if needed.
fn add_basic(store: &mut Store, deck: &str, front: &str, back: &str) -> (i64, i64) {
    let deck_id = match store.deck_names().unwrap().into_iter().find(|d| d.name == deck) {
        Some(d) => d.id,
        None => store.create_deck(deck).unwrap(),
    };
    let notetype_id = basic_notetype(store);
    let note_id = store
        .add_note(
            NoteInput {
                id: 0,
                notetype_id,
                fields: vec![front.into(), back.into()],
                tags: vec!["test".into()],
            },
            deck_id,
        )
        .unwrap();
    (deck_id, note_id)
}

#[test]
fn fresh_collection_has_one_empty_deck() {
    let (_dir, mut store) = store();
    let decks = store.deck_tree().unwrap();
    assert_eq!(decks.len(), 1);
    assert_eq!(store.card_count().unwrap(), 0);
    assert!(store.paths().collection.is_file());
}

#[test]
fn nested_decks_show_up_as_tree() {
    let (_dir, mut store) = store();
    add_basic(&mut store, "Sprachen::Japanisch", "犬", "Hund");
    let decks = store.deck_tree().unwrap();
    let top = decks.iter().find(|d| d.name == "Sprachen").expect("parent deck");
    assert_eq!(top.new_count, 1);
    assert_eq!(top.children.len(), 1);
    assert_eq!(top.children[0].path, "Sprachen::Japanisch");
    assert_eq!(top.children[0].total, 1);
    // the empty stock deck is hidden once a real one exists
    assert!(decks.iter().all(|d| d.id != 1));
}

#[test]
fn study_answer_and_undo() {
    let (_dir, mut store) = store();
    let (deck_id, note_id) = add_basic(&mut store, "Test", "Frage [sound:a.mp3]", "Antwort");
    store.start_study(deck_id).unwrap();

    let card = store.next_card().unwrap().expect("one new card");
    assert_eq!(card.note_id, note_id);
    assert_eq!(card.queue, QueueKind::New);
    assert_eq!(card.counts.new, 1);
    assert!(card.question.contains("Frage"));
    assert!(!card.question.contains("[sound:"), "sound tag is replaced");
    assert!(card.question.contains(r#"class="kioku-audio""#));
    assert_eq!(card.question_audio, vec![Some("a.mp3".to_string())]);
    assert!(card.answer.contains("Antwort"));
    assert!(card.intervals.iter().all(|label| !label.is_empty()));
    assert!(!card.types_answer);

    // Easy graduates a new card straight away, so nothing is left today.
    store.answer_card(card.card_id, 4, 3200).unwrap();
    assert!(store.next_card().unwrap().is_none());
    assert_eq!(store.stats("").unwrap().today.answered, 1);
    assert!(store.stats("").unwrap().streak.studied_today);

    let undone = store.undo().unwrap();
    assert!(!undone.operation.is_empty());
    let again = store.next_card().unwrap().expect("card is back after undo");
    assert_eq!(again.card_id, card.card_id);
    assert_eq!(store.stats("").unwrap().today.answered, 0);
}

#[test]
fn answering_a_stale_card_is_refused() {
    let (_dir, mut store) = store();
    let (deck_id, _) = add_basic(&mut store, "Test", "a", "b");
    store.start_study(deck_id).unwrap();
    let card = store.next_card().unwrap().unwrap();
    assert!(store.answer_card(card.card_id + 1, 3, 100).is_err());
    // the failed attempt consumed the state; fetching again makes it answerable
    let card = store.next_card().unwrap().unwrap();
    store.answer_card(card.card_id, 3, 100).unwrap();
}

#[test]
fn typed_answer_cards_are_compared() {
    let (_dir, mut store) = store();
    let names = store.notetype_names().unwrap();
    // find the stock type whose question asks for typing
    let mut found = None;
    for nt in &names {
        let deck_id = store.create_deck(&format!("T{}", nt.id)).unwrap();
        let blank = store.new_note(nt.id).unwrap();
        if blank.is_cloze || blank.fields.len() != 2 {
            continue;
        }
        store
            .add_note(
                NoteInput {
                    id: 0,
                    notetype_id: nt.id,
                    fields: vec!["Hund".into(), "<b>dog</b>".into()],
                    tags: vec![],
                },
                deck_id,
            )
            .unwrap();
        store.start_study(deck_id).unwrap();
        let card = store.next_card().unwrap().unwrap();
        if card.types_answer {
            found = Some(card);
            break;
        }
    }
    let card = found.expect("a stock note type with type-in-the-answer");
    assert!(card.question.contains(r#"id="typeans""#));
    assert!(card.answer.contains("kioku-typeans"));
    let right = store.compare_typed("dog").unwrap();
    let wrong = store.compare_typed("cat").unwrap();
    assert!(right.contains("dog"));
    assert_ne!(right, wrong);
}

#[test]
fn search_rows_and_note_editing() {
    let (_dir, mut store) = store();
    let (_, note_id) = add_basic(&mut store, "Test", "Apfel", "apple");
    add_basic(&mut store, "Test", "Birne", "pear");

    assert_eq!(store.search_cards("", None, false).unwrap().len(), 2);
    let ids = store.search_cards("Apfel", None, false).unwrap();
    assert_eq!(ids.len(), 1);
    let rows = store.browser_rows(ids.clone()).unwrap();
    assert_eq!(rows[0].cells.len(), kioku_core::BROWSER_COLUMNS.len());
    assert_eq!(rows[0].cells[0], "Apfel");
    assert_eq!(rows[0].cells[1], "Test");
    assert_eq!(rows[0].state, "default");

    let mut note = store.get_note(note_id).unwrap();
    assert_eq!(note.field_info.len(), 2);
    note.fields[0] = "Apfelsine".into();
    store
        .update_note(NoteInput {
            id: note.id,
            notetype_id: note.notetype_id,
            fields: note.fields,
            tags: note.tags,
        })
        .unwrap();
    assert_eq!(store.browser_rows(ids.clone()).unwrap()[0].cells[0], "Apfelsine");

    store.suspend_cards(ids.clone()).unwrap();
    assert_eq!(store.browser_rows(ids.clone()).unwrap()[0].state, "suspended");
    store.restore_cards(ids.clone()).unwrap();
    store.set_flag(ids.clone(), 1).unwrap();
    assert_eq!(store.browser_rows(ids.clone()).unwrap()[0].state, "flag1");

    let preview = store.preview_card(ids[0]).unwrap();
    assert!(preview.question.contains("Apfelsine"));
    let info = store.card_info(ids[0]).unwrap();
    assert_eq!(info.reviews, 0);
    assert_eq!(info.deck, "Test");

    assert_eq!(store.remove_notes_of_cards(ids).unwrap(), 1);
    assert_eq!(store.card_count().unwrap(), 1);
}

#[test]
fn empty_first_field_is_reported() {
    let (_dir, mut store) = store();
    let notetype_id = basic_notetype(&mut store);
    let check = store
        .check_note(NoteInput {
            id: 0,
            notetype_id,
            fields: vec!["".into(), "x".into()],
            tags: vec![],
        })
        .unwrap();
    assert_eq!(check, kioku_core::FieldsCheck::Empty);
}

#[test]
fn deck_options_round_trip() {
    let (_dir, mut store) = store();
    let (deck_id, _) = add_basic(&mut store, "Test", "a", "b");
    let mut options = store.deck_options(deck_id).unwrap();
    assert!(options.new_per_day > 0);
    options.new_per_day = 7;
    options.reviews_per_day = 123;
    options.desired_retention = 0.85;
    options.learn_steps = vec![1.0, 15.0];
    options.fsrs = true;
    store.set_deck_options(options).unwrap();

    let saved = store.deck_options(deck_id).unwrap();
    assert_eq!(saved.new_per_day, 7);
    assert_eq!(saved.reviews_per_day, 123);
    assert!((saved.desired_retention - 0.85).abs() < 1e-6);
    assert_eq!(saved.learn_steps, vec![1.0, 15.0]);
    assert!(saved.fsrs);

    let mut bad = saved;
    bad.desired_retention = 1.5;
    assert!(store.set_deck_options(bad).is_err());
}

#[test]
fn rename_and_remove_deck() {
    let (_dir, mut store) = store();
    let (deck_id, _) = add_basic(&mut store, "Alt", "a", "b");
    store.rename_deck(deck_id, "Neu").unwrap();
    assert!(store.deck_tree().unwrap().iter().any(|d| d.name == "Neu"));
    assert_eq!(store.remove_deck(deck_id).unwrap(), 1);
    assert_eq!(store.card_count().unwrap(), 0);
    assert!(store.create_deck("  ").is_err());
}

#[test]
fn renaming_with_separator_moves_a_deck_into_a_folder() {
    let (_dir, mut store) = store();
    let (core, _) = add_basic(&mut store, "Core 2000", "犬", "Hund");
    let (mining, _) = add_basic(&mut store, "Mining", "猫", "Katze");

    // the parent does not exist yet; renaming creates it
    store.rename_deck(core, "Japanese::Core 2000").unwrap();
    store.rename_deck(mining, "Japanese::Mining").unwrap();

    let decks = store.deck_tree().unwrap();
    let folder = decks.iter().find(|d| d.name == "Japanese").expect("folder deck");
    let children: Vec<&str> = folder.children.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(children, ["Core 2000", "Mining"]);
    assert_eq!(folder.total, 2, "the folder counts the cards of its decks");
    assert_eq!(folder.new_count, 2);
    assert!(decks.iter().all(|d| d.name != "Core 2000"));

    // studying the folder goes through the cards of every deck inside
    store.start_study(folder.id).unwrap();
    let first = store.next_card().unwrap().unwrap();
    store.answer_card(first.card_id, 4, 500).unwrap();
    let second = store.next_card().unwrap().unwrap();
    assert_ne!(first.deck_name, second.deck_name);

    // and back out again
    store.rename_deck(mining, "Mining").unwrap();
    assert!(store.deck_tree().unwrap().iter().any(|d| d.name == "Mining"));
}

#[test]
fn note_types_and_decks_can_be_built_from_a_description() {
    use kioku_core::NotetypeSpec;
    use kioku_core::TemplateSpec;
    let (_dir, mut store) = store();
    let mut spec = NotetypeSpec {
        name: "Kurs".into(),
        fields: vec!["Kana".into(), "Deutsch".into(), "ID".into()],
        templates: vec![
            TemplateSpec { name: "Lesen".into(), front: "{{Kana}}".into(), back: "{{FrontSide}}<hr id=answer>{{Deutsch}}".into() },
            TemplateSpec { name: "Sprechen".into(), front: "{{Deutsch}}".into(), back: "{{FrontSide}}<hr id=answer>{{Kana}}".into() },
        ],
        css: ".card { font-size: 22px; }".into(),
    };
    let id = store.ensure_notetype(&spec).unwrap();
    assert_eq!(store.ensure_notetype(&spec).unwrap(), id, "a second call finds the same type");

    let deck = store.ensure_deck("Kurs::L01").unwrap();
    assert_eq!(store.ensure_deck("Kurs::L01").unwrap(), deck);
    let note = store
        .add_note(NoteInput { id: 0, notetype_id: id, fields: vec!["いぬ".into(), "Hund".into(), "L1-inu".into()], tags: vec!["L01".into()] }, deck)
        .unwrap();
    assert_eq!(store.card_count().unwrap(), 2, "one card per direction");
    assert_eq!(store.find_notes("ID:L1-inu").unwrap(), vec![note]);
    assert!(store.find_notes("ID:L1-neko").unwrap().is_empty());

    store.start_study(deck).unwrap();
    let card = store.next_card().unwrap().unwrap();
    assert!(card.question.contains("いぬ") && card.answer.contains("Hund"));

    // changed templates are applied, changed fields are refused
    spec.templates[0].front = "<b>{{Kana}}</b>".into();
    assert_eq!(store.ensure_notetype(&spec).unwrap(), id);
    assert!(store.next_card().unwrap().unwrap().question.contains("<b>いぬ</b>"));
    spec.fields.push("Mehr".into());
    assert!(store.ensure_notetype(&spec).is_err());
}

#[test]
fn dropping_a_template_removes_only_its_cards() {
    use kioku_core::NotetypeSpec;
    use kioku_core::TemplateSpec;
    let (_dir, mut store) = store();
    let read = TemplateSpec { name: "Lesen".into(), front: "{{Kana}}".into(), back: "{{Deutsch}}".into() };
    let speak = TemplateSpec { name: "Sprechen".into(), front: "{{Deutsch}}".into(), back: "{{Kana}}".into() };
    let mut spec = NotetypeSpec {
        name: "Kurs".into(),
        fields: vec!["Kana".into(), "Deutsch".into()],
        templates: vec![read, speak.clone()],
        css: String::new(),
    };
    let id = store.ensure_notetype(&spec).unwrap();
    let deck = store.ensure_deck("Kurs").unwrap();
    for (kana, de) in [("いぬ", "Hund"), ("ねこ", "Katze")] {
        store
            .add_note(NoteInput { id: 0, notetype_id: id, fields: vec![kana.into(), de.into()], tags: vec![] }, deck)
            .unwrap();
    }
    assert_eq!(store.card_count().unwrap(), 4);

    // answer the speaking card of the first note, so it has history to keep
    store.start_study(deck).unwrap();
    let mut speaking = None;
    for _ in 0..4 {
        let card = store.next_card().unwrap().unwrap();
        if card.question.contains("Hund") {
            speaking = Some(card.card_id);
            store.answer_card(card.card_id, 3, 900).unwrap();
            break;
        }
        store.answer_card(card.card_id, 4, 900).unwrap();
    }
    let speaking = speaking.expect("the speaking card came up");

    spec.templates = vec![speak];
    assert_eq!(store.ensure_notetype(&spec).unwrap(), id);
    assert_eq!(store.card_count().unwrap(), 2, "one card per note is left");
    let info = store.card_info(speaking).unwrap();
    assert_eq!(info.reviews, 1, "the kept card still has its history");
    assert!(store.preview_card(speaking).unwrap().question.contains("Hund"));
}

#[test]
fn presets_and_deck_limits() {
    let (_dir, mut store) = store();
    for i in 0..6 {
        add_basic(&mut store, "Japanisch::Kurs::L01", &format!("kurs {i}"), "x");
        add_basic(&mut store, "Japanisch::Core", &format!("core {i}"), "x");
    }
    let tree = store.deck_tree().unwrap();
    let folder = tree.iter().find(|d| d.name == "Japanisch").unwrap().clone();
    let course = folder.children.iter().find(|d| d.name == "Kurs").unwrap().clone();
    let core = folder.children.iter().find(|d| d.name == "Core").unwrap().clone();
    let lesson = course.children[0].clone();

    // everything starts on one shared preset: 2 new cards a day for the whole folder
    let mut shared = store.deck_options(folder.id).unwrap();
    shared.new_per_day = 2;
    store.set_deck_options(shared).unwrap();
    let new_in = |store: &mut Store, name: &str| {
        let tree = store.deck_tree().unwrap();
        fn find(nodes: &[kioku_core::DeckNode], name: &str) -> Option<u32> {
            nodes.iter().find_map(|d| if d.name == name { Some(d.new_count) } else { find(&d.children, name) })
        }
        find(&tree, name).unwrap()
    };
    assert_eq!(new_in(&mut store, "Japanisch"), 2);

    // the course and its lessons move to their own preset with a higher limit
    assert!(store.use_preset(course.id, "Uni-Kurs", true).unwrap(), "created");
    assert!(!store.use_preset(course.id, "Uni-Kurs", true).unwrap(), "found the second time");
    let mut options = store.deck_options(course.id).unwrap();
    assert_eq!(options.preset_name, "Uni-Kurs");
    assert_eq!(options.preset_use_count, 2, "course and lesson");
    options.new_per_day = 4;
    store.set_deck_options(options).unwrap();
    assert_eq!(store.deck_options(lesson.id).unwrap().new_per_day, 4, "the lesson shares the preset");
    assert_eq!(store.deck_options(core.id).unwrap().new_per_day, 2, "Core keeps its own");

    // the folder still caps the total at 2 until it gets a limit of its own
    assert_eq!(new_in(&mut store, "Japanisch"), 2);
    let mut top = store.deck_options(folder.id).unwrap();
    assert_eq!(top.deck_new_limit, None);
    top.deck_new_limit = Some(6);
    store.set_deck_options(top).unwrap();
    assert_eq!(store.deck_options(folder.id).unwrap().deck_new_limit, Some(6));
    assert_eq!(store.deck_options(folder.id).unwrap().new_per_day, 2, "the preset itself is untouched");
    assert_eq!(new_in(&mut store, "Kurs"), 4);
    assert_eq!(new_in(&mut store, "Core"), 2);
    assert_eq!(new_in(&mut store, "Japanisch"), 6, "4 from the course and 2 from Core");

    // removing the override gives the preset's limit back
    let mut top = store.deck_options(folder.id).unwrap();
    top.deck_new_limit = None;
    store.set_deck_options(top).unwrap();
    assert_eq!(new_in(&mut store, "Japanisch"), 2);
}

#[test]
fn export_then_import_into_another_collection() {
    let (dir, mut source) = store();
    let (deck_id, _) = add_basic(&mut source, "Export", "Frage", "Antwort <img src=\"bild.png\">");
    std::fs::write(source.paths().media.join("bild.png"), b"not really a png").unwrap();
    let package = dir.path().join("deck.apkg");
    assert_eq!(source.export_deck(deck_id, &package, false).unwrap(), 1);

    let (_dir2, mut target) = store();
    let summary = target.import_package(&package, false).unwrap();
    assert_eq!(summary.new, 1);
    assert_eq!(target.card_count().unwrap(), 1);
    assert!(target.deck_tree().unwrap().iter().any(|d| d.name == "Export"));
    assert!(target.media_path("bild.png").is_some(), "media is imported too");

    // importing the same package again adds nothing
    let again = target.import_package(&package, false).unwrap();
    assert_eq!(again.new, 0);
    assert_eq!(target.card_count().unwrap(), 1);

    assert!(target.import_package(&dir.path().join("fehlt.apkg"), false).is_err());
}

#[test]
fn media_paths_cannot_leave_the_folder() {
    let (dir, store) = store();
    std::fs::write(store.paths().media.join("ok.mp3"), b"x").unwrap();
    std::fs::write(dir.path().join("data/secret.txt"), b"x").unwrap();
    assert!(store.media_path("ok.mp3").is_some());
    assert!(store.media_path("../secret.txt").is_none());
    assert!(store.media_path("/etc/passwd").is_none());
    assert!(store.media_path("..").is_none());
    assert!(store.media_path("").is_none());
    assert!(store.media_path("fehlt.mp3").is_none());
}

#[test]
fn adopting_an_anki_profile_copies_collection_and_media() {
    let (dir, mut profile_store) = store();
    add_basic(&mut profile_store, "Aus Anki", "a", "b");
    let profile = profile_store.paths().root.clone();
    std::fs::write(profile.join("collection.media/ton.mp3"), b"x").unwrap();
    profile_store.close().unwrap();

    let mut target = Store::open(dir.path().join("kioku")).unwrap();
    add_basic(&mut target, "Vorher", "x", "y");
    assert_eq!(target.adopt_anki_profile(&profile).unwrap(), 1);
    let decks = target.deck_tree().unwrap();
    assert!(decks.iter().any(|d| d.name == "Aus Anki"));
    assert!(decks.iter().all(|d| d.name != "Vorher"));
    assert!(target.media_path("ton.mp3").is_some());
    // the previous collection was moved aside, and the source still exists
    assert_eq!(std::fs::read_dir(&target.paths().backups).unwrap().count(), 1);
    assert!(profile.join("collection.anki2").is_file());

    // a profile Anki has open is refused and the collection stays usable
    std::fs::write(profile.join("collection.anki2-wal"), b"").unwrap();
    assert!(target.adopt_anki_profile(&profile).is_err());
    assert!(target.deck_tree().unwrap().iter().any(|d| d.name == "Aus Anki"));
}

#[test]
fn kanji_grid_counts_answers_per_kanji() {
    let (_dir, mut store) = store();
    // 日 is on two notes, 本 on one; the plain note has no kanji at all
    let (deck_id, _) = add_basic(&mut store, "JP", "<b>日本</b>[sound:a.mp3]", "Japan 語");
    add_basic(&mut store, "JP", "日", "Tag");
    add_basic(&mut store, "JP", "apple", "Apfel");

    let before = store.kanji_grid(false).unwrap();
    let names: Vec<&str> = before.iter().map(|k| k.kanji.as_str()).collect();
    assert_eq!(names, ["日", "本"], "only the sort field counts, in note order");
    assert!(before.iter().all(|k| k.seen_cards == 0 && k.first_seen.is_none()));
    assert_eq!(before[0].notes, 2);
    assert_eq!(before[0].words, ["日本", "日"]);

    // answer the first card (日本) once with Hard and, when it returns, with Good
    store.start_study(deck_id).unwrap();
    let card = store.next_card().unwrap().unwrap();
    assert!(card.question.contains("日本"));
    store.answer_card(card.card_id, 2, 1000).unwrap();
    let again = store.next_card().unwrap().unwrap();
    let rating = if again.card_id == card.card_id { 3 } else { 4 };
    store.answer_card(again.card_id, rating, 1000).unwrap();

    let after = store.kanji_grid(false).unwrap();
    let hon = after.iter().find(|k| k.kanji == "本").unwrap();
    assert_eq!(hon.seen_cards, 1);
    assert_eq!(hon.buttons[1], 1, "one Hard answer");
    assert!(hon.first_seen.is_some());
    assert!(after[0].first_seen.is_some(), "studied kanji come first");

    // searching every field also finds the kanji on the back
    let all = store.kanji_grid(true).unwrap();
    assert!(all.iter().any(|k| k.kanji == "語"));
    assert!(after.iter().all(|k| k.kanji != "語"));
}

#[test]
fn kanji_grid_finds_the_word_when_sorted_by_number_or_kana() {
    use kioku_core::NotetypeSpec;
    use kioku_core::TemplateSpec;
    let (_dir, mut store) = store();
    let deck = store.ensure_deck("JP").unwrap();
    let mut add = |name: &str, fields: [&str; 3], notes: &[[&str; 3]]| {
        let spec = NotetypeSpec {
            name: name.into(),
            fields: fields.iter().map(|f| f.to_string()).collect(),
            templates: vec![TemplateSpec {
                name: "Karte".into(),
                front: format!("{{{{{}}}}}", fields[1]),
                back: "{{FrontSide}}".into(),
            }],
            css: String::new(),
        };
        let id = store.ensure_notetype(&spec).unwrap();
        for note in notes {
            let fields = note.iter().map(|f| f.to_string()).collect();
            store.add_note(NoteInput { id: 0, notetype_id: id, fields, tags: vec![] }, deck).unwrap();
        }
    };
    // sorted by an index (like Core 2000): the word is in the second field,
    // the example sentence after it must not count
    add("Core", ["Nr", "Wort", "Satz"], &[["1", "それ", "それはいい話だ。"], ["2", "一つ", "一つください。"], ["3", "首", "首は長い。"]]);
    // sorted by the kana (like a course deck): the kanji sit in a hint
    add("Kurs", ["Kana", "Deutsch", "Hinweis"], &[["かようび", "Dienstag", "Kanji: 火"], ["がくせい", "Student", ""]]);

    let grid = store.kanji_grid(false).unwrap();
    let names: Vec<&str> = grid.iter().map(|k| k.kanji.as_str()).collect();
    assert_eq!(names, ["一", "首", "火"], "no 話 or 長 from the sentences");
    assert_eq!(grid[0].words, ["一つ"], "the word, not the index");
    assert_eq!(grid[2].words, ["かようび"], "the sort field names the note");
    assert!(store.kanji_grid(true).unwrap().iter().any(|k| k.kanji == "話"));
}

/// Runs against a copy of a real collection:
/// `KIOKU_TEST_COLLECTION=/path/to/dir cargo test -- --ignored`
/// where the directory contains `collection.anki2` (it will be modified).
#[test]
#[ignore]
fn real_collection_smoke() {
    let dir = std::env::var("KIOKU_TEST_COLLECTION").expect("KIOKU_TEST_COLLECTION");
    let mut store = Store::open(&dir).unwrap();
    let decks = store.deck_tree().unwrap();
    assert!(!decks.is_empty());
    let stats = store.stats("").unwrap();
    println!(
        "decks {}  cards {}  review days {}  streak {}/{}  total reviews {}",
        decks.len(),
        store.card_count().unwrap(),
        stats.reviews.len(),
        stats.streak.current,
        stats.streak.longest,
        stats.streak.total_reviews
    );
    println!("card counts {:?}", stats.card_counts);
    assert_eq!(stats.hours.len(), 24);

    let ids = store.search_cards("", None, false).unwrap();
    let rows = store.browser_rows(ids.iter().take(50).copied().collect()).unwrap();
    assert_eq!(rows.len(), 50.min(ids.len()));

    fn due(d: &kioku_core::DeckNode) -> u32 {
        d.new_count + d.learn_count + d.review_count
    }
    let Some(deck) = decks.iter().find(|d| due(d) > 0) else {
        println!("nothing due");
        return;
    };
    store.start_study(deck.id).unwrap();
    let mut answered = 0;
    while answered < 25 {
        let Some(card) = store.next_card().unwrap() else { break };
        assert!(!card.question.is_empty());
        if answered == 0 {
            println!("first card from {:?}: audio q={:?} a={:?}", card.deck_name, card.question_audio, card.answer_audio);
            println!("intervals {:?}", card.intervals);
        }
        store.answer_card(card.card_id, 3, 2500).unwrap();
        answered += 1;
    }
    println!("answered {answered}");
    assert_eq!(store.stats("").unwrap().today.answered as usize, answered);
    let options = store.deck_options(deck.id).unwrap();
    println!("options {options:?}");

    let started = std::time::Instant::now();
    let kanji = store.kanji_grid(false).unwrap();
    let seen = kanji.iter().filter(|k| k.seen_cards > 0).count();
    println!("kanji {} ({} seen) in {:?}; first {:?}", kanji.len(), seen, started.elapsed(), kanji.first());
    let started = std::time::Instant::now();
    println!("all fields: {} in {:?}", store.kanji_grid(true).unwrap().len(), started.elapsed());
}

#[test]
fn free_practice_leaves_scheduling_alone() {
    let (_dir, mut store) = store();
    let (deck_id, _) = add_basic(&mut store, "Sprachen::Japanisch", "犬", "Hund");
    add_basic(&mut store, "Sprachen::Japanisch", "猫", "Katze");
    let (other_deck, _) = add_basic(&mut store, "Anderes", "x", "y");
    let top = store.deck_names().unwrap().into_iter().find(|d| d.name == "Sprachen").unwrap().id;

    // nothing studied yet, so there is nothing to practise
    assert!(store.practice_cards(None).unwrap().is_empty());

    store.start_study(deck_id).unwrap();
    let studied = store.next_card().unwrap().unwrap();
    store.answer_card(studied.card_id, 3, 1000).unwrap();

    // only the studied card, found through its parent deck as well
    assert_eq!(store.practice_cards(None).unwrap(), vec![studied.card_id]);
    assert!(store.practice_cards(Some(vec![top])).unwrap().is_empty(), "no card lies in the folder itself");
    assert_eq!(store.practice_cards(Some(vec![top, deck_id])).unwrap(), vec![studied.card_id]);
    assert!(store.practice_cards(Some(vec![other_deck])).unwrap().is_empty());
    assert!(store.practice_cards(Some(vec![])).unwrap().is_empty());

    let snapshot = |store: &mut Store| {
        let info = serde_json::to_string(&store.card_info(studied.card_id).unwrap()).unwrap();
        let today = store.stats("").unwrap().today.answered;
        let tree = serde_json::to_string(&store.deck_tree().unwrap()).unwrap();
        (info, today, tree)
    };
    let before = snapshot(&mut store);

    let shown = store.practice_card(studied.card_id).unwrap();
    assert_eq!(shown.note_id, studied.note_id);
    assert_eq!(shown.question, studied.question);
    assert_eq!(shown.answer, studied.answer);
    // a practice card cannot be rated
    assert!(store.answer_card(shown.card_id, 1, 1000).is_err());
    store.practice_card(studied.card_id).unwrap();

    assert_eq!(snapshot(&mut store), before);

    // suspended cards are left out
    store.suspend_cards(vec![studied.card_id]).unwrap();
    assert!(store.practice_cards(None).unwrap().is_empty());
}

#[test]
fn more_new_cards_on_the_same_day() {
    let (_dir, mut store) = store();
    for i in 0..5 {
        add_basic(&mut store, "Japanisch::Core", &format!("core {i}"), "x");
        add_basic(&mut store, "Japanisch::Kana", &format!("kana {i}"), "x");
    }
    let deck = |store: &mut Store, name: &str| {
        fn find(nodes: &[kioku_core::DeckNode], name: &str) -> Option<kioku_core::DeckNode> {
            nodes.iter().find_map(|d| if d.name == name { Some(d.clone()) } else { find(&d.children, name) })
        }
        find(&store.deck_tree().unwrap(), name).unwrap()
    };
    let folder = deck(&mut store, "Japanisch");
    let core = deck(&mut store, "Core");
    // 2 new cards a day for each deck, 3 for the folder as a whole
    let mut options = store.deck_options(folder.id).unwrap();
    options.new_per_day = 2;
    store.set_deck_options(options).unwrap();
    let mut top = store.deck_options(folder.id).unwrap();
    top.deck_new_limit = Some(3);
    store.set_deck_options(top).unwrap();
    assert_eq!(folder.new_waiting, 10);

    let study_all = |store: &mut Store, deck_id: i64| {
        store.start_study(deck_id).unwrap();
        let mut seen = 0;
        while let Some(card) = store.next_card().unwrap() {
            // "Easy" ends the learning steps, so the card does not come back today
            store.answer_card(card.card_id, 4, 100).unwrap();
            seen += 1;
        }
        seen
    };

    // one deck alone
    assert_eq!(study_all(&mut store, core.id), 2);
    assert_eq!(deck(&mut store, "Core").new_count, 0);
    assert_eq!(deck(&mut store, "Core").new_waiting, 3);
    assert_eq!(deck(&mut store, "Japanisch").new_count, 1, "one of Kana's fits under the folder's 3");
    assert_eq!(store.more_new(vec![core.id]).unwrap(), 2);
    assert_eq!(deck(&mut store, "Japanisch").new_count, 3, "the folder makes room for the 2 on top");
    assert_eq!(study_all(&mut store, core.id), 2);
    assert_eq!(store.more_new(vec![core.id]).unwrap(), 1, "only one card is left in the deck");
    assert_eq!(study_all(&mut store, core.id), 1);
    assert_eq!(store.more_new(vec![core.id]).unwrap(), 0);
    assert_eq!(deck(&mut store, "Japanisch").new_count, 1, "Kana's one is still there, no more");

    // the folder: its own limit and those of its subdecks start over together
    assert_eq!(study_all(&mut store, folder.id), 1);
    assert_eq!(store.more_new(vec![folder.id]).unwrap(), 2, "Kana's daily 2; Core has nothing left");
    assert_eq!(study_all(&mut store, folder.id), 2);
    assert_eq!(store.more_new(vec![folder.id]).unwrap(), 2);
    assert_eq!(study_all(&mut store, folder.id), 2);
    assert_eq!(deck(&mut store, "Japanisch").new_waiting, 0, "all five of Kana's are studied");
}

#[test]
fn more_new_cards_from_chosen_subdecks_only() {
    let (_dir, mut store) = store();
    for i in 0..8 {
        add_basic(&mut store, "Japanisch::Core", &format!("core {i}"), "x");
        add_basic(&mut store, "Japanisch::Hiragana", &format!("hira {i}"), "x");
        add_basic(&mut store, "Japanisch::Kurs::L01", &format!("eins {i}"), "x");
        add_basic(&mut store, "Japanisch::Kurs::L02", &format!("zwei {i}"), "x");
    }
    let deck = |store: &mut Store, name: &str| {
        fn find(nodes: &[kioku_core::DeckNode], name: &str) -> Option<kioku_core::DeckNode> {
            nodes.iter().find_map(|d| if d.name == name { Some(d.clone()) } else { find(&d.children, name) })
        }
        find(&store.deck_tree().unwrap(), name).unwrap()
    };
    let folder = deck(&mut store, "Japanisch");
    let mut options = store.deck_options(folder.id).unwrap();
    options.new_per_day = 2;
    store.set_deck_options(options).unwrap();
    // every deck lets 2 through, the folder 5 in all
    let mut top = store.deck_options(folder.id).unwrap();
    top.deck_new_limit = Some(5);
    store.set_deck_options(top).unwrap();

    // study the folder; returns how many cards came from each deck
    let study_folder = |store: &mut Store| {
        store.start_study(folder.id).unwrap();
        let mut from: std::collections::BTreeMap<String, u32> = Default::default();
        while let Some(card) = store.next_card().unwrap() {
            store.answer_card(card.card_id, 4, 100).unwrap();
            *from.entry(card.deck_name.rsplit("::").next().unwrap().to_string()).or_default() += 1;
        }
        from
    };
    let day: u32 = study_folder(&mut store).values().sum();
    assert_eq!(day, 5, "the folder's limit");
    assert_eq!(deck(&mut store, "Japanisch").new_count, 0);

    // only Hiragana again: its 2, and nothing else, although the folder is studied
    let hiragana = deck(&mut store, "Hiragana");
    assert_eq!(store.more_new(vec![hiragana.id]).unwrap(), 2);
    assert_eq!(deck(&mut store, "Japanisch").new_count, 2);
    let from = study_folder(&mut store);
    assert_eq!(from.get("Hiragana"), Some(&2));
    assert_eq!(from.len(), 1, "{from:?}");

    // Hiragana and one lesson together, each studied on its own
    let lesson = deck(&mut store, "L02");
    assert_eq!(store.more_new(vec![hiragana.id, lesson.id, hiragana.id]).unwrap(), 4);
    for (id, name) in [(hiragana.id, "Hiragana"), (lesson.id, "L02")] {
        store.start_study(id).unwrap();
        for _ in 0..2 {
            let card = store.next_card().unwrap().expect("a freed card");
            assert!(card.deck_name.ends_with(name), "{}", card.deck_name);
            store.answer_card(card.card_id, 4, 100).unwrap();
        }
        assert!(store.next_card().unwrap().is_none());
    }

    // a folder chosen together with one of its subdecks counts once
    let course = deck(&mut store, "Kurs");
    assert_eq!(store.more_new(vec![lesson.id, course.id]).unwrap(), 2, "the course's own 2 a day");
}

#[test]
fn search_within_chosen_decks() {
    let (_dir, mut store) = store();
    let (hunde, _) = add_basic(&mut store, "Tiere::Hunde", "Dackel", "kurz");
    add_basic(&mut store, "Tiere::Hunde", "Pudel", "lockig");
    let (katzen, _) = add_basic(&mut store, "Tiere::Katzen", "Perser", "lockig");
    // the browse view narrows a search to a deck and its subdecks by their ids
    let within = |store: &mut Store, decks: &[i64], typed: &str| {
        let ids: Vec<String> = decks.iter().map(|d| d.to_string()).collect();
        store.search_cards(&format!("did:{} ({typed})", ids.join(",")), None, false).unwrap().len()
    };
    assert_eq!(within(&mut store, &[hunde], "lockig"), 1);
    assert_eq!(within(&mut store, &[hunde, katzen], "lockig"), 2);
    assert_eq!(within(&mut store, &[katzen], "Dackel or Pudel"), 0, "the deck binds tighter than `or`");
    assert_eq!(within(&mut store, &[hunde], "Dackel or Pudel"), 2);
    assert_eq!(store.search_cards(&format!("did:{hunde}"), None, false).unwrap().len(), 2);
}

#[test]
fn daily_new_cards_per_deck_and_random_order() {
    let (_dir, mut store) = store();
    for i in 0..30 {
        add_basic(&mut store, "JP::Core", &format!("core {i:02}"), "x");
        add_basic(&mut store, "JP::Kana", &format!("kana {i:02}"), "x");
    }
    let tree = store.deck_tree().unwrap();
    let folder = tree.iter().find(|d| d.name == "JP").unwrap().clone();
    let core = folder.children.iter().find(|d| d.name == "Core").unwrap().clone();
    let kana = folder.children.iter().find(|d| d.name == "Kana").unwrap().clone();

    // each subdeck gets its own number without touching the shared preset
    let preset = store.deck_options(core.id).unwrap().new_per_day;
    store.set_new_limit(core.id, Some(2)).unwrap();
    store.set_new_limit(kana.id, Some(7)).unwrap();
    let limits = store.subdeck_limits(folder.id).unwrap();
    let of = |name: &str| limits.iter().find(|l| l.name == name).unwrap().new_per_day;
    assert_eq!((of("Core"), of("Kana")), (2, 7));
    assert_eq!(store.deck_options(core.id).unwrap().new_per_day, preset);
    store.set_new_limit(folder.id, Some(9)).unwrap();
    let due = |store: &mut Store, name: &str| {
        fn find(nodes: &[kioku_core::DeckNode], name: &str) -> Option<u32> {
            nodes.iter().find_map(|d| if d.name == name { Some(d.new_count) } else { find(&d.children, name) })
        }
        find(&store.deck_tree().unwrap(), name).unwrap()
    };
    assert_eq!((due(&mut store, "Core"), due(&mut store, "Kana"), due(&mut store, "JP")), (2, 7, 9));
    store.set_new_limit(kana.id, None).unwrap();
    assert_eq!(store.subdeck_limits(folder.id).unwrap().iter().find(|l| l.name == "Kana").unwrap().new_per_day, preset);

    // in order of adding by default
    store.set_new_limit(kana.id, Some(10)).unwrap();
    let first = |store: &mut Store| {
        store.start_study(kana.id).unwrap();
        store.next_card().unwrap().unwrap().question
    };
    assert!(!store.deck_options(kana.id).unwrap().random_new);
    assert!(first(&mut store).contains("kana 00"));

    // random for every preset; the decks keep their presets
    assert_eq!(store.set_random_new_everywhere(true).unwrap(), 1);
    assert_eq!(store.set_random_new_everywhere(true).unwrap(), 0);
    assert!(store.deck_options(kana.id).unwrap().random_new);
    assert_eq!(store.subdeck_limits(folder.id).unwrap().iter().find(|l| l.name == "Kana").unwrap().new_per_day, 10);
    store.start_study(kana.id).unwrap();
    let mut seen = vec![];
    while let Some(card) = store.next_card().unwrap() {
        seen.push(card.question.clone());
        store.answer_card(card.card_id, 4, 100).unwrap();
    }
    assert_eq!(seen.len(), 10);
    let in_order: Vec<String> = (0..10).map(|i| format!("kana {i:02}")).collect();
    assert!(!seen.iter().zip(&in_order).all(|(q, want)| q.contains(want)), "the first ten in their order: {seen:?}");

    // and off again through the deck's settings
    let mut options = store.deck_options(kana.id).unwrap();
    options.random_new = false;
    store.set_deck_options(options).unwrap();
    assert!(!store.deck_options(core.id).unwrap().random_new, "Core shares the preset");
}

#[test]
fn reverse_cards_for_one_deck() {
    let (_dir, mut store) = store();
    let (animals, dog) = add_basic(&mut store, "Tiere::Haus", "Hund", "dog");
    add_basic(&mut store, "Tiere::Haus", "Katze", "cat");
    add_basic(&mut store, "Tiere::Wald", "Fuchs", "fox");
    let (other, _) = add_basic(&mut store, "Pflanzen", "Baum", "tree");
    let top = store.deck_names().unwrap().into_iter().find(|d| d.name == "Tiere").unwrap().id;
    store.set_new_limit(animals, Some(4)).unwrap();

    let plan = store.reverse_plan(top).unwrap();
    assert_eq!(plan.len(), 1);
    assert_eq!(plan[0].notes, 3);
    assert!(!plan[0].exists);
    let suggested: Vec<&str> = plan[0].fields.iter().filter(|f| f.suggested).map(|f| f.name.as_str()).collect();
    assert_eq!(suggested.len(), 1, "only the answer field: {suggested:?}");
    let back = suggested[0].to_string();
    assert!(["dog", "cat", "fox"].contains(&plan[0].fields.iter().find(|f| f.name == back).unwrap().sample.as_str()));

    let choice = || vec![kioku_core::ReverseChoice { notetype_id: plan[0].notetype_id, fields: vec![back.clone()] }];
    let made = store.add_reverse(top, choice()).unwrap();
    assert_eq!(made.cards, 3);
    assert_eq!(made.deck, "Tiere (reverse)");
    assert_eq!(store.card_count().unwrap(), 7, "the note in the other deck has no reverse card");

    // the reverse deck mirrors the deck, limits included
    let tree = store.deck_tree().unwrap();
    let mirror = tree.iter().find(|d| d.name == "Tiere (reverse)").expect("reverse deck");
    let names: Vec<&str> = mirror.children.iter().map(|d| d.name.as_str()).collect();
    assert_eq!(names, ["Haus", "Wald"]);
    assert_eq!(mirror.children[0].total, 2);
    assert_eq!(store.subdeck_limits(mirror.id).unwrap()[0].new_per_day, 4);
    assert_eq!(tree.iter().find(|d| d.name == "Tiere").unwrap().total, 3);
    assert_eq!(tree.iter().find(|d| d.id == other).unwrap().total, 1);

    // asks with the answer and shows the whole card
    store.start_study(mirror.children[0].id).unwrap();
    let card = store.next_card().unwrap().unwrap();
    assert!(card.question.contains("dog") || card.question.contains("cat"), "{}", card.question);
    assert!(!card.question.contains("Hund") && !card.question.contains("Katze"));
    assert!(card.answer.contains("Hund") || card.answer.contains("Katze"));
    store.answer_card(card.card_id, 3, 100).unwrap();

    // again: nothing new, studied cards stay
    assert_eq!(store.add_reverse(top, choice()).unwrap().cards, 0);
    assert!(store.reverse_plan(top).unwrap()[0].exists);
    assert_eq!(store.stats("").unwrap().today.answered, 1);

    // the marker field stays out of the editor, and editing keeps it
    let view = store.get_note(dog).unwrap();
    assert_eq!(view.fields, ["Hund", "dog"]);
    assert_eq!(view.field_info.len(), 2);
    store
        .update_note(NoteInput { id: dog, notetype_id: view.notetype_id, fields: vec!["Hund".into(), "hound".into()], tags: vec![] })
        .unwrap();
    assert_eq!(store.card_count().unwrap(), 7);
    assert_eq!(store.search_cards("hound", None, false).unwrap().len(), 2);

    // a later note of the deck joins with the next call
    add_basic(&mut store, "Tiere::Wald", "Reh", "deer");
    assert_eq!(store.add_reverse(top, choice()).unwrap().cards, 1);
}
