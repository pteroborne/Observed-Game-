//! Phase 68 lighting vocabulary proof: nine static procedural dioramas, one
//! comparable semantic signal kit, and capture/performance gates.

pub mod luminance;
pub mod model;

mod scene;

use std::{collections::VecDeque, path::Path};

use bevy::{
    app::AppExit,
    camera::Exposure,
    core_pipeline::tonemapping::Tonemapping,
    input::InputSystems,
    light::{DirectionalLightShadowMap, ShadowFilteringMethod, VolumetricFog},
    post_process::bloom::Bloom,
    prelude::*,
    render::{
        RenderPlugin,
        view::{
            Hdr,
            screenshot::{Screenshot, save_to_disk},
        },
    },
    window::{PresentMode, WindowResolution},
};
use model::{Diorama, LaunchOptions, MatrixCorner};
use observed_style::{self as style, MarkerRole};
use scene::{
    LightingMeshes, SceneBuilder, SceneElement, SceneMaterials, SignalKind, spawn_diorama,
    spawn_signal_kit,
};

const CAPTURE_WARMUP_FRAMES: u16 = 90;
const CAPTURE_TIMEOUT_FRAMES: u16 = 180;
const BENCH_WARMUP_FRAMES: u16 = 90;
const BENCH_SAMPLE_FRAMES: usize = 240;

#[derive(Resource, Clone, Copy, Debug, Default)]
struct LightingState {
    scene: Diorama,
    matrix: MatrixCorner,
    rebuild_serial: u32,
}

#[derive(Resource, Clone, Copy)]
struct ActiveRig {
    note: &'static str,
}

impl Default for ActiveRig {
    fn default() -> Self {
        Self { note: "starting" }
    }
}

#[derive(Resource, Default)]
struct FrameStats {
    warmup: u16,
    samples: VecDeque<f32>,
}

impl FrameStats {
    fn reset(&mut self) {
        self.warmup = 0;
        self.samples.clear();
    }

    fn average_ms(&self) -> Option<f32> {
        (!self.samples.is_empty())
            .then(|| self.samples.iter().sum::<f32>() * 1_000.0 / self.samples.len() as f32)
    }

    fn p95_ms(&self) -> Option<f32> {
        if self.samples.is_empty() {
            return None;
        }
        let mut sorted = self.samples.iter().copied().collect::<Vec<_>>();
        sorted.sort_unstable_by(f32::total_cmp);
        Some(sorted[((sorted.len() as f32 * 0.95).ceil() as usize).saturating_sub(1)] * 1_000.0)
    }
}

#[derive(Component)]
struct DioramaRoot(Diorama);

#[derive(Component)]
struct LightingCamera;

#[derive(Component)]
struct UiRoot;

#[derive(Component)]
struct OverlayPanel;

#[derive(Component)]
struct SceneReadout;

#[derive(Component)]
struct DiagnosticsReadout;

#[derive(Resource)]
struct CaptureRequest {
    path: String,
    phase: u8,
    frames: u16,
}

#[derive(Resource)]
struct BenchmarkRun {
    scene_index: usize,
    warmup: u16,
    samples: Vec<f32>,
}

pub struct LightingLabPlugin;

impl Plugin for LightingLabPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<LightingState>()
            .init_resource::<SceneMaterials>()
            .init_resource::<ActiveRig>()
            .init_resource::<FrameStats>()
            .insert_resource(DirectionalLightShadowMap { size: 4096 })
            .add_systems(Startup, (create_meshes, setup_ui, rebuild_scene).chain())
            .add_systems(
                Update,
                (
                    scene_input.after(InputSystems),
                    toggle_overlay.after(InputSystems),
                    record_frame_stats,
                    update_ui,
                ),
            );
    }
}

fn create_meshes(mut commands: Commands, mut meshes: ResMut<Assets<Mesh>>) {
    commands.insert_resource(LightingMeshes::create(&mut meshes));
}

