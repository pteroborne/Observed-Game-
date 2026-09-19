//! Tests for hex presentation setup, streaming residency, and teardown (see `mod.rs`).

use std::collections::BTreeSet;

use super::residency::{Reach, cell_in_stream_range, footprint_in_range, plan_residency};
use super::*;
use observed_hex::hex_origin;

fn catalog(
    footprints: impl IntoIterator<Item = (HexCoord, Vec<HexCoord>)>,
) -> shell::HexGeometryCatalog {
    shell::HexGeometryCatalog {
        generation: 0,
        cells: footprints
            .into_iter()
            .map(|(coord, footprint)| {
                (
                    coord,
                    shell::CellGeometryIndex {
                        footprint,
                        piece_indices: Vec::new(),
                        light_indices: Vec::new(),
                    },
                )
            })
            .collect(),
        boundary_piece_indices: Vec::new(),
    }
}

fn resident(coords: impl IntoIterator<Item = HexCoord>) -> BTreeMap<HexCoord, ResidentCell> {
    coords
        .into_iter()
        .map(|coord| {
            (
                coord,
                ResidentCell {
                    entity: Entity::PLACEHOLDER,
                    child_pieces: 1,
                },
            )
        })
        .collect()
}

#[test]
fn streaming_window_is_bounded() {
    // A cell directly under the runner is streamed; far plan distance or
    // level gap is culled.
    let close = HexCoord {
        q: 5,
        r: 5,
        level: 0,
    };
    let focus_position = Vec3::from_array(hex_origin(close));
    assert!(cell_in_stream_range(
        close,
        focus_position,
        0,
        STREAM_ENTER_RADIUS,
        STREAM_ENTER_LEVELS
    ));

    let far_plan = HexCoord {
        q: 45,
        r: 5,
        level: 0,
    };
    assert!(!cell_in_stream_range(
        far_plan,
        focus_position,
        0,
        STREAM_ENTER_RADIUS,
        STREAM_ENTER_LEVELS
    ));

    let far_level = HexCoord {
        q: 5,
        r: 5,
        level: 5,
    };
    assert!(!cell_in_stream_range(
        far_level,
        focus_position,
        0,
        STREAM_ENTER_RADIUS,
        STREAM_ENTER_LEVELS
    ));
}

#[test]
fn footprint_in_range_is_a_no_op_for_single_cell_footprints() {
    // An ordinary tile's footprint is always `[coord]`; the ANY-of-footprint
    // check used for whole-room modules must degrade to exactly the
    // single-cell check it replaced, near or far.
    let coord = HexCoord {
        q: 10,
        r: 10,
        level: 1,
    };
    let near_focus = Vec3::from_array(hex_origin(coord));
    assert_eq!(
        footprint_in_range(
            &[coord],
            near_focus,
            1,
            STREAM_ENTER_RADIUS,
            STREAM_ENTER_LEVELS
        ),
        cell_in_stream_range(
            coord,
            near_focus,
            1,
            STREAM_ENTER_RADIUS,
            STREAM_ENTER_LEVELS
        )
    );

    let far_focus = near_focus + Vec3::new(500.0, 0.0, 0.0);
    assert_eq!(
        footprint_in_range(
            &[coord],
            far_focus,
            1,
            STREAM_ENTER_RADIUS,
            STREAM_ENTER_LEVELS
        ),
        cell_in_stream_range(
            coord,
            far_focus,
            1,
            STREAM_ENTER_RADIUS,
            STREAM_ENTER_LEVELS
        )
    );
}

#[test]
fn footprint_in_range_covers_a_whole_room_footprint() {
    // A whole-room module's single presentation parent is keyed by its anchor,
    // which can sit far from the player while another footprint cell is
    // close — the room must still stream in, which is exactly the bug
    // this stream fixes (previously only the anchor coordinate was
    // checked, so a large room could vanish while the player stood in
    // one of its far corners).
    let anchor = HexCoord {
        q: 0,
        r: 0,
        level: 0,
    };
    let near_cell = HexCoord {
        q: 5,
        r: 5,
        level: 0,
    };
    let focus_position = Vec3::from_array(hex_origin(near_cell));

    assert!(!cell_in_stream_range(
        anchor,
        focus_position,
        0,
        STREAM_ENTER_RADIUS,
        STREAM_ENTER_LEVELS
    ));
    assert!(cell_in_stream_range(
        near_cell,
        focus_position,
        0,
        STREAM_ENTER_RADIUS,
        STREAM_ENTER_LEVELS
    ));
    assert!(footprint_in_range(
        &[anchor, near_cell],
        focus_position,
        0,
        STREAM_ENTER_RADIUS,
        STREAM_ENTER_LEVELS
    ));
}

