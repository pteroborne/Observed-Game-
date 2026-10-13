//! The prison: a lobby in the facility, and a maze in another space.
//!
//! In a match that sends catches to prison, a Guardian's catch does not return a body to
//! safe ground. The body wakes in its team's prison maze, a sealed space with its own
//! lattice, geometry and colliders, and walks out of it into the prison lobby, a room on
//! the facility's ground floor. A teammate who reaches the lobby and holds it for
//! [`LOBBY_HOLD_TICKS`] brings every jailed member of the team out at once.
//!
//! One maze per team. It is carved fresh when a catch finds the team's prison empty, and
//! a teammate caught while it is occupied joins whoever is already inside. Guardians do
//! not enter the lobby (`guardian.rs`), so it cannot be camped.
//!
//! See `docs/architect_ascent_design.md`, section 3.

use std::collections::{BTreeMap, BTreeSet};

use glam::{Vec2, Vec3};
use observed_content::ArchitectureRegister;
use observed_core::{PlayerId, TeamId};
mod carving;

use observed_facility::hex_wfc::maze::{maze_entry, maze_exit};
use observed_facility::hex_wfc::{HexCoord, HexWfcWorld};
use observed_hex::hex_origin;
use observed_traversal::FpsBody;
use observed_traversal::rapier_controller::{RapierTraversalScene, step_character_with_settings};
use player_input::PlayerIntent;

use super::super::geometry::HexWfcGeometrySnapshot;
use super::movement::horizontal_cell;
use super::{
    FIXED_DT, FLOOR_SLAB_TOP, HexBodyPlace, HexMatchEvent, HexMatchEventKind, HexWfcMatch,
    clear_spawn_position,
};

/// How long a teammate must stand in the lobby to break the team out: three seconds,
/// long enough to be seen and contested, short enough to be worth the walk.
pub const LOBBY_HOLD_TICKS: u16 = 180;
/// The maze's lattice. Its shortest way out is sixteen to twenty-four halls, about thirty
/// seconds walked straight, so a lone escape with its wrong turns takes a minute or so.
pub const MAZE_COLS: u16 = 9;
pub const MAZE_ROWS: u16 = 7;
/// Every prison hall, whatever district the facility above is in.
pub const MAZE_REGISTER: ArchitectureRegister = ArchitectureRegister::FacetMonument;

#[derive(Clone, Debug)]
pub struct HexPrison {
    /// The lobby room's cells.
    pub lobby: BTreeSet<HexCoord>,
    /// Where a released body appears.
    pub lobby_anchor: HexCoord,
    pub mazes: BTreeMap<TeamId, HexPrisonMaze>,
    /// How long a teammate has stood in the lobby while the team had someone jailed.
    pub lobby_hold: BTreeMap<TeamId, u16>,
    /// A lobby of each team's own, where a match gives them one: an Ascent opening's corner
    /// pockets (`ascent::plan`). A caught body comes back to its own corner, as in the
    /// Opening Lab, rather than to a lobby that might be nearer the stair than it was.
    /// Empty: every team shares `lobby`.
    pub team_lobbies: BTreeMap<TeamId, HexCoord>,
    /// Each team's next maze, carved ahead of the catch that needs it (`carving`).
    next: BTreeMap<TeamId, carving::Carving>,
}

impl HexPrison {
    /// Where `team`'s released bodies appear: its own lobby, or the shared one.
    #[must_use]
    pub fn anchor_for(&self, team: TeamId) -> HexCoord {
        self.team_lobbies
            .get(&team)
            .copied()
            .unwrap_or(self.lobby_anchor)
    }

    /// Whether `cell` is `team`'s lobby: its own, or the shared one.
    #[must_use]
    pub fn in_lobby_of(&self, team: TeamId, cell: HexCoord) -> bool {
        self.team_lobbies
            .get(&team)
            .map_or_else(|| self.lobby.contains(&cell), |&own| own == cell)
    }
}

/// One team's maze: a world of its own, drawn and collided like the facility.
#[derive(Clone, Debug)]
pub struct HexPrisonMaze {
    pub world: HexWfcWorld,
    pub geometry: HexWfcGeometrySnapshot,
    pub(in crate::hex_wfc::model) physics: RapierTraversalScene,
}

impl HexPrisonMaze {
    /// Where a caught body wakes.
    #[must_use]
    pub const fn entry(&self) -> HexCoord {
        maze_entry(&self.world)
    }

    /// The hall that leads out to the lobby.
    #[must_use]
    pub const fn exit(&self) -> HexCoord {
        maze_exit(&self.world)
    }
}

