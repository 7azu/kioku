//! Builds two kana decks, Hiragana and Katakana, side by side in a folder.
//! New cards come group by group (basic signs, then dakuten/handakuten, then
//! combined sounds; Katakana also gets the extended signs for loanwords),
//! in random order within each group, so the rows cannot be recited:
//! `cargo run -p kioku-core --example kana_deck -- <data dir> [folder]`
//!
//! The card shows the sign and asks for its reading. Running it again
//! updates changed cards and adds missing ones without duplicates or lost
//! progress (every card carries a key in field `ID`). The first run gives
//! both decks a shared preset, so new kana come at their own pace.
use kioku_core::NoteInput;
use kioku_core::NotetypeSpec;
use kioku_core::Store;
use kioku_core::TemplateSpec;

/// (Hiragana, Katakana, reading, hint)
type Row = (&'static str, &'static str, &'static str, &'static str);

const BASIC: &[Row] = &[
    ("あ", "ア", "a", ""), ("い", "イ", "i", ""), ("う", "ウ", "u", ""), ("え", "エ", "e", ""), ("お", "オ", "o", ""),
    ("か", "カ", "ka", ""), ("き", "キ", "ki", ""), ("く", "ク", "ku", ""), ("け", "ケ", "ke", ""), ("こ", "コ", "ko", ""),
    ("さ", "サ", "sa", ""), ("し", "シ", "shi", "nicht „si“"), ("す", "ス", "su", ""), ("せ", "セ", "se", ""), ("そ", "ソ", "so", ""),
    ("た", "タ", "ta", ""), ("ち", "チ", "chi", "nicht „ti“"), ("つ", "ツ", "tsu", "nicht „tu“"), ("て", "テ", "te", ""), ("と", "ト", "to", ""),
    ("な", "ナ", "na", ""), ("に", "ニ", "ni", ""), ("ぬ", "ヌ", "nu", ""), ("ね", "ネ", "ne", ""), ("の", "ノ", "no", ""),
    ("は", "ハ", "ha", "als Partikel „wa“ gesprochen"), ("ひ", "ヒ", "hi", ""), ("ふ", "フ", "fu", "zwischen f und h, nicht „hu“"), ("へ", "ヘ", "he", "als Partikel „e“ gesprochen"), ("ほ", "ホ", "ho", ""),
    ("ま", "マ", "ma", ""), ("み", "ミ", "mi", ""), ("む", "ム", "mu", ""), ("め", "メ", "me", ""), ("も", "モ", "mo", ""),
    ("や", "ヤ", "ya", ""), ("ゆ", "ユ", "yu", ""), ("よ", "ヨ", "yo", ""),
    ("ら", "ラ", "ra", "zwischen r und l"), ("り", "リ", "ri", ""), ("る", "ル", "ru", ""), ("れ", "レ", "re", ""), ("ろ", "ロ", "ro", ""),
    ("わ", "ワ", "wa", ""), ("を", "ヲ", "o (wo)", "fast nur als Objektpartikel"),
    ("ん", "ン", "n", "einziger Konsonant ohne Vokal"),
];

const VOICED: &[Row] = &[
    ("が", "ガ", "ga", ""), ("ぎ", "ギ", "gi", ""), ("ぐ", "グ", "gu", ""), ("げ", "ゲ", "ge", ""), ("ご", "ゴ", "go", ""),
    ("ざ", "ザ", "za", ""), ("じ", "ジ", "ji", "nicht „zi“"), ("ず", "ズ", "zu", ""), ("ぜ", "ゼ", "ze", ""), ("ぞ", "ゾ", "zo", ""),
    ("だ", "ダ", "da", ""), ("ぢ", "ヂ", "ji (di)", "selten, klingt wie じ"), ("づ", "ヅ", "zu (du)", "selten, klingt wie ず"), ("で", "デ", "de", ""), ("ど", "ド", "do", ""),
    ("ば", "バ", "ba", ""), ("び", "ビ", "bi", ""), ("ぶ", "ブ", "bu", ""), ("べ", "ベ", "be", ""), ("ぼ", "ボ", "bo", ""),
    ("ぱ", "パ", "pa", ""), ("ぴ", "ピ", "pi", ""), ("ぷ", "プ", "pu", ""), ("ぺ", "ペ", "pe", ""), ("ぽ", "ポ", "po", ""),
];

