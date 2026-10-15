//! The Architect's board: the building as the team knows it, at the isometric pitch.
//!
//! Drawn by its own camera on its own render layer over the world, and lit by its own
//! key the way `architect_lab` lights its board. The building itself - the real tiles, cut
//! away, as remembered - is `building`'s, and the play being made over it is `overlay`'s;
//! this module frames the board and draws the floor's marks (`BoardMark`): the team's
//! Observers as eyes and the Guardians they can see as pyramids, each on a base in its
//! colour, the generator, stations and summit as tokens (`tokens`), contradictions, the
//! prison lobby and the summit as rings on the deck, deployed doors (a bar across the
//! doorway closed, two posts open), a chevron on a stair or ramp (green up, muted down),
//! and a dark plate on a known cell with nothing built. Rebuilt when any of them change.

use std::hash::{Hash, Hasher};

use bevy::camera::visibility::RenderLayers;
use bevy::prelude::*;
use observed_hex::{HexCoord, PortClass, hex_origin};
use observed_match::ascent::sim::{DoorState, ObserverState};
use observed_style::architect::{Role, color};

use super::ArchitectDesk;
use super::feedback::Pulse;
use super::pick::{self, BOARD_ORIGIN, CELL_RADIUS, Framing, Margins};
use crate::GameState;
use crate::hex_wfc::equipment::{hex_prism, hex_ring};
use crate::hex_wfc::sim::HexWfcRuntime;

/// The board's render layer, apart from the world's and the survivor map's.
pub(super) const BOARD_LAYER: usize = 3;
/// A request's beacon: a pillar over the cell, tall enough to find from across a floor.
const BEACON: Vec3 = Vec3::new(1.8, 20.0, 1.8);
/// A Rogue sensor's eye: larger than an Observer's, so it reads from across a floor.
const SENSOR_EYE: Vec3 = Vec3::splat(2.2);
/// How fast the board glides to a new framing: the share of the gap closed per second.
const GLIDE: f32 = 4.0;
/// How many cells about the team's ground the board frames, to build ahead into.
const AROUND: u16 = 4;
/// Above the world and the survivor map.
const BOARD_ORDER: isize = 2;
/// The desk the board leaves room for, in pixels: the top bar, the side panel, the hand,
/// and the card panel while a card is picked up.
#[must_use]
pub(super) fn margins(lifted: bool) -> Margins {
    Margins {
        left: super::desk::PANEL_WIDTH,
        right: if lifted {
            super::desk::CARD_PANEL_WIDTH + 2.0 * super::desk::GAP
        } else {
            0.0
        },
        bottom: super::desk::HAND_HEIGHT,
        top: super::desk::TOP_BAR,
    }
}

#[derive(Component)]
pub(super) struct BoardCamera;

#[derive(Component)]
pub(super) struct BoardMark;

/// Shared meshes, what was last drawn, and where the camera stands.
#[derive(Resource)]
pub(in crate::hex_wfc) struct Board {
    pub(super) ring: Handle<Mesh>,
    plate: Handle<Mesh>,
    pub(super) thin_ring: Handle<Mesh>,
    bar: Handle<Mesh>,
    eye: Handle<Mesh>,
    pyramid: Handle<Mesh>,
    disc: Handle<Mesh>,
    pub(super) marks_signature: u64,
    pub(super) play_signature: u64,
    /// The framing and the window it was made for.
    pub framing: Option<(Framing, Vec2)>,
    /// Where the camera stands for that framing, for picking.
    pub camera: Transform,
    /// The desk the board is leaving room for, as it slides toward the desk's layout.
    pub margins: Option<Margins>,
}

