use anki::services::DeckConfigService;
use anki_proto::deck_config as pb;
use serde::Deserialize;
use serde::Serialize;

use crate::Error;
use crate::Result;
use crate::Store;

/// The study settings of a deck. They live in a preset that other decks may
/// share; `preset_use_count` says how many decks a change affects.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckOptions {
    pub deck_id: i64,
    #[serde(default)]
    pub deck_name: String,
    #[serde(default)]
    pub preset_name: String,
    #[serde(default)]
    pub preset_use_count: u32,
    pub new_per_day: u32,
    pub reviews_per_day: u32,
    /// Limits that apply to this deck only and replace the preset's value
    /// for it; `None` = the preset decides.
    #[serde(default)]
    pub deck_new_limit: Option<u32>,
    #[serde(default)]
    pub deck_review_limit: Option<u32>,
    /// Learning steps in minutes.
    pub learn_steps: Vec<f32>,
    pub relearn_steps: Vec<f32>,
    /// Applies to the whole collection, not just this deck.
    pub fsrs: bool,
    pub desired_retention: f32,
    pub max_interval_days: u32,
    pub bury_new: bool,
    pub bury_reviews: bool,
    pub autoplay: bool,
    pub leech_threshold: u32,
    /// New cards come in random order from each deck instead of in the order
    /// they were added. A session takes this from the deck it is started on.
    #[serde(default)]
    pub random_new: bool,
}

/// What a deck lets through of new cards per day.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DeckLimit {
    pub deck_id: i64,
    pub name: String,
    pub new_per_day: u32,
}

fn is_random(config: &pb::deck_config::Config) -> bool {
    use pb::deck_config::config::NewCardGatherPriority as Gather;
    matches!(
        Gather::try_from(config.new_card_gather_priority),
        Ok(Gather::DeckThenRandomNotes | Gather::RandomNotes | Gather::RandomCards)
    )
}

/// Random: notes picked at random from each deck, decks in their order, and
/// the day's cards shuffled. Otherwise Anki's default, the order of adding.
fn set_random(config: &mut pb::deck_config::Config, random: bool) {
    use pb::deck_config::config::NewCardGatherPriority as Gather;
    use pb::deck_config::config::NewCardSortOrder as Sort;
    if is_random(config) == random {
        return;
    }
    let (gather, sort) = if random {
        (Gather::DeckThenRandomNotes, Sort::RandomCard)
    } else {
        (Gather::Deck, Sort::Template)
    };
    config.new_card_gather_priority = gather as i32;
    config.new_card_sort_order = sort as i32;
}

impl Store {
    pub fn deck_options(&mut self, deck_id: i64) -> Result<DeckOptions> {
        let all = DeckConfigService::get_deck_configs_for_update(
            self.col(),
            anki_proto::decks::DeckId { did: deck_id },
        )?;
        let current = all.current_deck.clone().unwrap_or_default();
        let limits = current.limits.clone().unwrap_or_default();
        let preset = all
            .all_config
            .iter()
            .find(|c| c.config.as_ref().is_some_and(|c| c.id == current.config_id))
            .ok_or_else(|| Error::other("There are no settings for this deck."))?;
        let config = preset.config.clone().unwrap_or_default();
        let c = config.config.unwrap_or_default();
        let random_new = is_random(&c);
        Ok(DeckOptions {
            deck_id,
            deck_name: current.name,
            preset_name: config.name,
            preset_use_count: preset.use_count,
            new_per_day: c.new_per_day,
            reviews_per_day: c.reviews_per_day,
            deck_new_limit: limits.new,
            deck_review_limit: limits.review,
            learn_steps: c.learn_steps,
            relearn_steps: c.relearn_steps,
            fsrs: all.fsrs,
            desired_retention: c.desired_retention,
            max_interval_days: c.maximum_review_interval,
            bury_new: c.bury_new,
            bury_reviews: c.bury_reviews,
            autoplay: !c.disable_autoplay,
            leech_threshold: c.leech_threshold,
            random_new,
        })
    }

