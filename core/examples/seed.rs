//! Fills an empty data folder with a few demo cards, including one that
//! asks for a typed answer: `cargo run -p kioku-core --example seed -- <dir>`
use kioku_core::NoteInput;
use kioku_core::Store;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let dir = std::env::args().nth(1).ok_or("usage: seed <data dir>")?;
    let mut store = Store::open(&dir)?;
    if store.card_count()? > 0 {
        return Err("the folder already holds cards".into());
    }
    let deck = store.create_deck("Demo")?;
    let mut typed = false;
    for notetype in store.notetype_names()? {
        let blank = store.new_note(notetype.id)?;
        if blank.is_cloze || blank.fields.len() != 2 {
            continue;
        }
        let (front, back) = if typed { ("犬", "Hund") } else { ("Hauptstadt von Japan", "Tokio") };
        store.add_note(
            NoteInput {
                id: 0,
                notetype_id: notetype.id,
                fields: vec![front.into(), back.into()],
                tags: vec!["demo".into()],
            },
            deck,
        )?;
        typed = true;
    }
    println!("{} cards in {dir}", store.card_count()?);
    Ok(())
}
