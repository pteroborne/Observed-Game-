//! Where the cards in hand can go: the guidance a desk gives before a card is aimed.
//!
//! The 2026-10-10 playtest's Architect "didn't feel like I could do anything useful": a
//! card's targets were shown only for its current rotation, only on the floor in view,
//! and not at all while the seat recharged. Here every card in hand is checked against
//! the cells its team knows, on every floor and at every rotation, so the desk can say
//! where each card fits, take the player to that floor, and turn a card to fit the cell
//! it is aimed at.
//!
//! Nothing here decides legality: every answer is the rules' own
//! (`AscentSession::architect_refusal_when_ready`), asked as if the seat were ready. The
//! scan works for at most [`FRAME_BUDGET`] a frame and keeps its place, so a whole hand
//! across every floor is spread over frames rather than spent in one.

use std::collections::BTreeSet;
use std::hash::{Hash, Hasher};

use bevy::prelude::*;
use observed_hex::HexCoord;
use observed_match::ascent::facility::AscentRules;
use observed_match::ascent::sim::{ArchitectCommand, Card, CardId, CardKind};

use super::ArchitectDesk;
use crate::hex_wfc::sim::HexWfcRuntime;

/// A stair's rotation carries its shape too: twenty shapes, at six headings each.
const STAIR_ROTATIONS: u8 = 120;
const TILE_ROTATIONS: u8 = 6;

/// Every rotation a card of `kind` can be played at.
pub(super) fn rotations(kind: CardKind) -> std::ops::Range<u8> {
    0..if kind == CardKind::Stair {
        STAIR_ROTATIONS
    } else {
        TILE_ROTATIONS
    }
}

/// Whether the rules would take `card` at `target`, at `rotation`, once the seat is ready.
pub(super) fn takes(
    ascent: &AscentRules,
    desk: &ArchitectDesk,
    card: CardId,
    target: HexCoord,
    rotation: u8,
) -> bool {
    ascent
        .session()
        .architect_refusal_when_ready(
            desk.seat,
            ArchitectCommand::Play {
                card,
                target,
                rotation,
            },
        )
        .is_none()
}

/// The rotation of `card` that fits `target`, nearest `preferred` (which wins when it
/// fits); `None` when no rotation does.
pub(super) fn fitting_rotation(
    ascent: &AscentRules,
    desk: &ArchitectDesk,
    card: Card,
    target: HexCoord,
    preferred: u8,
) -> Option<u8> {
    let count = rotations(card.kind).end;
    (0..count)
        .map(|step| {
            // Outward from the preferred rotation, alternating sides.
            let offset = step.div_ceil(2);
            if step % 2 == 1 {
                (preferred + offset) % count
            } else {
                (preferred + count - offset % count) % count
            }
        })
        .find(|&rotation| takes(ascent, desk, card.id, target, rotation))
}

/// One card's floors: those it fits somewhere on, among those scanned so far.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct CardFit {
    pub(super) card: Option<CardId>,
    pub(super) fits: BTreeSet<u8>,
    pub(super) scanned: BTreeSet<u8>,
    /// Every floor has been looked at at least once since the card was dealt. A rescan
    /// keeps its answer standing floor by floor, so the badge never flickers back to
    /// "checking" each beat.
    pub(super) settled: bool,
}

impl CardFit {
    /// Whether every floor has been looked at, now or on an earlier pass.
    pub(super) fn complete(&self, floors: u8) -> bool {
        self.settled || self.scanned.len() >= usize::from(floors)
    }

    /// The fitting floor nearest `floor`, other than it.
    pub(super) fn nearest_other(&self, floor: u8) -> Option<u8> {
        self.fits
            .iter()
            .copied()
            .filter(|&other| other != floor)
            .min_by_key(|&other| (other.abs_diff(floor), other))
    }
}

/// How long the scan may work each frame. With the whole building as candidates (the
/// blueprints), a stair card on one floor is hundreds of cells at 120 rotations: the scan
/// keeps its place and resumes next frame rather than spending one frame on it.
const FRAME_BUDGET: std::time::Duration = std::time::Duration::from_millis(1);

/// Where each card in hand fits, kept fresh a card and a floor at a time.
#[derive(Resource, Default)]
pub(super) struct HandFit {
    signature: u64,
    pub(super) cards: Vec<CardFit>,
    next: usize,
    /// The card and floor being looked at, and how many of its cells are done.
    progress: Option<(usize, u8, usize)>,
}

/// What the answers depend on: the hand, the building, what the team knows, and the beat
/// (observation changes once a beat).
fn signature(runtime: &HexWfcRuntime, desk: &ArchitectDesk) -> Option<u64> {
    let ascent = runtime.ascent.as_ref()?;
    let rules = ascent.rules();
    let hand = desk.hand(ascent.session())?;
    let mut hasher = std::hash::DefaultHasher::new();
    hand.deck
        .hand
        .iter()
        .map(|card| card.id)
        .collect::<Vec<_>>()
        .hash(&mut hasher);
    runtime.match_state.geometry.generation.hash(&mut hasher);
    desk.knowledge(rules)
        .map(|knowledge| knowledge.cells.len())
        .hash(&mut hasher);
    (rules.tick / 60).hash(&mut hasher);
    Some(hasher.finish())
}