#[allow(clippy::too_many_arguments)]
fn rebuild_scene(
    mut commands: Commands,
    old_roots: Query<Entity, With<DioramaRoot>>,
    meshes: Res<LightingMeshes>,
    mut materials: ResMut<Assets<StandardMaterial>>,
    mut scene_materials: ResMut<SceneMaterials>,
    mut state: ResMut<LightingState>,
    mut active_rig: ResMut<ActiveRig>,
    mut frame_stats: ResMut<FrameStats>,
) {
    for root in &old_roots {
        commands.entity(root).despawn();
    }
    scene_materials.clear_from(&mut materials);
    frame_stats.reset();
    state.rebuild_serial = state.rebuild_serial.saturating_add(1);

    let root = commands
        .spawn((
            DioramaRoot(state.scene),
            Transform::default(),
            Visibility::default(),
            Name::new(format!("Diorama {} root", state.scene.number())),
        ))
        .id();
    let mut builder = SceneBuilder::new(
        &mut commands,
        &meshes,
        &mut materials,
        &mut scene_materials,
        root,
        state.scene,
    );
    let view = spawn_diorama(&mut builder, state.scene, state.matrix);
    spawn_signal_kit(
        &mut builder,
        view.camera_position,
        view.camera_target,
        view.signal_floor_y,
    );
    active_rig.note = view.rig_note;

    let mut camera = commands.spawn((
        ChildOf(root),
        SceneElement(state.scene),
        LightingCamera,
        Camera3d::default(),
        Projection::Perspective(PerspectiveProjection {
            fov: 61.0_f32.to_radians(),
            near: 0.08,
            far: 220.0,
            ..default()
        }),
        Hdr,
        Exposure::INDOOR,
        Tonemapping::TonyMcMapface,
        ShadowFilteringMethod::Gaussian,
        Transform::from_translation(view.camera_position).looking_at(view.camera_target, Vec3::Y),
        Name::new("Lighting lab inspection camera"),
    ));
    if state.matrix.bloom {
        camera.insert(Bloom::NATURAL);
    }
    if let Some(fog) = view.distance_fog {
        camera.insert(fog);
    }
    if view.volumetric {
        camera.insert(VolumetricFog {
            ambient_color: Color::srgb(0.07, 0.14, 0.22),
            ambient_intensity: 0.0,
            jitter: 0.0,
            step_count: 64,
        });
    }

    commands.insert_resource(GlobalAmbientLight {
        color: view.ambient_color,
        brightness: view.ambient_brightness,
        ..default()
    });
    commands.insert_resource(ClearColor(view.clear_color));
}

fn scene_input(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut state: ResMut<LightingState>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let keys = [
        KeyCode::Digit1,
        KeyCode::Digit2,
        KeyCode::Digit3,
        KeyCode::Digit4,
        KeyCode::Digit5,
        KeyCode::Digit6,
        KeyCode::Digit7,
        KeyCode::Digit8,
        KeyCode::Digit9,
    ];
    let selected = keys
        .into_iter()
        .position(|key| keyboard.just_pressed(key))
        .and_then(|index| Diorama::from_number(index as u8 + 1));
    let mut rebuild = false;
    if let Some(scene) = selected
        && scene != state.scene
    {
        state.scene = scene;
        rebuild = true;
    }
    if keyboard.just_pressed(KeyCode::KeyR) {
        rebuild = true;
    }
    if keyboard.just_pressed(KeyCode::KeyB) {
        state.matrix.bloom = !state.matrix.bloom;
        rebuild = true;
    }
    if keyboard.just_pressed(KeyCode::KeyV) && state.scene == Diorama::HaloHall {
        state.matrix.volumetrics = state.matrix.volumetrics.toggled();
        rebuild = true;
    }
    if keyboard.just_pressed(KeyCode::Escape) {
        exit.write(AppExit::Success);
    }
    if rebuild {
        commands.run_system_cached(rebuild_scene);
    }
}

fn record_frame_stats(time: Res<Time>, mut stats: ResMut<FrameStats>) {
    let delta = time.delta_secs();
    if !delta.is_finite() || delta <= 0.0 || delta > 1.0 {
        return;
    }
    if stats.warmup < 30 {
        stats.warmup += 1;
        return;
    }
    if stats.samples.len() == 180 {
        stats.samples.pop_front();
    }
    stats.samples.push_back(delta);
}