pub(super) fn setup(
    mut commands: Commands,
    mut meshes: ResMut<Assets<Mesh>>,
    board: Option<Res<Board>>,
) {
    if board.is_some() {
        return;
    }
    let pyramid = Mesh::from(Tetrahedron::new(
        Vec3::new(0.0, 5.0, 0.0),
        Vec3::new(-2.6, 0.0, -1.5),
        Vec3::new(2.6, 0.0, -1.5),
        Vec3::new(0.0, 0.0, 3.0),
    ));
    commands.insert_resource(Board {
        ring: meshes.add(hex_ring(CELL_RADIUS - 0.5, CELL_RADIUS - 1.5, 0.05, 0.35)),
        plate: meshes.add(hex_prism(CELL_RADIUS - 0.6, CELL_RADIUS - 0.6, -0.4, 0.0)),
        thin_ring: meshes.add(hex_ring(CELL_RADIUS - 0.6, CELL_RADIUS - 1.1, 0.02, 0.2)),
        bar: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
        eye: meshes.add(Sphere::new(1.6)),
        pyramid: meshes.add(pyramid),
        disc: meshes.add(Cylinder::new(1.0, 1.0)),
        marks_signature: 0,
        play_signature: 0,
        framing: None,
        camera: Transform::default(),
        margins: None,
    });
    commands.spawn((
        BoardCamera,
        DespawnOnExit(GameState::HexWfc),
        Camera3d::default(),
        Camera {
            order: BOARD_ORDER,
            clear_color: color(Role::Background).into(),
            ..default()
        },
        Projection::Orthographic(OrthographicProjection::default_3d()),
        // The lab's studio ambience, whatever the facility's own is doing.
        AmbientLight {
            color: color(Role::Text),
            brightness: 360.0,
            ..default()
        },
        RenderLayers::layer(BOARD_LAYER),
        Transform::default(),
        Name::new("Architect board camera"),
    ));
    // The lab's studio: a key from high over the camera's shoulder.
    commands.spawn((
        DespawnOnExit(GameState::HexWfc),
        DirectionalLight {
            illuminance: 6_500.0,
            shadow_maps_enabled: true,
            ..default()
        },
        // The cards' miniatures are lit by it too, so the tile in hand looks like the tile
        // on the board.
        RenderLayers::from_layers(
            &std::iter::once(BOARD_LAYER)
                .chain(super::cards::layers())
                .collect::<Vec<_>>(),
        ),
        Transform::from_xyz(40.0, 90.0, 20.0).looking_at(Vec3::ZERO, Vec3::Y),
        Name::new("Architect board key"),
    ));
}

/// Frame the team's ground on the floor in view, and ease the camera to it: over the map
/// as the team explores, and up and down the climb as the floor changes.
///
/// The blueprints show the whole floor, and framed whole the team's corner of it is a
/// speck. Like a board game's table, the board centres the action: what the team has
/// walked, its Observers and this Architect's builds, with [`AROUND`] cells about them to
/// build into. Z or the wheel frames the whole floor (`ArchitectDesk::whole_floor`), as
/// does a floor the team has no ground on.
pub(super) fn frame(
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    windows: Query<&Window>,
    time: Res<Time>,
    mut board: ResMut<Board>,
    mut camera: Query<(&mut Transform, &mut Projection), With<BoardCamera>>,
) {
    let (Ok(window), Ok((mut transform, mut projection))) = (windows.single(), camera.single_mut())
    else {
        return;
    };
    let size = Vec2::new(window.width(), window.height());
    let config = runtime.match_state.facility.config;
    let margins = margins(desk.selected.is_some());
    let known = runtime.ascent.as_ref().and_then(|ascent| {
        let rules = ascent.rules();
        let knowledge = desk.knowledge(rules)?;
        let observers = rules
            .observers
            .values()
            .filter(|observer| desk.shows(observer, knowledge))
            .map(|observer| observer.cell);
        let ground: Vec<HexCoord> = knowledge
            .discovered_cells
            .iter()
            .chain(desk.built.keys())
            .copied()
            .chain(observers.clone())
            // An opening's stair, so its route is laid in view of where it goes.
            .chain(rules.opening_stair)
            .filter(|cell| cell.level == desk.floor)
            .collect();
        if desk.whole_floor || ground.is_empty() {
            let cells = knowledge.cells.keys().copied().chain(observers);
            return pick::frame(
                cells.filter(|cell| cell.level == desk.floor),
                desk.floor,
                size,
                margins,
            );
        }
        let corners = pick::around(&ground, AROUND, (config.cols, config.rows), desk.floor);
        pick::frame(corners, desk.floor, size, margins)
    });
    // Nothing known on this floor yet: the whole of it.
    let target = known.unwrap_or_else(|| {
        let corners = [
            (0, 0),
            (config.cols - 1, 0),
            (0, config.rows - 1),
            (config.cols - 1, config.rows - 1),
        ];
        pick::frame(
            corners.map(|(q, r)| HexCoord {
                q,
                r,
                level: desk.floor,
            }),
            desk.floor,
            size,
            margins,
        )
        .expect("a lattice has corners")
    });
    let target = pick::adjusted(target, desk.pan, desk.zoom);
    let (framing, margins) = match (board.framing, board.margins) {
        (Some((from, was)), Some(margins_were)) if was == size => (
            pick::ease(from, target, GLIDE, time.delta_secs()),
            margins_were.toward(margins, GLIDE * time.delta_secs()),
        ),
        _ => (target, margins),
    };
    board.framing = Some((framing, size));
    board.margins = Some(margins);
    board.camera = pick::camera(framing, margins);
    *transform = board
        .camera
        .with_translation(board.camera.translation + BOARD_ORIGIN);
    *projection = Projection::Orthographic(OrthographicProjection {
        scale: framing.metres_per_pixel,
        near: 1.0,
        far: 3_000.0,
        ..OrthographicProjection::default_3d()
    });
}