/// Look at more of the hand, for up to [`FRAME_BUDGET`] a frame.
pub(super) fn scan(
    runtime: Res<HexWfcRuntime>,
    desk: Res<ArchitectDesk>,
    mut fit: ResMut<HandFit>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let Some(signature) = signature(&runtime, &desk) else {
        return;
    };
    let Some(hand) = desk.hand(ascent.session()) else {
        return;
    };
    let fit = &mut *fit;
    if signature != fit.signature {
        fit.signature = signature;
        // Keep what is known about cards still held, so a beat's refresh does not blank
        // every badge; it is rechecked floor by floor.
        let previous = std::mem::take(&mut fit.cards);
        fit.cards = hand
            .deck
            .hand
            .iter()
            .map(|card| {
                let mut kept = previous
                    .iter()
                    .find(|old| old.card == Some(card.id))
                    .cloned()
                    .unwrap_or_default();
                kept.card = Some(card.id);
                kept.scanned.clear();
                kept
            })
            .collect();
        fit.next = 0;
        fit.progress = None;
    }
    let floors = runtime.match_state.facility.config.levels;
    let Some(knowledge) = desk.knowledge(ascent.rules()) else {
        return;
    };
    let started = std::time::Instant::now();
    let count = fit.cards.len();
    while started.elapsed() < FRAME_BUDGET {
        // The card and floor in hand, or the next card with a floor left, round the hand.
        let (index, floor, done) = match fit.progress {
            Some(progress) => progress,
            None => {
                let Some((index, floor)) = (0..count).find_map(|step| {
                    let index = (fit.next + step) % count;
                    (0..floors)
                        .find(|floor| !fit.cards[index].scanned.contains(floor))
                        .map(|floor| (index, floor))
                }) else {
                    return;
                };
                (index, floor, 0)
            }
        };
        let card = hand.deck.hand[index];
        let mut looked = done;
        let mut fits = false;
        let mut finished = true;
        for &cell in knowledge
            .cells
            .keys()
            .filter(|cell| cell.level == floor)
            .skip(done)
        {
            looked += 1;
            if rotations(card.kind).any(|rotation| takes(ascent, &desk, card.id, cell, rotation)) {
                fits = true;
                break;
            }
            if started.elapsed() >= FRAME_BUDGET {
                finished = false;
                break;
            }
        }
        if !fits && !finished {
            fit.progress = Some((index, floor, looked));
            return;
        }
        fit.progress = None;
        let entry = &mut fit.cards[index];
        entry.scanned.insert(floor);
        if fits {
            entry.fits.insert(floor);
        } else {
            entry.fits.remove(&floor);
        }
        if entry.scanned.len() >= usize::from(floors) {
            entry.settled = true;
        }
        fit.next = (index + 1) % count;
    }
}

/// What a card's badge says, given its fit and the floor in view.
pub(super) fn badge(fit: Option<&CardFit>, floor: u8, floors: u8) -> (String, bool) {
    let Some(fit) = fit else {
        return (String::new(), false);
    };
    if fit.fits.contains(&floor) {
        return ("FITS ON THIS FLOOR".to_string(), true);
    }
    if !fit.fits.is_empty() {
        let list = fit
            .fits
            .iter()
            .map(|floor| (floor + 1).to_string())
            .collect::<Vec<_>>()
            .join(", ");
        let plural = if fit.fits.len() == 1 { "" } else { "S" };
        return (format!("FITS ON FLOOR{plural} {list}"), false);
    }
    if fit.complete(floors) {
        ("NO FIT YET ANYWHERE".to_string(), false)
    } else {
        ("CHECKING...".to_string(), false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fit(fits: &[u8], scanned: &[u8]) -> CardFit {
        CardFit {
            card: None,
            fits: fits.iter().copied().collect(),
            scanned: scanned.iter().copied().collect(),
            settled: false,
        }
    }

    #[test]
    fn a_badge_says_where_a_card_fits() {
        assert_eq!(
            badge(Some(&fit(&[2], &[0, 1, 2])), 2, 8).0,
            "FITS ON THIS FLOOR"
        );
        assert_eq!(
            badge(Some(&fit(&[1, 4], &[0, 1, 4])), 0, 8).0,
            "FITS ON FLOORS 2, 5"
        );
        assert_eq!(badge(Some(&fit(&[3], &[3])), 0, 8).0, "FITS ON FLOOR 4");
        assert_eq!(badge(Some(&fit(&[], &[0, 1])), 0, 8).0, "CHECKING...");
        assert_eq!(
            badge(Some(&fit(&[], &[0, 1, 2, 3, 4, 5, 6, 7])), 0, 8).0,
            "NO FIT YET ANYWHERE"
        );
    }

    /// A rescan that has not reached every floor keeps the settled answer, rather than
    /// saying "checking" again every beat.
    #[test]
    fn a_settled_card_does_not_go_back_to_checking() {
        let mut card = fit(&[], &[0]);
        card.settled = true;
        assert_eq!(badge(Some(&card), 0, 8).0, "NO FIT YET ANYWHERE");
    }

    #[test]
    fn the_nearest_other_floor_is_offered_first() {
        let card = fit(&[0, 3, 6], &[]);
        assert_eq!(card.nearest_other(4), Some(3));
        // Two floors equally near: the lower, so the choice does not flicker.
        assert_eq!(card.nearest_other(3), Some(0));
        assert_eq!(fit(&[2], &[]).nearest_other(2), None);
    }
}