fn setup_ui(mut commands: Commands) {
    let heading = style::marker(MarkerRole::NextRoom).base_color;
    let signal_text = style::marker(MarkerRole::You).base_color;
    commands
        .spawn((
            UiRoot,
            Node {
                width: percent(100),
                height: percent(100),
                padding: UiRect::all(px(18)),
                justify_content: JustifyContent::SpaceBetween,
                align_items: AlignItems::FlexStart,
                ..default()
            },
            GlobalZIndex(50),
            Name::new("Lighting lab UI root"),
        ))
        .with_children(|root| {
            root.spawn((
                OverlayPanel,
                Node {
                    width: px(430),
                    padding: UiRect::all(px(14)),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.008, 0.012, 0.02, 0.88)),
                BorderColor::all(heading.with_alpha(0.72)),
                children![(
                    SceneReadout,
                    Text::new("Lighting lab starting..."),
                    TextFont {
                        font_size: 15.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.9, 0.94, 0.98)),
                )],
            ));
            root.spawn((
                OverlayPanel,
                Node {
                    width: px(330),
                    padding: UiRect::all(px(14)),
                    border: UiRect::all(px(1)),
                    ..default()
                },
                BackgroundColor(Color::srgba(0.008, 0.012, 0.02, 0.88)),
                BorderColor::all(signal_text.with_alpha(0.72)),
                children![(
                    DiagnosticsReadout,
                    Text::new("Diagnostics starting..."),
                    TextFont {
                        font_size: 14.0,
                        ..default()
                    },
                    TextColor(Color::srgb(0.86, 0.92, 0.96)),
                )],
            ));
        });
}

#[allow(clippy::too_many_arguments)]
fn update_ui(
    state: Res<LightingState>,
    rig: Res<ActiveRig>,
    stats: Res<FrameStats>,
    roots: Query<&DioramaRoot>,
    cameras: Query<(), With<LightingCamera>>,
    elements: Query<(), With<SceneElement>>,
    signals: Query<&SignalKind>,
    scene_materials: Res<SceneMaterials>,
    mut scene_text: Query<&mut Text, (With<SceneReadout>, Without<DiagnosticsReadout>)>,
    mut diagnostics_text: Query<&mut Text, (With<DiagnosticsReadout>, Without<SceneReadout>)>,
) {
    let Ok(mut scene_text) = scene_text.single_mut() else {
        return;
    };
    **scene_text = format!(
        "LIGHTING LAB // {:02}\n{}\n{}\n\nREGISTER  {}\n{}\n\nRIG\n{}\n\n[1-9] scenes   [R] rebuild   [F1] overlay\n[V] volumetrics   [B] bloom   [Esc] exit",
        state.scene.number(),
        state.scene.title().to_uppercase(),
        state.scene.reference(),
        state.scene.register(),
        state.scene.thesis(),
        rig.note,
    );

    let Ok(mut diagnostics_text) = diagnostics_text.single_mut() else {
        return;
    };
    let mut present = SignalKind::ALL
        .into_iter()
        .map(|kind| (kind, 0_usize))
        .collect::<Vec<_>>();
    for signal in &signals {
        if let Some((_, count)) = present.iter_mut().find(|(kind, _)| kind == signal) {
            *count += 1;
        }
    }
    let average = stats
        .average_ms()
        .map_or_else(|| "warming".to_string(), |value| format!("{value:.2} ms"));
    let p95 = stats
        .p95_ms()
        .map_or_else(|| "warming".to_string(), |value| format!("{value:.2} ms"));
    let root_scene = roots.single().ok().map(|root| root.0.number()).unwrap_or(0);
    let matrix_label = if state.scene == Diorama::HaloHall {
        state.matrix.label().to_string()
    } else {
        format!(
            "VOLUMETRICS N/A / BLOOM {}",
            if state.matrix.bloom { "ON" } else { "OFF" }
        )
    };
    **diagnostics_text = format!(
        "SIGNAL KIT // observed_style\n[D] KEYSTONE      diamond / gold objective\n[T] ANCHOR TORCH  forked staff / violet control\n[F] EXIT DOOR     open frame / green escape\n[R] RIVAL         flat actor / orange rival\n\nLEGIBILITY CONTRACT\nkit counts {:?}\nall four must read through the register\n\nMATRIX  {}\nFRAME   avg {} | p95 {}\nLIFE    root {} | camera {} | elements {}\nASSETS  {} scene materials | rebuild {}",
        present.iter().map(|(_, count)| *count).collect::<Vec<_>>(),
        matrix_label,
        average,
        p95,
        root_scene,
        cameras.iter().count(),
        elements.iter().count(),
        scene_materials.0.len(),
        state.rebuild_serial,
    );
}

fn toggle_overlay(
    keyboard: Res<ButtonInput<KeyCode>>,
    mut panels: Query<&mut Visibility, With<OverlayPanel>>,
) {
    if keyboard.just_pressed(KeyCode::F1) {
        for mut visibility in &mut panels {
            *visibility = if *visibility == Visibility::Hidden {
                Visibility::Visible
            } else {
                Visibility::Hidden
            };
        }
    }
}