/// Redraw the floor's marks, when they have changed.
pub(super) fn draw_marks(
    mut commands: Commands,
    desk: Res<ArchitectDesk>,
    runtime: Res<HexWfcRuntime>,
    mut board: ResMut<Board>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    drawn: Query<Entity, With<BoardMark>>,
) {
    let Some(ascent) = runtime.ascent.as_ref() else {
        return;
    };
    let rules = ascent.rules();
    let Some(knowledge) = desk.knowledge(rules) else {
        return;
    };
    let floor = desk.floor;
    let mut hasher = std::hash::DefaultHasher::new();
    floor.hash(&mut hasher);
    for (&cell, known) in knowledge
        .cells
        .iter()
        .filter(|(cell, _)| cell.level == floor)
    {
        let believed = desk.believed(cell, Some(known));
        (cell, believed.map(|p| (p.up, p.down, p.space.built()))).hash(&mut hasher);
    }
    rules.contradictions.hash(&mut hasher);
    for observer in rules.observers.values() {
        (observer.cell, observer.state == ObserverState::Active).hash(&mut hasher);
    }
    knowledge.visible_guardians.hash(&mut hasher);
    // Where they stand, too: a Guardian that walks on while still in sight moves its piece.
    for id in &knowledge.visible_guardians {
        rules
            .guardians
            .get(id)
            .map(|guardian| guardian.cell)
            .hash(&mut hasher);
    }
    rules.economy.is_powered(floor).hash(&mut hasher);
    // An opening's prizes and dangers (`tokens`).
    for wonder in &rules.wonders {
        wonder.claimed_by.hash(&mut hasher);
    }
    for lair in &rules.lairs {
        lair.released.is_some().hash(&mut hasher);
    }
    rules.rogue_tiles.hash(&mut hasher);
    let collapse = rules
        .next_retraction()
        .filter(|cell| cell.level == floor && rules.next_retraction_tick.is_some());
    collapse.hash(&mut hasher);
    for (key, state) in &rules.doors {
        (key.cell, key.face, *state == DoorState::Open).hash(&mut hasher);
    }
    let requests = super::requests::team_requests(ascent.session(), &desk);
    for request in &requests {
        (request.target, request.created_at, request.acknowledged_by).hash(&mut hasher);
    }
    // Only the Rogue's own board is told where its Guardians were sent.
    let directed = rules
        .directed
        .filter(|directive| desk.rogue && directive.cell.level == floor)
        .map(|directive| directive.cell);
    directed.hash(&mut hasher);
    // Its sensors too: where each is, whether it is live and whether it sees someone.
    let sensors: Vec<(HexCoord, bool, bool)> = rules
        .sensors
        .keys()
        .filter(|cell| desk.rogue && cell.level == floor)
        .map(|&cell| (cell, rules.sensor_live(cell), rules.sensor_watching(cell)))
        .collect();
    sensors.hash(&mut hasher);
    let signature = hasher.finish();
    if signature == board.marks_signature {
        return;
    }
    board.marks_signature = signature;
    for entity in &drawn {
        commands.entity(entity).despawn();
    }

    let layer = RenderLayers::layer(BOARD_LAYER);
    let mut paint = |role: Role| materials.add(signal(role));
    let spawn = |commands: &mut Commands, mesh: &Handle<Mesh>, material, at: Transform| {
        commands.spawn((
            BoardMark,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(mesh.clone()),
            MeshMaterial3d(material),
            at,
            layer.clone(),
        ));
    };
    let on_deck = |cell: HexCoord, rise: f32| {
        let at = hex_origin(cell);
        BOARD_ORIGIN + Vec3::new(at[0], pick::deck(cell.level) + rise, at[2])
    };

    // A known cell with nothing built in it is a dark plate, so a play there has
    // somewhere to land; stairs and ramps get a chevron up where the climb goes on, green
    // because it is the way to the summit, and a muted one down.
    let plate = paint(Role::Context);
    let climb = paint(Role::Valid);
    let descend = paint(Role::Muted);
    for (&cell, known) in knowledge
        .cells
        .iter()
        .filter(|(cell, _)| cell.level == floor)
    {
        let Some(placement) = desk.believed(cell, Some(known)) else {
            continue;
        };
        if !placement.space.built() {
            // Outside an opening's hexagon is rock, not ground to build on: no plate.
            let rock = rules.opening_hexagon.is_some_and(|(centre, radius)| {
                cell.level == centre.level
                    && observed_hex::lateral_distance(cell, centre) > u32::from(radius)
            });
            if !rock {
                spawn(
                    &mut commands,
                    &board.plate,
                    plate.clone(),
                    Transform::from_translation(on_deck(cell, 0.0)),
                );
            }
            continue;
        }
        for (port, up, material) in [
            (placement.up, true, &climb),
            (placement.down, false, &descend),
        ] {
            if port != PortClass::Sealed {
                for bar in chevron(on_deck(cell, 3.2), up) {
                    spawn(&mut commands, &board.bar, material.clone(), bar);
                }
            }
        }
    }

    // Deployed doors on doorways the team knows: closed is a bar across the doorway, open
    // is its two posts either side, so the state reads by shape before colour.
    let door = paint(Role::Fixture);
    for (key, state) in rules
        .doors
        .iter()
        .filter(|(key, _)| key.cell.level == floor)
    {
        if !knowledge.cells.contains_key(&key.cell) {
            continue;
        }
        let angle = pick::face_angle(key.face);
        let outward = Vec3::new(angle.cos(), 0.0, angle.sin());
        let across = Quat::from_rotation_y(-angle);
        let at = on_deck(key.cell, 1.6) + outward * 6.9;
        match state {
            DoorState::Closed => spawn(
                &mut commands,
                &board.bar,
                door.clone(),
                Transform::from_translation(at)
                    .with_rotation(across)
                    .with_scale(Vec3::new(0.7, 3.2, 5.6)),
            ),
            DoorState::Open => {
                let side = across * Vec3::Z * 2.6;
                for post in [at + side, at - side] {
                    spawn(
                        &mut commands,
                        &board.bar,
                        door.clone(),
                        Transform::from_translation(post)
                            .with_rotation(across)
                            .with_scale(Vec3::new(0.7, 3.2, 0.7)),
                    );
                }
            }
        }
    }

    // A request is a beacon over the cell it is about, in its kind's colour, breathing
    // until the Architect answers it.
    for request in requests.iter().filter(|r| r.target.level == floor) {
        let role = super::requests::role(request.kind);
        let mut beacon = commands.spawn((
            BoardMark,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(board.bar.clone()),
            MeshMaterial3d(paint(role)),
            Transform::from_translation(on_deck(request.target, 10.0)).with_scale(BEACON),
            layer.clone(),
        ));
        if request.acknowledged_by.is_none() {
            beacon.insert(Pulse {
                role,
                scale: BEACON,
            });
        }
        commands.spawn((
            BoardMark,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(board.ring.clone()),
            MeshMaterial3d(paint(role)),
            Transform::from_translation(on_deck(request.target, 0.12)),
            layer.clone(),
        ));
    }

    // Red beacons, breathing: over the next tile to retract while the collapse clock runs
    // (`readout::collapse_due` says when), and over the cell the Rogue's directive sends
    // its Guardians to, until one arrives.
    for cell in collapse.into_iter().chain(directed) {
        commands.spawn((
            BoardMark,
            Pulse {
                role: Role::Guardian,
                scale: BEACON,
            },
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(board.bar.clone()),
            MeshMaterial3d(paint(Role::Guardian)),
            Transform::from_translation(on_deck(cell, 10.0)).with_scale(BEACON),
            layer.clone(),
        ));
    }

    // The Rogue's sensors: a red eye - the Rogue's, against the Observers' cyan - over each,
    // breathing while it sees someone, grey while its floor is dark; and a thin red ring
    // on every cell a live one watches.
    for &(cell, live, watching) in &sensors {
        let role = if live { Role::Guardian } else { Role::Muted };
        let mut eye = commands.spawn((
            BoardMark,
            DespawnOnExit(GameState::HexWfc),
            Mesh3d(board.eye.clone()),
            MeshMaterial3d(paint(role)),
            Transform::from_translation(on_deck(cell, 4.2)).with_scale(SENSOR_EYE),
            layer.clone(),
        ));
        if watching {
            eye.insert(Pulse {
                role,
                scale: SENSOR_EYE,
            });
        }
        if live {
            let watched = paint(Role::Guardian);
            for seen in rules.sensor_sight(cell) {
                spawn(
                    &mut commands,
                    &board.thin_ring,
                    watched.clone(),
                    Transform::from_translation(on_deck(seen, 0.14)),
                );
            }
        }
    }

    // The lab's legend: red is trouble, violet the prison, green the way up, cyan an eye
    // and a red pyramid a Guardian. A contradiction breathes (`feedback::pulse`).
    for &cell in rules.contradictions.iter().filter(|c| c.level == floor) {
        if knowledge.cells.contains_key(&cell) {
            commands.spawn((
                BoardMark,
                Pulse::ring(Role::Guardian),
                DespawnOnExit(GameState::HexWfc),
                Mesh3d(board.ring.clone()),
                MeshMaterial3d(paint(Role::Guardian)),
                Transform::from_translation(on_deck(cell, 0.1)),
                layer.clone(),
            ));
        }
    }
    let mut ring = |commands: &mut Commands, role: Role, cell: HexCoord| {
        let material = paint(role);
        spawn(
            commands,
            &board.ring,
            material,
            Transform::from_translation(on_deck(cell, 0.1)),
        );
    };
    for &cell in rules.prison.cells.iter().filter(|c| c.level == floor) {
        ring(&mut commands, Role::Prison, cell);
    }
    let summit = rules.world.config.exit();
    if summit.level == floor && knowledge.cells.contains_key(&summit) {
        ring(&mut commands, Role::Valid, summit);
    }
    let shows = |observer: &observed_match::ascent::sim::Observer| desk.shows(observer, knowledge);
    let team = (!desk.rogue).then_some(desk.team);
    for token in super::tokens::tokens(rules, knowledge, floor, team, shows, on_deck) {
        let mesh = match token.piece {
            super::tokens::Piece::Disc => &board.disc,
            super::tokens::Piece::Block => &board.bar,
        };
        spawn(&mut commands, mesh, paint(token.role), token.at);
    }
    let eye = paint(Role::Observer);
    for observer in rules.observers.values() {
        if desk.shows(observer, knowledge)
            && observer.state == ObserverState::Active
            && observer.cell.level == floor
        {
            spawn(
                &mut commands,
                &board.eye,
                eye.clone(),
                Transform::from_translation(on_deck(observer.cell, 2.6)),
            );
        }
    }
    let hunter = paint(Role::Guardian);
    for id in &knowledge.visible_guardians {
        if let Some(guardian) = rules.guardians.get(id)
            && guardian.cell.level == floor
        {
            spawn(
                &mut commands,
                &board.pyramid,
                hunter.clone(),
                Transform::from_translation(on_deck(guardian.cell, 0.5)),
            );
        }
    }
}

/// The lab's signal material: the role's own colour, unlit, so it reads the same in
/// light and shadow.
pub(super) fn signal(role: Role) -> StandardMaterial {
    StandardMaterial {
        base_color: color(role),
        unlit: true,
        ..default()
    }
}

/// The two bars of a chevron standing over a cell, pointing up (`up`) or down.
fn chevron(at: Vec3, up: bool) -> [Transform; 2] {
    let tilt = if up { 0.75 } else { -0.75 };
    let bar = |x: f32, lean: f32| {
        Transform::from_translation(at + Vec3::new(x, 0.0, 0.0))
            .with_rotation(Quat::from_rotation_z(lean))
            .with_scale(Vec3::new(3.4, 0.9, 0.9))
    };
    [bar(-1.1, tilt), bar(1.1, -tilt)]
}
