//! What the Architect's desk says: pure, so it can be tested without a window.

use observed_match::ascent::session::Refusal;
use observed_match::ascent::sim::{
    ArchitectLab, CardKind, CommandRefusal, MAX_SENSORS, RogueDirective, TileShape,
};

use super::desk::DeskButton;
use observed_match::ascent::plan::WonderKind;

/// A card's name as the hand prints it.
#[must_use]
pub(super) const fn card_name(kind: CardKind) -> &'static str {
    match kind {
        CardKind::Tile(TileShape::DeadEnd) => "DEAD END",
        CardKind::Tile(TileShape::Corridor) => "CORRIDOR",
        CardKind::Tile(TileShape::Bend) => "TURN",
        CardKind::Tile(TileShape::Junction) => "JUNCTION",
        CardKind::Tile(TileShape::Hall) => "HALL",
        CardKind::Tile(TileShape::Tee) => "T JUNCTION",
        CardKind::Tile(TileShape::WideBend) => "WIDE TURN",
        CardKind::Tile(TileShape::Fan) => "FAN",
        CardKind::Door => "DOOR",
        CardKind::Station => "STATION",
        CardKind::Stair => "STAIR",
        CardKind::Cistern => "CISTERN",
        CardKind::Chargeworks => "CHARGEWORKS",
        CardKind::ArchiveWell => "ARCHIVE WELL",
        CardKind::RainCourt => "RAIN COURT",
        CardKind::JadeNave => "JADE NAVE",
        CardKind::LastPromenade => "LAST PROMENADE",
        CardKind::SwitchingConcourse => "CONCOURSE",
        CardKind::Directive => "DIRECTIVE",
        CardKind::Sensor => "SENSOR",
        CardKind::Surge => "SURGE",
    }
}

/// What a card does, in a line.
#[must_use]
pub(super) const fn card_detail(kind: CardKind) -> &'static str {
    match kind {
        CardKind::Tile(TileShape::DeadEnd) => "1 way: a pocket",
        CardKind::Tile(TileShape::Corridor) => "2 ways, straight",
        CardKind::Tile(TileShape::Bend) => "2 ways, a sharp turn",
        CardKind::Tile(TileShape::Junction) => "3 ways, a Y",
        CardKind::Tile(TileShape::Hall) => "4 ways",
        CardKind::Tile(TileShape::Tee) => "3 ways, a T",
        CardKind::Tile(TileShape::WideBend) => "2 ways, a wide turn",
        CardKind::Tile(TileShape::Fan) => "3 ways, side by side",
        CardKind::Door => "on a doorway",
        CardKind::Station => "recharges your team on a powered floor",
        CardKind::Stair => "climbs a floor",
        CardKind::Cistern => "3-hex reservoir, open spans & raised causeways",
        CardKind::Chargeworks => "3-hex factory & gantry",
        CardKind::ArchiveWell => "3-hex reading well & raised galleries",
        CardKind::RainCourt => "3-hex rain garden & sheltered veranda",
        CardKind::JadeNave => "3-hex raised nave",
        CardKind::LastPromenade => "3-hex sky bridges",
        CardKind::SwitchingConcourse => "3-hex transit hall",
        CardKind::Directive => "majors walk here",
        CardKind::Sensor => "sees 4 cells each way",
        CardKind::Surge => "raises floor pressure",
    }
}

/// The verdict on the cell aimed at, or under the cursor, for the card picked up.
#[must_use]
pub(super) fn verdict(refusal: Option<Refusal>) -> String {
    match refusal {
        None => "Ready to play.".to_owned(),
        Some(refusal) => format!("Not here: {}.", refusal_words(refusal)),
    }
}

/// Why the rules refused, as a player would say it.
#[must_use]
pub(super) fn refusal_words(refusal: Refusal) -> &'static str {
    match refusal {
        Refusal::Architect(CommandRefusal::UnknownTarget) => "it is outside the building you know",
        Refusal::Architect(reason) => reason.label(),
        Refusal::MatchFinished => "the match has ended",
        Refusal::WrongRole => "this seat cannot play that",
        _ => "the rules refused it",
    }
}

/// The cooldown as the panel prints it, from ticks left at 60 a second.
#[must_use]
pub(super) fn cooldown(ticks: u32) -> String {
    if ticks == 0 {
        "READY".to_owned()
    } else {
        format!("RECHARGING  {:.1} s", f64::from(ticks) / 60.0)
    }
}