impl HexPrison {
    /// The lobby is the ground-floor tile nearest the facility's centre that a body can
    /// walk to from the spawn; if that tile is part of a stamped room, the whole room.
    ///
    /// A tile rather than a room of its own, because the solver does not put a room at the
    /// centre of the ground floor: at production scale the ground floor holds the start
    /// room at the spawn corner and one other, so "the room nearest the centre" was a
    /// corner, and often the start room itself.
    fn new(world: &HexWfcWorld) -> Self {
        let centre = Vec3::from_array(hex_origin(HexCoord {
            q: world.config.cols / 2,
            r: world.config.rows / 2,
            level: 0,
        }));
        let from_centre = |cell: &HexCoord| {
            let at = Vec3::from_array(hex_origin(*cell));
            Vec2::new(at.x - centre.x, at.z - centre.z).length()
        };
        let spawn = world.config.spawn();
        let mut ground: Vec<HexCoord> = world
            .placements
            .iter()
            .filter(|(cell, placement)| cell.level == 0 && placement.space.built())
            .map(|(&cell, _)| cell)
            .collect();
        ground.sort_by(|a, b| {
            from_centre(a)
                .partial_cmp(&from_centre(b))
                .expect("distances are finite")
                .then(a.cmp(b))
        });
        let tile = ground
            .into_iter()
            .find(|&cell| world.route_between(spawn, cell).is_some())
            .unwrap_or(spawn);
        let room = world
            .blueprints
            .iter()
            .find(|blueprint| blueprint.cells.contains(&tile));
        let lobby = room.map_or_else(
            || BTreeSet::from([tile]),
            |room| room.cells.iter().copied().collect(),
        );
        Self {
            lobby,
            lobby_anchor: tile,
            mazes: BTreeMap::new(),
            lobby_hold: BTreeMap::new(),
            team_lobbies: BTreeMap::new(),
            next: BTreeMap::new(),
        }
    }
}

impl HexWfcMatch {
    /// From here a Guardian's catch sends a body to its team's prison maze, and a fall
    /// through the whole facility loses it. Must be called before tick zero.
    pub fn send_catches_to_prison(&mut self) {
        assert_eq!(self.tick, 0, "a match has a prison from tick zero or never");
        // Made already, with lobbies of the teams' own (`give_teams_lobbies`).
        if self.prison.is_some() {
            return;
        }
        let mut prison = HexPrison::new(&self.facility);
        for &team in self.teams.keys() {
            prison.next.insert(
                team,
                carving::Carving::start(self.seed, team, 0, &self.content),
            );
        }
        self.prison = Some(prison);
    }

    /// Which space a player's body is in.
    #[must_use]
    pub fn body_place(&self, player: PlayerId) -> Option<HexBodyPlace> {
        self.players.get(&player).map(|state| state.place)
    }

    /// Put a caught body in its team's maze, carving a fresh one if nobody is inside.
    ///
    /// A Guardian's catch does this. It is public so that evidence captures can stage a
    /// jailing without first steering the Guardian's choice of target.
    pub fn jail(&mut self, id: PlayerId) {
        assert!(self.prison.is_some(), "only a match with a prison jails");
        let team = self.players[&id].team;
        let inside = self
            .players
            .values()
            .filter(|player| player.team == team && player.place == HexBodyPlace::Prison)
            .count();
        let fresh = inside == 0;
        let (seed, content) = (self.seed, self.content.clone());
        let prison = self.prison.as_mut().expect("only a prison match jails");
        if fresh {
            // The maze carved ahead for this catch, and the next one started behind it.
            let carving = prison
                .next
                .remove(&team)
                .unwrap_or_else(|| carving::Carving::start(seed, team, 0, &content));
            let ordinal = carving.ordinal;
            prison.mazes.insert(team, carving.take(&content));
            prison.next.insert(
                team,
                carving::Carving::start(seed, team, ordinal + 1, &content),
            );
        }
        let maze = &prison.mazes[&team];
        let entry = maze.entry();
        let position = spawn_in(
            &maze.physics,
            entry,
            &content.traversal_config(),
            u8::try_from(inside).unwrap_or(u8::MAX),
        );
        self.place_body(id, HexBodyPlace::Prison, entry, position);
        self.push_prison_event(HexMatchEventKind::PlayerJailed, id, entry);
    }