fn capture_progress(
    mut request: ResMut<CaptureRequest>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    request.frames = request.frames.saturating_add(1);
    if request.phase == 0 && request.frames >= CAPTURE_WARMUP_FRAMES {
        commands
            .spawn(Screenshot::primary_window())
            .observe(save_to_disk(request.path.clone()));
        request.phase = 1;
        request.frames = 0;
        return;
    }
    if request.phase != 1 {
        return;
    }
    if Path::new(&request.path).is_file() {
        match luminance::analyze_png_path(
            &request.path,
            luminance::LuminanceCorridorConfig::default(),
        ) {
            Ok(report) => println!(
                "LIGHTING_LUMINANCE path={} p50={:.6} p99={:.6} pass={}",
                request.path,
                report.low_percentile_luminance,
                report.high_percentile_luminance,
                report.passes(),
            ),
            Err(error) => panic!("capture saved but luminance analysis failed: {error}"),
        }
        exit.write(AppExit::Success);
    } else if request.frames >= CAPTURE_TIMEOUT_FRAMES {
        panic!(
            "timed out waiting for Bevy screenshot to save to {}",
            request.path
        );
    }
}

fn benchmark_progress(
    time: Res<Time>,
    mut benchmark: ResMut<BenchmarkRun>,
    mut state: ResMut<LightingState>,
    mut commands: Commands,
    mut exit: MessageWriter<AppExit>,
) {
    let delta = time.delta_secs();
    if !delta.is_finite() || delta <= 0.0 || delta > 1.0 {
        return;
    }
    if benchmark.warmup < BENCH_WARMUP_FRAMES {
        benchmark.warmup += 1;
        return;
    }
    benchmark.samples.push(delta * 1_000.0);
    if benchmark.samples.len() < BENCH_SAMPLE_FRAMES {
        return;
    }

    let average = benchmark.samples.iter().sum::<f32>() / benchmark.samples.len() as f32;
    let mut sorted = benchmark.samples.clone();
    sorted.sort_unstable_by(f32::total_cmp);
    let p95 = sorted[((sorted.len() as f32 * 0.95).ceil() as usize).saturating_sub(1)];
    println!(
        "LIGHTING_BENCH scene={} title={:?} frames={} avg_ms={average:.3} p95_ms={p95:.3}",
        state.scene.number(),
        state.scene.title(),
        BENCH_SAMPLE_FRAMES,
    );

    benchmark.scene_index += 1;
    if benchmark.scene_index >= Diorama::ALL.len() {
        exit.write(AppExit::Success);
        return;
    }
    benchmark.warmup = 0;
    benchmark.samples.clear();
    state.scene = Diorama::ALL[benchmark.scene_index];
    commands.run_system_cached(rebuild_scene);
}

pub fn run() {
    let options = LaunchOptions::from_env().unwrap_or_else(|error| panic!("{error}"));
    let present_mode = if options.benchmark {
        PresentMode::AutoNoVsync
    } else {
        PresentMode::AutoVsync
    };
    let mut app = App::new();
    app.insert_resource(LightingState {
        scene: options.scene,
        matrix: options.matrix,
        rebuild_serial: 0,
    })
    .insert_resource(ClearColor(Color::BLACK))
    .add_plugins(
        DefaultPlugins
            .set(WindowPlugin {
                primary_window: Some(Window {
                    title: "Observed 2 — Phase 68 Lighting Lab".to_string(),
                    resolution: WindowResolution::new(1440, 900),
                    present_mode,
                    resizable: true,
                    ..default()
                }),
                ..default()
            })
            .set(RenderPlugin {
                synchronous_pipeline_compilation: true,
                ..default()
            }),
    )
    .add_plugins(LightingLabPlugin);

    if let Some(path) = options.capture_path {
        if let Some(parent) = Path::new(&path).parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).unwrap_or_else(|error| {
                panic!(
                    "could not create capture directory {}: {error}",
                    parent.display()
                )
            });
        }
        if Path::new(&path).is_file() {
            std::fs::remove_file(&path)
                .unwrap_or_else(|error| panic!("could not replace capture {path}: {error}"));
        }
        app.insert_resource(CaptureRequest {
            path,
            phase: 0,
            frames: 0,
        })
        .add_systems(Update, capture_progress);
    }
    if options.benchmark {
        app.insert_resource(BenchmarkRun {
            scene_index: 0,
            warmup: 0,
            samples: Vec::with_capacity(BENCH_SAMPLE_FRAMES),
        })
        .add_systems(Update, benchmark_progress);
    }
    app.run();
}