/// Where the Rogue has sent its Guardians, and for how long yet, at tick `now`.
#[must_use]
pub(super) fn directed(directive: RogueDirective, now: u64) -> String {
    let cell = directive.cell;
    format!(
        "Guardians sent to floor {:02}, cell {}, {}  ({} s left).",
        cell.level + 1,
        cell.q,
        cell.r,
        directive.until.saturating_sub(now).div_ceil(60)
    )
}

/// The Rogue's standing orders, for its board: where its Guardians were sent, and its
/// sensors - how many, and how many see someone now.
#[must_use]
pub(super) fn rogue_orders(rules: &ArchitectLab) -> String {
    let watching = rules
        .sensors
        .keys()
        .filter(|&&cell| rules.sensor_watching(cell))
        .count();
    let sensors = match (rules.sensors.len(), watching) {
        (0, _) => "No sensors.".to_owned(),
        (installed, 0) => format!("Sensors {installed} / {MAX_SENSORS}."),
        (installed, watching) => {
            format!("Sensors {installed} / {MAX_SENSORS}, {watching} seeing someone.")
        }
    };
    rules.directed.map_or(sensors.clone(), |directive| {
        format!("{}\n{sensors}", directed(directive, rules.tick))
    })
}

/// Where a card may be played, as its district line says it: ordinary tiles and stairs
/// take the district of whatever floor they are played on (2026-10-10).
#[must_use]
pub(super) fn card_district(card: observed_match::ascent::sim::Card) -> &'static str {
    match card.kind {
        CardKind::Tile(_) | CardKind::Stair => "any floor",
        _ => card
            .district
            .map_or("any floor", |district| district.label()),
    }
}

/// A desk button's label, naming the key or the controller button that does the same.
#[must_use]
pub(super) const fn button_label(action: DeskButton, pad: bool) -> &'static str {
    match (action, pad) {
        (DeskButton::FloorDown, _) => "<  FLOOR DOWN",
        (DeskButton::FloorUp, _) => "FLOOR UP  >",
        (DeskButton::GoToFit, false) => "GO TO A FLOOR IT FITS   [G]",
        (DeskButton::GoToFit, true) => "GO TO A FLOOR IT FITS",
        (DeskButton::Observers, false) => "FLOOR  [O]",
        (DeskButton::Observers, true) => "FLOOR",
        (DeskButton::Discard, _) => "DISCARD [X]",
        (DeskButton::TurnLeft, false) => "< Q",
        (DeskButton::TurnLeft, true) => "< LB",
        (DeskButton::TurnRight, false) => "E >",
        (DeskButton::TurnRight, true) => "RB >",
        (DeskButton::Play, false) => "PLAY [SPACE]",
        (DeskButton::Play, true) => "PLAY  [A]",
        (DeskButton::Cancel, false) => "PUT DOWN [ESC]",
        (DeskButton::Cancel, true) => "PUT DOWN [B]",
        (DeskButton::Answer, false) => "ANSWER   [F]",
        (DeskButton::Answer, true) => "ANSWER   [Y]",
        (DeskButton::Look, false) => "EYES  [V]",
        (DeskButton::Look, true) => "EYES",
        (DeskButton::Help, false) => "KEYS AND LEGEND   [H]",
        (DeskButton::Help, true) => "KEYS AND LEGEND",
    }
}

/// The controls, a line each, as the help card lists them (`chrome`).
#[must_use]
pub(super) const fn controls(pad: bool, rogue: bool) -> &'static str {
    match (pad, rogue) {
        (true, false) => {
            "LS         point\nA          aim, then play\nLB / RB    turn\nB          put down\nY          answer a request\nD-pad < >  card\nD-pad ^ v  floor\nR3         requisition"
        }
        (false, false) => {
            "1-6        pick a card\nclick      aim; again to play\nQ / E      turn\nSpace      play\nX          discard and draw\nEsc        put down\nF          answer a request\n[ / ]      floor down / up\nZ          frame floor / team\n+ / -      zoom\nMMB drag   pan\nR          requisition\nH          this card"
        }
        // Nobody asks the Rogue for help, and a requisition is a team's.
        (true, true) => {
            "LS         point\nA          aim, then play\nLB / RB    turn\nB          put down\nD-pad < >  card\nD-pad ^ v  floor"
        }
        (false, true) => {
            "1-6        pick a card\nclick      aim; again to play\nQ / E      turn\nSpace      play\nEsc        put down\n[ / ]      floor down / up\nZ          frame floor / team\n+ / -      zoom\nMMB drag   pan\nH          this card"
        }
    }
}

/// The collapse warning: the tile under the red beacon retracts in `seconds`, and one
/// more every three seconds, until every unmatched doorway (a red ring) is closed.
#[must_use]
pub(super) fn collapse(seconds: f64) -> String {
    format!("COLLAPSE IN {seconds:.1} S: BEACON TILE GOES\nClose the doorways in red rings")
}

