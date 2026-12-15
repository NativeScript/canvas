//! WebGL object ids and their GL names. JS holds ids, handed out before the GL thread makes the
//! object; calls that take an object turn the id into its name.

use rustc_hash::FxHashMap;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ObjectKind {
    Buffer,
    Framebuffer,
    Renderbuffer,
    Texture,
    Program,
    Shader,
    Query,
    Sampler,
    TransformFeedback,
    VertexArray,
}

const KINDS: usize = 10;

const ALL: [ObjectKind; KINDS] = [
    ObjectKind::Framebuffer,
    ObjectKind::VertexArray,
    ObjectKind::TransformFeedback,
    ObjectKind::Program,
    ObjectKind::Shader,
    ObjectKind::Texture,
    ObjectKind::Renderbuffer,
    ObjectKind::Buffer,
    ObjectKind::Query,
    ObjectKind::Sampler,
];

#[derive(Clone, Debug, Default)]
pub(crate) struct ObjectNames {
    names: [FxHashMap<u32, u32>; KINDS],
    ids: [FxHashMap<u32, u32>; KINDS],
}

impl ObjectNames {
    pub(crate) fn insert(&mut self, kind: ObjectKind, id: u32, name: u32) {
        if id == 0 || name == 0 {
            return;
        }
        self.names[kind as usize].insert(id, name);
        self.ids[kind as usize].insert(name, id);
    }

    /// `Some(0)` for no object; `None` for an id with no live object (deleted, or never made).
    pub(crate) fn name(&self, kind: ObjectKind, id: u32) -> Option<u32> {
        if id == 0 {
            return Some(0);
        }
        self.names[kind as usize].get(&id).copied()
    }

    /// 0 for a name that is no object of this context's (GL's own, or 0).
    pub(crate) fn id(&self, kind: ObjectKind, name: u32) -> u32 {
        self.ids[kind as usize].get(&name).copied().unwrap_or(0)
    }

    /// Every live object, containers before what they hold.
    pub(crate) fn live(&self) -> Vec<(ObjectKind, u32)> {
        ALL.iter()
            .flat_map(|&kind| self.names[kind as usize].keys().map(move |&id| (kind, id)))
            .collect()
    }

    /// The id can no longer be used. Its name still maps back to it until GL reuses the name: GL
    /// keeps a deleted object alive while it is in use (the current program, an attachment).
    pub(crate) fn remove(&mut self, kind: ObjectKind, id: u32) -> Option<u32> {
        self.names[kind as usize].remove(&id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ids_map_both_ways_per_kind() {
        let mut names = ObjectNames::default();
        names.insert(ObjectKind::Texture, 7, 1);
        names.insert(ObjectKind::Buffer, 8, 1);
        assert_eq!(names.name(ObjectKind::Texture, 7), Some(1));
        assert_eq!(names.name(ObjectKind::Buffer, 8), Some(1));
        assert_eq!(names.id(ObjectKind::Texture, 1), 7);
        assert_eq!(names.id(ObjectKind::Buffer, 1), 8);
        assert_eq!(names.name(ObjectKind::Texture, 8), None);
    }

    #[test]
    fn zero_is_no_object() {
        let names = ObjectNames::default();
        assert_eq!(names.name(ObjectKind::Program, 0), Some(0));
        assert_eq!(names.id(ObjectKind::Program, 0), 0);
    }

    #[test]
    fn a_removed_id_is_gone_and_its_name_maps_back_until_reused() {
        let mut names = ObjectNames::default();
        names.insert(ObjectKind::Texture, 1, 5);
        assert_eq!(names.remove(ObjectKind::Texture, 1), Some(5));
        assert_eq!(names.name(ObjectKind::Texture, 1), None);
        // Still alive in GL while in use.
        assert_eq!(names.id(ObjectKind::Texture, 5), 1);
        // GL reuses deleted names.
        names.insert(ObjectKind::Texture, 2, 5);
        assert_eq!(names.id(ObjectKind::Texture, 5), 2);
        assert_eq!(names.name(ObjectKind::Texture, 1), None);
        assert_eq!(names.remove(ObjectKind::Texture, 1), None);
    }

    #[test]
    fn live_lists_every_kind() {
        let mut names = ObjectNames::default();
        names.insert(ObjectKind::Buffer, 1, 3);
        names.insert(ObjectKind::Framebuffer, 2, 4);
        names.insert(ObjectKind::Texture, 3, 5);
        names.remove(ObjectKind::Texture, 3);
        assert_eq!(
            names.live(),
            vec![(ObjectKind::Framebuffer, 2), (ObjectKind::Buffer, 1)]
        );
    }

    #[test]
    fn failed_creations_are_not_recorded() {
        let mut names = ObjectNames::default();
        names.insert(ObjectKind::Shader, 3, 0);
        assert_eq!(names.name(ObjectKind::Shader, 3), None);
    }
}