    /// The daily numbers of new cards of a deck's direct subdecks.
    pub fn subdeck_limits(&mut self, deck_id: i64) -> Result<Vec<DeckLimit>> {
        let tree = self.deck_tree()?;
        let Some(deck) = crate::decks::find_deck(&tree, deck_id) else {
            return Ok(vec![]);
        };
        let mut out = vec![];
        for child in &deck.children {
            out.push(DeckLimit {
                deck_id: child.id,
                name: child.name.clone(),
                new_per_day: self.new_limit(child.id)?,
            });
        }
        Ok(out)
    }

    /// Set a deck's own daily number of new cards; `None` hands it back to
    /// the preset. Nothing else about the deck or its preset changes.
    pub fn set_new_limit(&mut self, deck_id: i64, limit: Option<u32>) -> Result<()> {
        let all = DeckConfigService::get_deck_configs_for_update(
            self.col(),
            anki_proto::decks::DeckId { did: deck_id },
        )?;
        let current = all.current_deck.clone().unwrap_or_default();
        let config = all
            .all_config
            .into_iter()
            .filter_map(|c| c.config)
            .find(|c| c.id == current.config_id)
            .ok_or_else(|| Error::other("There are no settings for this deck."))?;
        let mut limits = current.limits.unwrap_or_default();
        limits.new = limit;
        self.current = None;
        let _ = DeckConfigService::update_deck_configs(
            self.col(),
            pb::UpdateDeckConfigsRequest {
                target_deck_id: deck_id,
                configs: vec![config],
                removed_config_ids: vec![],
                mode: pb::UpdateDeckConfigsMode::Normal as i32,
                card_state_customizer: all.card_state_customizer,
                limits: Some(limits),
                new_cards_ignore_review_limit: all.new_cards_ignore_review_limit,
                fsrs: all.fsrs,
                apply_all_parent_limits: all.apply_all_parent_limits,
                fsrs_reschedule: false,
                fsrs_health_check: all.fsrs_health_check,
            },
        )?;
        Ok(())
    }

    /// Switch the random order of new cards on or off in every preset.
    /// Returns how many presets changed.
    pub fn set_random_new_everywhere(&mut self, random: bool) -> Result<usize> {
        let all = DeckConfigService::get_deck_configs_for_update(self.col(), anki_proto::decks::DeckId { did: 1 })?;
        let current = all.current_deck.clone().unwrap_or_default();
        let mut configs: Vec<pb::DeckConfig> = all.all_config.into_iter().filter_map(|c| c.config).collect();
        let mut count = 0;
        for config in &mut configs {
            let mut inner = config.config.take().unwrap_or_default();
            if is_random(&inner) != random {
                set_random(&mut inner, random);
                count += 1;
            }
            config.config = Some(inner);
        }
        if count == 0 {
            return Ok(0);
        }
        // the last preset of the request becomes that of its target deck:
        // the one it has already
        configs.sort_by_key(|c| c.id == current.config_id);
        self.current = None;
        let _ = DeckConfigService::update_deck_configs(
            self.col(),
            pb::UpdateDeckConfigsRequest {
                target_deck_id: 1,
                configs,
                removed_config_ids: vec![],
                mode: pb::UpdateDeckConfigsMode::Normal as i32,
                card_state_customizer: all.card_state_customizer,
                limits: current.limits,
                new_cards_ignore_review_limit: all.new_cards_ignore_review_limit,
                fsrs: all.fsrs,
                apply_all_parent_limits: all.apply_all_parent_limits,
                fsrs_reschedule: false,
                fsrs_health_check: all.fsrs_health_check,
            },
        )?;
        Ok(count)
    }