const COMBINED: &[Row] = &[
    ("きゃ", "キャ", "kya", ""), ("きゅ", "キュ", "kyu", ""), ("きょ", "キョ", "kyo", ""),
    ("しゃ", "シャ", "sha", ""), ("しゅ", "シュ", "shu", ""), ("しょ", "ショ", "sho", ""),
    ("ちゃ", "チャ", "cha", ""), ("ちゅ", "チュ", "chu", ""), ("ちょ", "チョ", "cho", ""),
    ("にゃ", "ニャ", "nya", ""), ("にゅ", "ニュ", "nyu", ""), ("にょ", "ニョ", "nyo", ""),
    ("ひゃ", "ヒャ", "hya", ""), ("ひゅ", "ヒュ", "hyu", ""), ("ひょ", "ヒョ", "hyo", ""),
    ("みゃ", "ミャ", "mya", ""), ("みゅ", "ミュ", "myu", ""), ("みょ", "ミョ", "myo", ""),
    ("りゃ", "リャ", "rya", ""), ("りゅ", "リュ", "ryu", ""), ("りょ", "リョ", "ryo", ""),
    ("ぎゃ", "ギャ", "gya", ""), ("ぎゅ", "ギュ", "gyu", ""), ("ぎょ", "ギョ", "gyo", ""),
    ("じゃ", "ジャ", "ja", ""), ("じゅ", "ジュ", "ju", ""), ("じょ", "ジョ", "jo", ""),
    ("びゃ", "ビャ", "bya", ""), ("びゅ", "ビュ", "byu", ""), ("びょ", "ビョ", "byo", ""),
    ("ぴゃ", "ピャ", "pya", ""), ("ぴゅ", "ピュ", "pyu", ""), ("ぴょ", "ピョ", "pyo", ""),
];

/// Small tsu: not a sound of its own, it changes the sign after it.
const MARKS: &[Row] = &[
    ("っ", "ッ", "(Pause)", "verdoppelt den folgenden Konsonanten: きって kitte"),
];

/// Katakana only: signs for sounds Japanese words do not have.
const EXTENDED: &[(&str, &str, &str)] = &[
    ("ー", "(Längung)", "verlängert den Vokal davor: コーヒー kōhī"),
    ("ファ", "fa", ""), ("フィ", "fi", ""), ("フェ", "fe", ""), ("フォ", "fo", ""),
    ("ティ", "ti", "パーティー pātī"), ("ディ", "di", ""), ("トゥ", "tu", ""), ("ドゥ", "du", ""),
    ("ウィ", "wi", ""), ("ウェ", "we", ""), ("ウォ", "wo", ""),
    ("シェ", "she", ""), ("ジェ", "je", ""), ("チェ", "che", ""),
    ("ヴァ", "va", "meist wie „ba“ gesprochen"), ("ヴィ", "vi", ""), ("ヴ", "vu", ""), ("ヴェ", "ve", ""), ("ヴォ", "vo", ""),
];

const CSS: &str = "\
.card { font-size: 22px; line-height: 1.5; text-align: center; }
.kind { margin-bottom: 18px; font-size: 12px; letter-spacing: 0.12em; text-transform: uppercase; opacity: 0.45; }
.sign { font-size: 112px; line-height: 1.2; }
.ro { font-size: 40px; }
.pair { margin-top: 10px; font-size: 19px; opacity: 0.6; }
.hint { margin-top: 14px; font-size: 15px; opacity: 0.55; }
";

fn kana_type() -> NotetypeSpec {
    NotetypeSpec {
        name: "Kana".into(),
        fields: ["Zeichen", "Rōmaji", "Gegenstück", "Hinweis", "Schrift", "Gruppe", "ID"].map(String::from).to_vec(),
        templates: vec![TemplateSpec {
            name: "Lesen".into(),
            front: r#"<div class="kind">{{Schrift}} · {{Gruppe}}</div><div class="sign">{{Zeichen}}</div>"#.into(),
            back: r#"{{FrontSide}}<hr id=answer><div class="ro">{{Rōmaji}}</div>{{#Gegenstück}}<div class="pair">{{Gegenstück}}</div>{{/Gegenstück}}{{#Hinweis}}<div class="hint">{{Hinweis}}</div>{{/Hinweis}}"#.into(),
        }],
        css: CSS.into(),
    }
}

struct Card {
    key: String,
    script: &'static str,
    group: &'static str,
    tag: &'static str,
    sign: &'static str,
    reading: &'static str,
    pair: String,
    hint: &'static str,
}

