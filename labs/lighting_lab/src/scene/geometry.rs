//! Small procedural drawing vocabulary shared by the nine dioramas.

use bevy::prelude::*;
use observed_style::Treatment;

use crate::model::Diorama;

#[derive(Resource)]
pub(crate) struct LightingMeshes {
    cube: Handle<Mesh>,
    sphere: Handle<Mesh>,
    cylinder: Handle<Mesh>,
    hex_prism: Handle<Mesh>,
    capsule: Handle<Mesh>,
}

impl LightingMeshes {
    pub(crate) fn create(meshes: &mut Assets<Mesh>) -> Self {
        Self {
            cube: meshes.add(Cuboid::new(1.0, 1.0, 1.0)),
            sphere: meshes.add(Sphere::new(0.5).mesh().ico(4).expect("valid icosphere")),
            cylinder: meshes.add(Cylinder::new(0.5, 1.0)),
            hex_prism: meshes.add(Cylinder::new(0.5, 1.0).mesh().resolution(6)),
            capsule: meshes.add(Capsule3d::new(0.5, 1.0)),
        }
    }
}

/// Handles created for the current diorama. They are explicitly removed before a
/// rebuild; entity teardown alone does not release entries from `Assets`.
#[derive(Resource, Default)]
pub(crate) struct SceneMaterials(pub(crate) Vec<Handle<StandardMaterial>>);

impl SceneMaterials {
    pub(crate) fn clear_from(&mut self, materials: &mut Assets<StandardMaterial>) {
        for handle in self.0.drain(..) {
            materials.remove(handle.id());
        }
    }
}

#[derive(Component, Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct SceneElement(pub(crate) Diorama);

pub(crate) struct SceneBuilder<'a, 'w, 's> {
    pub(crate) commands: &'a mut Commands<'w, 's>,
    meshes: &'a LightingMeshes,
    materials: &'a mut Assets<StandardMaterial>,
    owned_materials: &'a mut SceneMaterials,
    root: Entity,
    scene: Diorama,
}

impl<'a, 'w, 's> SceneBuilder<'a, 'w, 's> {
    pub(crate) fn new(
        commands: &'a mut Commands<'w, 's>,
        meshes: &'a LightingMeshes,
        materials: &'a mut Assets<StandardMaterial>,
        owned_materials: &'a mut SceneMaterials,
        root: Entity,
        scene: Diorama,
    ) -> Self {
        Self {
            commands,
            meshes,
            materials,
            owned_materials,
            root,
            scene,
        }
    }

    pub(crate) fn material(&mut self, material: StandardMaterial) -> Handle<StandardMaterial> {
        let handle = self.materials.add(material);
        self.owned_materials.0.push(handle.clone());
        handle
    }

    pub(crate) fn matte(&mut self, color: Color, roughness: f32) -> Handle<StandardMaterial> {
        self.material(StandardMaterial {
            base_color: color,
            perceptual_roughness: roughness,
            reflectance: 0.25,
            ..default()
        })
    }

    pub(crate) fn emissive(
        &mut self,
        base_color: Color,
        emission: LinearRgba,
        roughness: f32,
    ) -> Handle<StandardMaterial> {
        self.material(StandardMaterial {
            base_color,
            emissive: emission,
            perceptual_roughness: roughness,
            ..default()
        })
    }

    pub(crate) fn treatment(&mut self, treatment: Treatment) -> Handle<StandardMaterial> {
        self.emissive(treatment.base_color, treatment.emissive, 0.55)
    }

    fn mesh(
        &mut self,
        mesh: Handle<Mesh>,
        material: Handle<StandardMaterial>,
        transform: Transform,
        name: &'static str,
    ) -> Entity {
        self.commands
            .spawn((
                ChildOf(self.root),
                SceneElement(self.scene),
                Mesh3d(mesh),
                MeshMaterial3d(material),
                transform,
                Name::new(name),
            ))
            .id()
    }

    pub(crate) fn cube(
        &mut self,
        material: Handle<StandardMaterial>,
        transform: Transform,
        name: &'static str,
    ) -> Entity {
        self.mesh(self.meshes.cube.clone(), material, transform, name)
    }

    pub(crate) fn sphere(
        &mut self,
        material: Handle<StandardMaterial>,
        transform: Transform,
        name: &'static str,
    ) -> Entity {
        self.mesh(self.meshes.sphere.clone(), material, transform, name)
    }

    pub(crate) fn cylinder(
        &mut self,
        material: Handle<StandardMaterial>,
        transform: Transform,
        name: &'static str,
    ) -> Entity {
        self.mesh(self.meshes.cylinder.clone(), material, transform, name)
    }

    pub(crate) fn hex_prism(
        &mut self,
        material: Handle<StandardMaterial>,
        transform: Transform,
        name: &'static str,
    ) -> Entity {
        self.mesh(self.meshes.hex_prism.clone(), material, transform, name)
    }

    pub(crate) fn capsule(
        &mut self,
        material: Handle<StandardMaterial>,
        transform: Transform,
        name: &'static str,
    ) -> Entity {
        self.mesh(self.meshes.capsule.clone(), material, transform, name)
    }

    pub(crate) fn point_light(
        &mut self,
        light: PointLight,
        transform: Transform,
        name: &'static str,
    ) -> Entity {
        self.commands
            .spawn((
                ChildOf(self.root),
                SceneElement(self.scene),
                light,
                transform,
                Name::new(name),
            ))
            .id()
    }

    pub(crate) fn spot_light(
        &mut self,
        light: SpotLight,
        transform: Transform,
        volumetric: bool,
        name: &'static str,
    ) -> Entity {
        let mut entity = self.commands.spawn((
            ChildOf(self.root),
            SceneElement(self.scene),
            light,
            transform,
            Name::new(name),
        ));
        if volumetric {
            entity.insert(bevy::light::VolumetricLight);
        }
        entity.id()
    }

    pub(crate) fn element<T: Bundle>(&mut self, bundle: T) -> Entity {
        self.commands
            .spawn((ChildOf(self.root), SceneElement(self.scene), bundle))
            .id()
    }
}

pub(crate) fn scaled_box(position: Vec3, scale: Vec3) -> Transform {
    Transform::from_translation(position).with_scale(scale)
}

pub(crate) fn linear_rgb(red: f32, green: f32, blue: f32, strength: f32) -> LinearRgba {
    Color::srgb(red, green, blue).to_linear() * strength
}
