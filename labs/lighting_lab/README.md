# lighting_lab

Phase 68's isolated lighting proof: nine static, procedural liminal dioramas
exercise directionality, brightness, scale, repetition, fog, bloom, and shadow
quality before any of those parameters reach the game.

The lab owns experimental *environmental* rig parameters only. The keystone,
anchor torch, exit, and rival in every scene consume `observed_style` treatments
directly, so lighting can challenge the Legibility Contract without forking the
game's semantic visual language.

## Controls

- `1`-`9`: switch dioramas
- `R`: fully rebuild the current diorama
- `V`: toggle scene 5 volumetrics off/heavy
- `B`: toggle bloom (the scene 5 matrix variable)
- `F1`: toggle the inspection overlay
- `Esc`: exit

## Deterministic capture selectors

`OBSERVED2_CAPTURE` may infer a scene from a `scene_<n>.png` filename. Explicit
selectors are preferred for scripts:

```powershell
$env:OBSERVED2_LIGHTING_SCENE = "5"
$env:OBSERVED2_LIGHTING_MATRIX = "fog_heavy_bloom_on"
$env:OBSERVED2_CAPTURE = "docs/evidence/lighting_lab/matrix_fog_heavy_bloom_on.png"
cargo run -p lighting_lab
```

Valid matrix values are `fog_off_bloom_off`, `fog_off_bloom_on`,
`fog_heavy_bloom_off`, and `fog_heavy_bloom_on`. Set
`OBSERVED2_LIGHTING_BENCH=1` for the automated no-vsync frame-time sweep.

The capture driver creates missing parent directories, removes stale output,
warms 90 fully rendered frames with synchronous pipeline compilation, saves the
primary window, runs the luminance corridor, prints its P50/P99 verdict, and only
then exits. The filename can infer `scene_<n>`, but the explicit scene variable
keeps batch scripts unambiguous.

## Registers under test

| Key | Diorama | Isolated lighting question |
| --- | --- | --- |
| 1 | Shadow as Material | Can one low warm spot make 27 thin slats into stable floor blades while emissive paper screens stay secondary? |
| 2 | Weight of the Aperture | Does a single hard shaft describe concrete mass with literally zero ambient fill? |
| 3 | The Overlit Nowhere | Can high yellow ambient, 40 panels, and no shadows feel oppressive without clipping? |
| 4 | The Pristine Institution | Can one continuous cool strip and mathematical symmetry distinguish maintained overlight from Backrooms flatness? |
| 5 | Monumental Indifference | Does one wide shadowed volumetric spot survive every fog × bloom corner inside an obtuse 16 m hall? |
| 6 | The Megastructure Void | Can silhouettes and a faint source remain readable across a 104 m fog horizon? |
| 7 | Islands in the Well | Do five tight-range practicals communicate vertical rhythm without filling the dark gaps? |
| 8 | Infinity by Repetition | Can three geometry-only depth copies behind alternating hex faces imply an endless library? |
| 9 | The Long Decay | Does a tested monotonic falloff in trim (6→1), emission (3.6→0.45), and saturation (1.0→0.08) disappear naturally into fog? |

Every row stages the same four silhouettes in comparable near-field screen
space. Their colors and HDR emissions are not lab parameters: keystone uses
`MarkerRole::NextRoom`, anchor torch uses `Control`, the exit frame uses `Exit`,
and the rival proxy uses `Rival`. The right-side on-screen legend names both
shape and meaning, so color is never the sole channel.

## Shadow and volumetric calibration

Scene 1 deliberately uses opaque `Cuboid` slats rather than alpha geometry. Its
global spot/directional shadow map is 4096²; the warm key is 34 klm with a 24 m
range, 0.006 depth bias, 0.42 normal bias, 0.22 m near plane, and a 0.63 rad
outer cone. The tight range and cone preserve texel density; scene 1 is the
visual verdict for Peter-panning versus acne.

Scene 5 keeps HDR, indoor EV100, Tony McMapface tonemapping, Gaussian shadow
filtering, camera, geometry, and the 118 klm spotlight fixed. The matrix changes
only `Bloom` and the presence of `VolumetricFog`/`FogVolume`; heavy fog uses 64
steps, density 0.085, absorption 0.32, scattering 0.48, and asymmetry 0.72.
Volumetric jitter is zero so captures do not depend on temporal history.

## Leak and performance gates

A diorama root owns its camera, fog components, geometry, lights, and signal
kit through Bevy's cascading `ChildOf` lifecycle. Switching first despawns that
root, explicitly removes every scene-created `StandardMaterial` from `Assets`,
then rebuilds. Tests cycle 1→9→1 and repeated `R` resets while pinning one root,
one camera, all four signals, the active scene tag, mesh count, and material
count. This catches the common “entities reset, GPU assets leak” failure.

The benchmark mode selects `AutoNoVsync`, holds the 1440×900 window and default
heavy-fog/bloom scene-5 corner, warms 90 frames per scene, then reports mean and
P95 over 240 frames. Run it only on Vulkan with no competing GPU workload:

```powershell
Remove-Item Env:OBSERVED2_CAPTURE -ErrorAction SilentlyContinue
$env:OBSERVED2_LIGHTING_BENCH = "1"
cargo run -p lighting_lab
```

Benchmark and capture modes are mutually exclusive. Benchmark mode always
normalizes stale scene/matrix selectors back to scene 1 and the default matrix,
then advances through all nine in order.

## Luminance corridor

`src/luminance.rs` is renderer-independent. It decodes opaque/RGBA PNGs,
composites alpha over black, applies the IEC sRGB transfer function, converts to
linear Rec.709 luminance, and evaluates nearest-rank P50 and P99. The provisional
corridor is P50 ≥ 0.010 and P99 ≤ 0.980. Percentiles prevent a few HDR signal or
overlay pixels from rescuing a black frame or condemning an otherwise healthy
one. The archived Phase-62 near-black hallway must fail the floor; a generated
all-white PNG must fail the ceiling. Final constants are tuned only after all
nine captures are viewed.