#[test]
fn residency_hysteresis_keeps_a_cell_between_enter_and_exit_radii() {
    let focus = HexCoord::default();
    let focus_position = Vec3::from_array(hex_origin(focus));
    let edge = HexCoord {
        q: 2,
        r: 1,
        level: 0,
    };
    let catalog = catalog([(edge, vec![edge])]);

    let absent = plan_residency(
        &catalog,
        &BTreeMap::new(),
        focus_position,
        focus,
        CELL_SPAWN_BUDGET,
        CELL_DESPAWN_BUDGET,
        Reach::play(),
    );
    assert!(absent.spawn.is_empty());

    let present = plan_residency(
        &catalog,
        &resident([edge]),
        focus_position,
        focus,
        CELL_SPAWN_BUDGET,
        CELL_DESPAWN_BUDGET,
        Reach::play(),
    );
    assert!(present.despawn.is_empty());
    assert_eq!(present.desired_cells, 1);
}

#[test]
fn residency_plan_never_exceeds_the_cell_spawn_budget() {
    let focus = HexCoord::default();
    let focus_position = Vec3::from_array(hex_origin(focus));
    let catalog = catalog((0..20).map(|index| {
        let key = HexCoord {
            q: index,
            r: 0,
            level: 0,
        };
        // Artificially colocated footprints isolate the planner's budget rule.
        (key, vec![focus])
    }));
    let plan = plan_residency(
        &catalog,
        &BTreeMap::new(),
        focus_position,
        focus,
        3,
        CELL_DESPAWN_BUDGET,
        Reach::play(),
    );
    assert_eq!(plan.spawn.len(), 3);
    assert_eq!(plan.pending_cells, 20);
}

#[test]
fn occupied_room_footprint_is_never_retired_even_when_its_anchor_is_far() {
    let focus = HexCoord {
        q: 9,
        r: 9,
        level: 0,
    };
    let anchor = HexCoord::default();
    let catalog = catalog([(anchor, vec![anchor, focus])]);
    let plan = plan_residency(
        &catalog,
        &resident([anchor]),
        Vec3::from_array(hex_origin(focus)) + Vec3::new(500.0, 0.0, 0.0),
        focus,
        CELL_SPAWN_BUDGET,
        CELL_DESPAWN_BUDGET,
        Reach::play(),
    );
    assert!(plan.despawn.is_empty());
    assert_eq!(plan.desired_cells, 1);
}

fn test_runtime() -> crate::hex_wfc::sim::HexWfcRuntime {
    use crate::hex_wfc::sim::load_prototypes;
    use observed_core::PlayerId;
    use observed_match::hex_wfc::{HexBotDriver, HexMatchConfig, HexWfcMatch};
    use std::collections::BTreeSet;

    let prototypes = load_prototypes();
    let game = HexWfcMatch::new(
        44,
        HexMatchConfig {
            guardian: false,
            teams: 2,
            members_per_team: 1,
            ..HexMatchConfig::default()
        },
        &prototypes,
    )
    .expect("match generates");
    let local_player = PlayerId(0);
    let map_level = game.players[&local_player].cell.level;
    let presented_revisions = game.facility.cell_revisions.clone();
    crate::hex_wfc::sim::HexWfcRuntime {
        match_state: game,
        bot_driver: HexBotDriver::new(),
        local_player,
        pending_visual_cells: BTreeSet::new(),
        presented_revisions,
        status: String::new(),
        map_open: false,
        map_level,
        results_delay_frames: 0,
        networked: false,
        resync_attempts: 0,
    }
}