    /// Give each team a lobby of its own, at `lobbies`' cells, before the first tick: a
    /// prison made here stands, and the rules read these as its lobby (`AscentRules::new`).
    pub fn give_teams_lobbies(&mut self, lobbies: BTreeMap<TeamId, HexCoord>) {
        self.send_catches_to_prison();
        let prison = self.prison.as_mut().expect("just made");
        prison.lobby = lobbies.values().copied().collect();
        if let Some(&first) = lobbies.values().next() {
            prison.lobby_anchor = first;
        }
        prison.team_lobbies = lobbies;
    }

    /// Bring a jailed body out into its team's lobby.
    fn release(&mut self, id: PlayerId, kind: HexMatchEventKind) {
        let prison = self.prison.as_ref().expect("only a prison match releases");
        let team = self.players[&id].team;
        let anchor = prison.anchor_for(team);
        let crowd = self
            .players
            .values()
            .filter(|player| player.in_facility() && prison.in_lobby_of(team, player.cell))
            .count();
        let position = spawn_in(
            &self.physics,
            anchor,
            &self.content.traversal_config(),
            u8::try_from(crowd).unwrap_or(u8::MAX),
        );
        self.place_body(id, HexBodyPlace::Facility, anchor, position);
        self.push_prison_event(kind, id, anchor);
    }

    /// Lose a body to true void, as a fall through the whole facility does. Public so that
    /// evidence captures and tests can stage a corruption without walking a body off an
    /// edge, as [`Self::jail`] stages a catch.
    pub fn drop_into_void(&mut self, id: PlayerId) {
        if self
            .players
            .get(&id)
            .is_some_and(super::HexPlayerState::in_facility)
        {
            self.lose(id);
        }
    }

    /// A body fell through the whole facility. It stays where it is, out of play.
    pub(super) fn lose(&mut self, id: PlayerId) {
        let cell = self.players[&id].cell;
        self.players.get_mut(&id).expect("player").place = HexBodyPlace::Void;
        self.push_prison_event(HexMatchEventKind::PlayerLost, id, cell);
    }

    /// Walk a jailed body through its maze, against the maze's own colliders.
    pub(super) fn move_jailed(&mut self, id: PlayerId, intent: PlayerIntent) {
        let team = self.players[&id].team;
        let profile = self.content.traversal_profile();
        let config = profile.controller();
        let prison = self.prison.as_ref().expect("a jailed body has a prison");
        let maze = &prison.mazes[&team];
        let body = self.bodies.get_mut(&id).expect("body");
        step_character_with_settings(
            &maze.physics,
            body,
            intent,
            &config,
            profile.rapier(),
            FIXED_DT,
        );
        let body = *body;
        // A maze is sealed, but a body that somehow leaves it wakes at the entry again.
        if !body.position.is_finite() || body.position.y < -4.0 {
            let entry = maze.entry();
            let position = spawn_in(&maze.physics, entry, &self.content.traversal_config(), 0);
            self.place_body(id, HexBodyPlace::Prison, entry, position);
            return;
        }
        let cell = horizontal_cell(maze.world.config, body.position, 0)
            .filter(|cell| maze.world.placements[cell].space.built());
        let player = self.players.get_mut(&id).expect("player");
        if let Some(cell) = cell {
            player.cell = cell;
        }
        player.position = body.position;
        player.yaw = body.yaw;
        player.pitch = body.pitch;
    }

    /// Catches become jailings; the maze's way out and the lobby hold become releases.
    pub(super) fn step_prison(&mut self) {
        if self.prison.is_none() {
            return;
        }
        let caught: Vec<PlayerId> = self
            .recent_events
            .iter()
            .filter(|event| event.kind == HexMatchEventKind::GuardianCatch)
            .filter_map(|event| event.player)
            .collect();
        for id in caught {
            self.jail(id);
        }

        let prison = self.prison.as_ref().expect("checked above");
        let out: Vec<PlayerId> = self
            .players
            .values()
            .filter(|player| {
                player.place == HexBodyPlace::Prison
                    && player.cell == prison.mazes[&player.team].exit()
            })
            .map(|player| player.id)
            .collect();
        for id in out {
            self.release(id, HexMatchEventKind::PlayerReleased);
        }

        for team in self.teams.keys().copied().collect::<Vec<_>>() {
            let prison = self.prison.as_ref().expect("checked above");
            let jailed: Vec<PlayerId> = self
                .players
                .values()
                .filter(|player| player.team == team && player.place == HexBodyPlace::Prison)
                .map(|player| player.id)
                .collect();
            let held = self.players.values().any(|player| {
                player.team == team && player.in_facility() && prison.in_lobby_of(team, player.cell)
            });
            let prison = self.prison.as_mut().expect("checked above");
            let hold = prison.lobby_hold.entry(team).or_default();
            if !held || jailed.is_empty() {
                *hold = 0;
                continue;
            }
            *hold += 1;
            if *hold < LOBBY_HOLD_TICKS {
                continue;
            }
            *hold = 0;
            for id in jailed {
                self.release(id, HexMatchEventKind::Jailbreak);
            }
        }
    }