#[cfg(test)]
mod tests {
    use bevy::{asset::AssetPlugin, input::InputPlugin};

    use super::*;

    fn test_app() -> App {
        let mut app = App::new();
        app.add_plugins((MinimalPlugins, AssetPlugin::default(), InputPlugin))
            .init_asset::<Mesh>()
            .init_asset::<StandardMaterial>()
            .insert_resource(ClearColor(Color::BLACK))
            .add_plugins(LightingLabPlugin);
        app.update();
        app
    }

    fn count<T: Component>(app: &mut App) -> usize {
        let world = app.world_mut();
        let mut query = world.query_filtered::<Entity, With<T>>();
        query.iter(world).count()
    }

    fn press(app: &mut App, key: KeyCode) {
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .press(key);
        app.world_mut().run_schedule(Update);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .release(key);
        app.world_mut()
            .resource_mut::<ButtonInput<KeyCode>>()
            .clear();
    }

    #[test]
    fn boots_to_scene_one_with_one_camera_and_complete_signal_kit() {
        let mut app = test_app();
        assert_eq!(
            app.world().resource::<LightingState>().scene,
            Diorama::JapaneseSlats
        );
        assert_eq!(count::<DioramaRoot>(&mut app), 1);
        assert_eq!(count::<LightingCamera>(&mut app), 1);
        assert_eq!(count::<UiRoot>(&mut app), 1);
        assert_eq!(count::<SignalKind>(&mut app), SignalKind::ALL.len());
    }

    #[test]
    fn one_through_nine_switches_fully_replace_scene_entities() {
        let mut app = test_app();
        let keys = [
            KeyCode::Digit1,
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
        ];
        for (index, key) in keys.into_iter().enumerate() {
            press(&mut app, key);
            let expected = Diorama::ALL[index];
            assert_eq!(app.world().resource::<LightingState>().scene, expected);
            assert_eq!(count::<DioramaRoot>(&mut app), 1);
            assert_eq!(count::<LightingCamera>(&mut app), 1);
            assert_eq!(count::<SignalKind>(&mut app), SignalKind::ALL.len());
            let world = app.world_mut();
            let mut query = world.query::<&SceneElement>();
            assert!(query.iter(world).all(|element| element.0 == expected));
        }
    }

    #[test]
    fn rebuild_and_full_scene_cycle_do_not_leak_entities_or_assets() {
        let mut app = test_app();
        let baseline_entities = count::<SceneElement>(&mut app);
        let baseline_materials = app.world().resource::<Assets<StandardMaterial>>().len();
        let baseline_meshes = app.world().resource::<Assets<Mesh>>().len();
        for _ in 0..3 {
            press(&mut app, KeyCode::KeyR);
            assert_eq!(count::<SceneElement>(&mut app), baseline_entities);
            assert_eq!(
                app.world().resource::<Assets<StandardMaterial>>().len(),
                baseline_materials
            );
            assert_eq!(
                app.world().resource::<Assets<Mesh>>().len(),
                baseline_meshes
            );
        }
        for key in [
            KeyCode::Digit2,
            KeyCode::Digit3,
            KeyCode::Digit4,
            KeyCode::Digit5,
            KeyCode::Digit6,
            KeyCode::Digit7,
            KeyCode::Digit8,
            KeyCode::Digit9,
            KeyCode::Digit1,
        ] {
            press(&mut app, key);
        }
        assert_eq!(count::<SceneElement>(&mut app), baseline_entities);
        assert_eq!(
            app.world().resource::<Assets<StandardMaterial>>().len(),
            baseline_materials
        );
        assert_eq!(
            app.world().resource::<Assets<Mesh>>().len(),
            baseline_meshes
        );
    }

    #[test]
    fn scene_five_matrix_toggles_rebuild_without_duplicate_cameras() {
        let mut app = test_app();
        press(&mut app, KeyCode::Digit5);
        let initial = app.world().resource::<LightingState>().matrix;
        press(&mut app, KeyCode::KeyV);
        press(&mut app, KeyCode::KeyB);
        let changed = app.world().resource::<LightingState>().matrix;
        assert_ne!(changed.volumetrics, initial.volumetrics);
        assert_ne!(changed.bloom, initial.bloom);
        assert_eq!(count::<DioramaRoot>(&mut app), 1);
        assert_eq!(count::<LightingCamera>(&mut app), 1);
        assert_eq!(count::<SignalKind>(&mut app), SignalKind::ALL.len());
    }
}