fn cards() -> Vec<Card> {
    let groups: [(&str, &str, &[Row]); 4] = [
        ("Grundzeichen", "grundzeichen", BASIC),
        ("Mit Dakuten", "dakuten", VOICED),
        ("Verbindungen", "verbindungen", COMBINED),
        ("Sonderzeichen", "sonderzeichen", MARKS),
    ];
    let mut out = Vec::new();
    for (script, prefix) in [("Hiragana", "hira"), ("Katakana", "kata")] {
        for (group, tag, rows) in groups {
            for &(hira, kata, reading, hint) in rows {
                let (sign, other, other_name) = if script == "Hiragana" { (hira, kata, "Katakana") } else { (kata, hira, "Hiragana") };
                out.push(Card {
                    key: format!("kana-{prefix}-{sign}"),
                    script,
                    group,
                    tag,
                    sign,
                    reading,
                    pair: format!("{other_name}: {other}"),
                    hint,
                });
            }
        }
    }
    for &(sign, reading, hint) in EXTENDED {
        out.push(Card {
            key: format!("kana-kata-{sign}"),
            script: "Katakana",
            group: "Erweitert",
            tag: "erweitert",
            sign,
            reading,
            pair: String::new(),
            hint,
        });
    }
    out
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let Some(dir) = args.next() else {
        return Err("usage: kana_deck <data dir> [folder]".into());
    };
    let folder = args.next().unwrap_or_else(|| "日本語".into());
    let mut store = Store::open(&dir)?;
    let notetype_id = store.ensure_notetype(&kana_type())?;
    let hiragana = store.ensure_deck(&format!("{folder}::Hiragana"))?;
    let katakana = store.ensure_deck(&format!("{folder}::Katakana"))?;

    let (mut added, mut updated, mut same) = (0, 0, 0);
    for card in cards() {
        let deck = if card.script == "Hiragana" { hiragana } else { katakana };
        let fields = vec![
            card.sign.to_string(),
            card.reading.to_string(),
            card.pair,
            card.hint.to_string(),
            card.script.to_string(),
            card.group.to_string(),
            card.key.clone(),
        ];
        let tags = vec!["kana".to_string(), card.script.to_lowercase(), card.tag.to_string()];
        match store.find_notes(&format!("\"ID:{}\"", card.key))?.first() {
            None => {
                store.add_note(NoteInput { id: 0, notetype_id, fields, tags }, deck)?;
                added += 1;
            }
            Some(&id) => {
                if store.get_note(id)?.fields == fields {
                    same += 1;
                } else {
                    store.update_note(NoteInput { id, notetype_id, fields, tags })?;
                    updated += 1;
                }
            }
        }
    }

    // Shuffle the new cards of each group; on a rerun this only reshuffles
    // cards not seen yet.
    let mut shuffled = 0;
    for deck in ["Hiragana", "Katakana"] {
        for tag in ["grundzeichen", "dakuten", "verbindungen", "sonderzeichen", "erweitert"] {
            shuffled += store.shuffle_new(&format!("\"deck:{folder}::{deck}\" tag:{tag}"))?;
        }
    }

    // Study pace, set once: later changes made in the app are left alone.
    // Both decks share the preset, so each gets NEW_PER_DAY on its own.
    const PRESET: &str = "Kana";
    const NEW_PER_DAY: u32 = 10;
    const NO_REVIEW_CAP: u32 = 9999;
    let mut pace = String::new();
    let created = store.use_preset(hiragana, PRESET, false)?;
    store.use_preset(katakana, PRESET, false)?;
    if created {
        let mut options = store.deck_options(hiragana)?;
        options.new_per_day = NEW_PER_DAY;
        options.reviews_per_day = NO_REVIEW_CAP;
        store.set_deck_options(options)?;
        pace = format!("preset {PRESET}: {NEW_PER_DAY} new cards a day per deck");
        // The folder caps the total; make room for both decks on top.
        if !folder.contains("::") {
            let top = store.ensure_deck(&folder)?;
            let mut options = store.deck_options(top)?;
            let total = options.deck_new_limit.unwrap_or(options.new_per_day) + 2 * NEW_PER_DAY;
            options.deck_new_limit = Some(total);
            options.deck_review_limit = Some(NO_REVIEW_CAP);
            store.set_deck_options(options)?;
            pace.push_str(&format!("; folder {folder}: up to {total} new cards a day"));
        }
    }

    let mut report = vec![format!("{added} added, {updated} updated, {same} unchanged, {shuffled} new cards shuffled")];
    if !pace.is_empty() {
        report.push(pace);
    }
    for deck in store.deck_tree()? {
        if folder.starts_with(&format!("{}::", deck.path)) || deck.path == folder {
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