#[test]
fn cell_entity_count_falls_with_merged_hull_meshes() {
    let runtime = test_runtime();
    let catalog = shell::HexGeometryCatalog::build(&runtime);
    let mut world = World::default();
    let mut meshes = Assets::<Mesh>::default();
    let mut materials = Assets::<StandardMaterial>::default();
    let mut assets = HexWfcVisualAssets::for_test(&mut materials);

    // Pick a non-trivial cell with multiple raw pieces
    let (coord, cell_index) = catalog
        .cells
        .iter()
        .find(|(_, index)| index.piece_indices.len() >= 10)
        .expect("must have a cell with >= 10 raw pieces");

    let raw_piece_count = cell_index.piece_indices.len();
    assert!(
        raw_piece_count >= 10,
        "precondition: cell has multiple raw collider pieces (got {raw_piece_count})"
    );

    let requested = BTreeSet::from([*coord]);
    let mut queue = bevy::ecs::world::CommandQueue::default();
    let mut commands = Commands::new(&mut queue, &world);
    let spawned = shell::spawn_cells(
        &mut commands,
        &mut assets,
        &mut meshes,
        &runtime,
        &catalog,
        &requested,
    );
    queue.apply(&mut world);

    assert_eq!(spawned.len(), 1);
    let child_pieces = spawned[0].child_pieces;

    let mut query = world.query::<(
        Entity,
        &ChildOf,
        Option<&Mesh3d>,
        Option<&PointLight>,
        &Name,
    )>();
    let structural_hull_mesh_count = query
        .iter(&world)
        .filter(|(_, child_of, mesh, _, name)| {
            child_of.parent() == spawned[0].entity
                && mesh.is_some()
                && name.as_str().starts_with("Hex cell")
        })
        .count();

    // The cell's 24 raw collider hull pieces were merged into exactly 8 mesh entities
    // (Floor, Ceiling, and 6 perimeter walls), dropping structural hull entities by 66.7%.
    assert_eq!(raw_piece_count, 24);
    assert_eq!(structural_hull_mesh_count, 8);
    assert_eq!(child_pieces, 16);
    assert!(
        structural_hull_mesh_count < raw_piece_count,
        "structural hull meshes ({structural_hull_mesh_count}) must be strictly less than raw pieces ({raw_piece_count})"
    );
}

type ChildSnapshot = (
    Option<Handle<Mesh>>,
    Option<Handle<StandardMaterial>>,
    Transform,
    Option<super::spectate::Cutaway>,
    Name,
);

fn snapshot_children(world: &mut World, parent: Entity) -> Vec<ChildSnapshot> {
    let mut query = world.query::<(
        Entity,
        &ChildOf,
        Option<&Mesh3d>,
        Option<&MeshMaterial3d<StandardMaterial>>,
        &Transform,
        Option<&super::spectate::Cutaway>,
        &Name,
    )>();
    query
        .iter(world)
        .filter(|(_, child_of, ..)| child_of.parent() == parent)
        .map(|(_, _, mesh, mat, trans, cut, name)| {
            (
                mesh.map(|m| m.0.clone()),
                mat.map(|m| m.0.clone()),
                *trans,
                cut.copied(),
                name.clone(),
            )
        })
        .collect()
}

fn assert_children_match(expected: &[ChildSnapshot], actual: &[ChildSnapshot], context: &str) {
    assert_eq!(
        expected.len(),
        actual.len(),
        "child count mismatch in {context}"
    );
    for (i, (exp_mesh, exp_mat, exp_trans, exp_cut, exp_name)) in expected.iter().enumerate() {
        let (act_mesh, act_mat, act_trans, act_cut, act_name) = &actual[i];
        assert_eq!(
            exp_mesh, act_mesh,
            "rebuilt mesh handle must match cached mesh handle at index {i} in {context}"
        );
        assert_eq!(
            exp_mat, act_mat,
            "rebuilt material handle must match at index {i} in {context}"
        );
        assert_eq!(
            exp_trans.translation, act_trans.translation,
            "rebuilt transform must match at index {i} in {context}"
        );
        assert_eq!(
            exp_cut, act_cut,
            "rebuilt cutaway must match at index {i} in {context}"
        );
        assert_eq!(
            exp_name, act_name,
            "rebuilt name must match at index {i} in {context}"
        );
    }
}