    fn place_body(&mut self, id: PlayerId, place: HexBodyPlace, cell: HexCoord, position: Vec3) {
        let player = self.players.get_mut(&id).expect("player");
        player.place = place;
        player.cell = cell;
        player.position = position;
        let body = FpsBody::spawned(position, player.yaw);
        self.bodies.insert(id, body);
        self.stranded_ticks.insert(id, 0);
        self.stuck_ticks.insert(id, 0);
        self.progress_anchor.insert(id, position);
    }

    fn push_prison_event(&mut self, kind: HexMatchEventKind, player: PlayerId, cell: HexCoord) {
        self.recent_events.push(HexMatchEvent {
            tick: self.tick,
            kind,
            player: Some(player),
            cell: Some(cell),
        });
    }
}

/// A clear standing place in `cell`, spread by `index` so bodies do not stack.
fn spawn_in(
    physics: &RapierTraversalScene,
    cell: HexCoord,
    config: &observed_traversal::FpsConfig,
    index: u8,
) -> Vec3 {
    let origin = Vec3::from_array(hex_origin(cell));
    clear_spawn_position(physics, origin, config, index)
        .unwrap_or(origin + Vec3::Y * (FLOOR_SLAB_TOP + config.half_height))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hex_wfc::HexMatchContent;
    use observed_facility::hex_wfc::maze::braided_maze;

    fn production_content() -> std::sync::Arc<HexMatchContent> {
        std::sync::Arc::new(HexMatchContent::from_runtime_catalog(
            crate::hex_wfc::test_catalog().clone(),
        ))
    }

    /// The compatibility corpus the other tests use is not what ships. Every maze must
    /// build from the committed catalogue, in the prison's own register.
    /// Every maze builds from the committed catalogue, and is sealed: no wall of it comes
    /// down onto the rock around it, and no railing stands on its edge. The facility's
    /// open-air rules would open both onto a sky the prison does not have.
    #[test]
    fn every_maze_builds_from_the_committed_catalogue_sealed() {
        use crate::hex_wfc::HexPiecePart;
        let content = production_content();
        for seed in 0..24 {
            let world = braided_maze(seed, MAZE_COLS, MAZE_ROWS, MAZE_REGISTER);
            let geometry = HexWfcGeometrySnapshot::project_with_rooms(
                &world,
                content.cells(),
                content.rooms(),
            )
            .unwrap_or_else(|error| panic!("seed {seed}: {error:?}"));
            let open = geometry
                .pieces
                .iter()
                .filter(|piece| {
                    matches!(
                        piece.part,
                        HexPiecePart::Lip
                            | HexPiecePart::Rail
                            | HexPiecePart::Guard
                            | HexPiecePart::Walkway
                            | HexPiecePart::Truss
                    )
                })
                .count();
            assert_eq!(
                open, 0,
                "seed {seed}: {open} open-edge pieces in a sealed maze"
            );
        }
    }

    /// The small test facilities have rooms everywhere; a production one does not. At
    /// production scale the lobby still sits at the ground floor's centre, and a body can
    /// walk to it from the spawn.
    #[test]
    fn at_production_scale_the_lobby_is_the_ground_floors_centre() {
        let content = production_content();
        for seed in [1u64, 11] {
            let config = crate::hex_wfc::HexMatchConfig {
                wfc: observed_facility::hex_wfc::HexWfcConfig::arc_default(),
                ..crate::hex_wfc::HexMatchConfig::default()
            };
            let mut game = HexWfcMatch::new_with_content(seed, config, content.clone())
                .expect("the production facility solves");
            game.send_catches_to_prison();
            let lobby = game.prison.as_ref().expect("just made").lobby_anchor;
            let centre = HexCoord {
                q: game.facility.config.cols / 2,
                r: game.facility.config.rows / 2,
                level: 0,
            };
            assert_eq!(lobby.level, 0, "seed {seed}");
            assert!(
                observed_hex::travel_distance(lobby, centre) <= 2,
                "seed {seed}: the lobby {lobby:?} is far from the centre"
            );
            assert!(
                game.facility
                    .route_between(game.facility.config.spawn(), lobby)
                    .is_some(),
                "seed {seed}: nobody can walk to the lobby"
            );
        }
    }
}