/// What a claimed wonder gives its team's Architect, in a few words.
#[must_use]
pub(super) const fn reward(kind: WonderKind) -> &'static str {
    match kind {
        WonderKind::Generator => "COOLDOWN 3/5",
        WonderKind::Station => "HAND +1",
        WonderKind::Archive => "FREE DISCARDS",
    }
}

/// The side panel's rewards for a team's desk: what its wonders give it, and what its
/// tiles owe the Rogue (`owed`, on a floor where the Rogue builds by debt).
#[must_use]
pub(super) fn rewards(claimed: &[WonderKind], owed: Option<u32>) -> String {
    let mut said = if claimed.is_empty() {
        "REWARDS  none yet".to_owned()
    } else {
        // One a line, under each other, so two never wrap in the side panel.
        format!(
            "REWARDS  {}",
            claimed
                .iter()
                .map(|&kind| reward(kind))
                .collect::<Vec<_>>()
                .join("\n         ")
        )
    };
    if let Some(owed) = owed {
        let tiles = if owed == 1 { "TILE" } else { "TILES" };
        said.push_str(&format!("\nROGUE IS OWED {owed} {tiles}"));
    }
    said
}

/// The Rogue board's account of what each team owes it.
#[must_use]
pub(super) fn owed_to_rogue(owed: &[(u8, u32)]) -> String {
    format!(
        "OWED  {}",
        owed.iter()
            .map(|(team, tiles)| format!("TEAM {}: {tiles}", team + 1))
            .collect::<Vec<_>>()
            .join("  /  ")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_has_a_name_and_a_line() {
        for kind in TileShape::ALL.into_iter().map(CardKind::Tile).chain([
            CardKind::Door,
            CardKind::Station,
            CardKind::Stair,
            CardKind::Directive,
            CardKind::Sensor,
            CardKind::Surge,
        ]) {
            assert!(!card_name(kind).is_empty());
            assert!(!card_detail(kind).is_empty());
        }
    }

    #[test]
    fn a_refusal_says_why_and_a_legal_cell_says_so() {
        assert_eq!(verdict(None), "Ready to play.");
        assert_eq!(
            verdict(Some(Refusal::Architect(CommandRefusal::Observed))),
            "Not here: an Observer is holding that tile in view."
        );
        assert!(
            verdict(Some(Refusal::Architect(CommandRefusal::UnknownTarget))).contains("outside")
        );
    }

    #[test]
    fn the_cooldown_counts_down_in_seconds() {
        assert_eq!(cooldown(0), "READY");
        assert_eq!(cooldown(150), "RECHARGING  2.5 s");
    }

    #[test]
    fn the_rewards_line_names_each_claim_and_the_debt() {
        assert_eq!(rewards(&[], None), "REWARDS  none yet");
        assert_eq!(
            rewards(&[WonderKind::Generator, WonderKind::Archive], Some(1)),
            "REWARDS  COOLDOWN 3/5\n         FREE DISCARDS\nROGUE IS OWED 1 TILE"
        );
        assert_eq!(
            owed_to_rogue(&[(0, 3), (1, 0)]),
            "OWED  TEAM 1: 3  /  TEAM 2: 0"
        );
    }

    #[test]
    fn everything_it_prints_is_in_the_shipped_font() {
        let mut printed = vec![
            verdict(None),
            cooldown(90),
            rewards(&WonderKind::ALL, Some(4)),
            collapse(2.5),
            owed_to_rogue(&[(0, 1), (1, 2)]),
        ];
        for pad in [false, true] {
            printed.push(controls(pad, false).to_owned());
            printed.push(controls(pad, true).to_owned());
            for action in [
                DeskButton::FloorDown,
                DeskButton::FloorUp,
                DeskButton::TurnLeft,
                DeskButton::TurnRight,
                DeskButton::Play,
                DeskButton::Cancel,
                DeskButton::Answer,
                DeskButton::Look,
            ] {
                printed.push(button_label(action, pad).to_owned());
            }
        }
        for kind in TileShape::ALL.into_iter().map(CardKind::Tile).chain([
            CardKind::Door,
            CardKind::Station,
            CardKind::Stair,
            CardKind::Cistern,
            CardKind::Chargeworks,
            CardKind::ArchiveWell,
            CardKind::Directive,
            CardKind::Sensor,
            CardKind::Surge,
        ]) {
            printed.push(card_name(kind).to_owned());
            printed.push(card_detail(kind).to_owned());
        }
        for text in printed {
            assert!(text.is_ascii(), "{text}");
        }
    }
}