#[test]
fn despawned_cell_rebuilds_identically_when_re_entered() {
    let runtime = test_runtime();
    let catalog = shell::HexGeometryCatalog::build(&runtime);
    let mut world = World::default();
    let mut meshes = Assets::<Mesh>::default();
    let mut materials = Assets::<StandardMaterial>::default();
    let mut assets = HexWfcVisualAssets::for_test(&mut materials);

    let coord = *catalog
        .cells
        .keys()
        .next()
        .expect("must have at least one cell in catalog");

    let requested = BTreeSet::from([coord]);
    let mut queue = bevy::ecs::world::CommandQueue::default();

    // First spawn:
    let mut commands = Commands::new(&mut queue, &world);
    let spawned1 = shell::spawn_cells(
        &mut commands,
        &mut assets,
        &mut meshes,
        &runtime,
        &catalog,
        &requested,
    );
    queue.apply(&mut world);

    let first_entity = spawned1[0].entity;
    let first_children = snapshot_children(&mut world, first_entity);
    assert_eq!(first_children.len(), spawned1[0].child_pieces);

    // Despawn the cell:
    world.entity_mut(first_entity).despawn();

    // Verify all children were despawned with the parent:
    let mut child_query = world.query::<&ChildOf>();
    let surviving = child_query
        .iter(&world)
        .filter(|child_of| child_of.parent() == first_entity)
        .count();
    assert_eq!(surviving, 0, "all child entities must be despawned");

    // Second spawn (cell re-entered):
    let mut commands = Commands::new(&mut queue, &world);
    let spawned2 = shell::spawn_cells(
        &mut commands,
        &mut assets,
        &mut meshes,
        &runtime,
        &catalog,
        &requested,
    );
    queue.apply(&mut world);

    let second_entity = spawned2[0].entity;
    assert_eq!(spawned1[0].child_pieces, spawned2[0].child_pieces);

    let second_children = snapshot_children(&mut world, second_entity);
    assert_children_match(&first_children, &second_children, "re-entered cell");
}

#[test]
fn cell_rebuilds_identically_across_repeated_streaming_churn_cycles() {
    let runtime = test_runtime();
    let catalog = shell::HexGeometryCatalog::build(&runtime);
    let mut world = World::default();
    let mut meshes = Assets::<Mesh>::default();
    let mut materials = Assets::<StandardMaterial>::default();
    let mut assets = HexWfcVisualAssets::for_test(&mut materials);

    let coord = *catalog
        .cells
        .keys()
        .next()
        .expect("must have at least one cell in catalog");

    let requested = BTreeSet::from([coord]);
    let mut queue = bevy::ecs::world::CommandQueue::default();

    // Baseline snapshot from visit 0:
    let mut commands = Commands::new(&mut queue, &world);
    let initial_spawn = shell::spawn_cells(
        &mut commands,
        &mut assets,
        &mut meshes,
        &runtime,
        &catalog,
        &requested,
    );
    queue.apply(&mut world);
    let initial_entity = initial_spawn[0].entity;
    let initial_count = initial_spawn[0].child_pieces;
    let expected_children = snapshot_children(&mut world, initial_entity);
    assert_eq!(expected_children.len(), initial_count);

    // Despawn visit 0:
    world.entity_mut(initial_entity).despawn();

    // Repeated streaming churn: player repeatedly leaves and returns across 5 cycles.
    // Proves that rebuilds on the 3rd, 4th, and 5th visit never drift, corrupt handles,
    // re-allocate redundant meshes, or leak orphan entities.
    let mut last_entity = initial_entity;
    for cycle in 1..=5 {
        let mut child_query = world.query::<&ChildOf>();
        let orphans = child_query
            .iter(&world)
            .filter(|child_of| child_of.parent() == last_entity)
            .count();
        assert_eq!(orphans, 0, "no orphans before cycle {cycle}");

        // Player returns -> spawn cell:
        let mut commands = Commands::new(&mut queue, &world);
        let spawned = shell::spawn_cells(
            &mut commands,
            &mut assets,
            &mut meshes,
            &runtime,
            &catalog,
            &requested,
        );
        queue.apply(&mut world);

        let entity = spawned[0].entity;
        assert_eq!(
            spawned[0].child_pieces, initial_count,
            "child piece count in cycle {cycle} must match initial"
        );

        let cycle_children = snapshot_children(&mut world, entity);
        assert_children_match(
            &expected_children,
            &cycle_children,
            &format!("cycle {cycle}"),
        );

        // Player leaves -> despawn cell:
        world.entity_mut(entity).despawn();
        last_entity = entity;
    }
}
