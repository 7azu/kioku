use anki::services::DecksService;
use anki::timestamp::TimestampSecs;
use anki_proto::decks as pb;
use serde::Serialize;

use crate::Result;
use crate::Store;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckNode {
    pub id: i64,
    /// Last component of the name.
    pub name: String,
    /// Full name with `::` separators.
    pub path: String,
    pub level: u32,
    pub collapsed: bool,
    pub filtered: bool,
    pub new_count: u32,
    pub learn_count: u32,
    pub review_count: u32,
    /// New cards waiting in the deck and its subdecks, whatever the day's
    /// limit lets through.
    pub new_waiting: u32,
    pub total: u32,
    pub children: Vec<DeckNode>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckName {
    pub id: i64,
    pub name: String,
}

fn convert(node: pb::DeckTreeNode, parent: &str) -> DeckNode {
    let path = if parent.is_empty() {
        node.name.clone()
    } else {
        format!("{parent}::{}", node.name)
    };
    let children: Vec<DeckNode> = node
        .children
        .into_iter()
        .map(|c| convert(c, &path))
        .collect();
    DeckNode {
        id: node.deck_id,
        level: node.level,
        collapsed: node.collapsed,
        filtered: node.filtered,
        new_count: node.new_count,
        learn_count: node.learn_count,
        review_count: node.review_count,
        new_waiting: node.new_uncapped + children.iter().map(|c| c.new_waiting).sum::<u32>(),
        total: node.total_including_children,
        children,
        name: node.name,
        path,
    }
}

/// The decks from the top of the tree down to the one with this id.
pub(crate) fn path_to(nodes: &[DeckNode], deck_id: i64) -> Option<Vec<&DeckNode>> {
    nodes.iter().find_map(|d| {
        if d.id == deck_id {
            return Some(vec![d]);
        }
        let mut path = path_to(&d.children, deck_id)?;
        path.insert(0, d);
        Some(path)
    })
}

/// The deck with this id, wherever it sits in the tree.
pub(crate) fn find_deck(nodes: &[DeckNode], deck_id: i64) -> Option<&DeckNode> {
    nodes.iter().find_map(|d| {
        if d.id == deck_id {
            Some(d)
        } else {
            find_deck(&d.children, deck_id)
        }
    })
}

impl Store {
    /// Top-level decks with today's counts. The empty stock "Default" deck is
    /// left out while other decks exist.
    pub fn deck_tree(&mut self) -> Result<Vec<DeckNode>> {
        let root = DecksService::deck_tree(
            self.col(),
            pb::DeckTreeRequest {
                now: TimestampSecs::now().0,
            },
        )?;
        let mut decks: Vec<DeckNode> = root.children.into_iter().map(|c| convert(c, "")).collect();
        if decks.len() > 1 {
            decks.retain(|d| !(d.id == 1 && d.total == 0 && d.children.is_empty()));
        }
        Ok(decks)
    }

    pub fn deck_names(&mut self) -> Result<Vec<DeckName>> {
        let names = DecksService::get_deck_names(
            self.col(),
            pb::GetDeckNamesRequest {
                skip_empty_default: true,
                include_filtered: false,
            },
        )?;
        Ok(names
            .entries
            .into_iter()
            .map(|e| DeckName {
                id: e.id,
                name: e.name,
            })
            .collect())
    }

    pub fn create_deck(&mut self, name: &str) -> Result<i64> {
        let name = name.trim();
        if name.is_empty() {
            return Err(crate::Error::other("The deck name must not be empty."));
        }
        let mut deck = DecksService::new_deck(self.col())?;
        deck.name = name.to_string();
        Ok(DecksService::add_deck(self.col(), deck)?.id)
    }

    pub fn rename_deck(&mut self, deck_id: i64, name: &str) -> Result<()> {
        let _ = DecksService::rename_deck(
            self.col(),
            pb::RenameDeckRequest {
                deck_id,
                new_name: name.trim().to_string(),
            },
        )?;
        Ok(())
    }

    /// Delete a deck with all its cards. Returns the number of removed cards.
    pub fn remove_deck(&mut self, deck_id: i64) -> Result<u32> {
        self.current = None;
        let out = DecksService::remove_decks(self.col(), pb::DeckIds { dids: vec![deck_id] })?;
        Ok(out.count)
    }

    pub fn set_deck_collapsed(&mut self, deck_id: i64, collapsed: bool) -> Result<()> {
        let _ = DecksService::set_deck_collapsed(
            self.col(),
            pb::SetDeckCollapsedRequest {
                deck_id,
                collapsed,
                scope: pb::set_deck_collapsed_request::Scope::Reviewer as i32,
            },
        )?;
        Ok(())
    }
}