    pub fn set_deck_options(&mut self, options: DeckOptions) -> Result<()> {
        if !(0.7..=0.99).contains(&options.desired_retention) {
            return Err(Error::other(
                "The desired retention must be between 70 % and 99 %.",
            ));
        }
        let all = DeckConfigService::get_deck_configs_for_update(
            self.col(),
            anki_proto::decks::DeckId {
                did: options.deck_id,
            },
        )?;
        let current = all.current_deck.clone().unwrap_or_default();
        let mut config = all
            .all_config
            .into_iter()
            .filter_map(|c| c.config)
            .find(|c| c.id == current.config_id)
            .ok_or_else(|| Error::other("There are no settings for this deck."))?;
        let mut c = config.config.take().unwrap_or_default();
        c.new_per_day = options.new_per_day;
        c.reviews_per_day = options.reviews_per_day;
        c.learn_steps = options.learn_steps;
        c.relearn_steps = options.relearn_steps;
        c.desired_retention = options.desired_retention;
        c.maximum_review_interval = options.max_interval_days.max(1);
        c.bury_new = options.bury_new;
        c.bury_reviews = options.bury_reviews;
        c.disable_autoplay = !options.autoplay;
        c.leech_threshold = options.leech_threshold;
        set_random(&mut c, options.random_new);
        config.config = Some(c);

        // the deck's own limits; everything else about them (limits "for
        // today only") stays as it is
        let mut limits = current.limits.unwrap_or_default();
        limits.new = options.deck_new_limit;
        limits.review = options.deck_review_limit;

        self.current = None;
        let _ = DeckConfigService::update_deck_configs(
            self.col(),
            pb::UpdateDeckConfigsRequest {
                target_deck_id: options.deck_id,
                configs: vec![config],
                removed_config_ids: vec![],
                mode: pb::UpdateDeckConfigsMode::Normal as i32,
                card_state_customizer: all.card_state_customizer,
                limits: Some(limits),
                new_cards_ignore_review_limit: all.new_cards_ignore_review_limit,
                fsrs: options.fsrs,
                apply_all_parent_limits: all.apply_all_parent_limits,
                fsrs_reschedule: false,
                fsrs_health_check: all.fsrs_health_check,
            },
        )?;
        Ok(())
    }

    /// Put a deck on the preset with this name, optionally with all its
    /// subdecks. A missing preset is created as a copy of the deck's current
    /// one. Returns true if it had to be created.
    pub fn use_preset(&mut self, deck_id: i64, name: &str, with_children: bool) -> Result<bool> {
        let all = DeckConfigService::get_deck_configs_for_update(
            self.col(),
            anki_proto::decks::DeckId { did: deck_id },
        )?;
        let current = all.current_deck.clone().unwrap_or_default();
        let configs: Vec<pb::DeckConfig> = all.all_config.into_iter().filter_map(|c| c.config).collect();
        let (config, created) = match configs.iter().find(|c| c.name == name) {
            Some(existing) => (existing.clone(), false),
            None => {
                let mut copy = configs
                    .iter()
                    .find(|c| c.id == current.config_id)
                    .cloned()
                    .ok_or_else(|| Error::other("There are no settings for this deck."))?;
                copy.id = 0;
                copy.name = name.to_string();
                (copy, true)
            }
        };
        self.current = None;
        let mode = if with_children {
            pb::UpdateDeckConfigsMode::ApplyToChildren
        } else {
            pb::UpdateDeckConfigsMode::Normal
        };
        let _ = DeckConfigService::update_deck_configs(
            self.col(),
            pb::UpdateDeckConfigsRequest {
                target_deck_id: deck_id,
                configs: vec![config],
                removed_config_ids: vec![],
                mode: mode as i32,
                card_state_customizer: all.card_state_customizer,
                limits: current.limits,
                new_cards_ignore_review_limit: all.new_cards_ignore_review_limit,
                fsrs: all.fsrs,
                apply_all_parent_limits: all.apply_all_parent_limits,
                fsrs_reschedule: false,
                fsrs_health_check: all.fsrs_health_check,
            },
        )?;
        Ok(created)
    }
}
