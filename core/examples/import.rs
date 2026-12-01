//! Imports a deck package into a data folder without the interface:
//! `cargo run -p kioku-core --example import -- <data dir> <file.apkg>`
use std::path::Path;

use kioku_core::Store;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let (Some(dir), Some(package)) = (args.next(), args.next()) else {
        return Err("usage: import <data dir> <file.apkg>".into());
    };
    let mut store = Store::open(&dir)?;
    let summary = store.import_package(Path::new(&package), false)?;
    println!("{summary:?}");
    for deck in store.deck_tree()? {
        println!("deck {:?}: {} cards, {} new today", deck.path, deck.total, deck.new_count);
    }
    println!("{} cards in {dir}", store.card_count()?);
    store.close()?;
    Ok(())
}
