//! Editable rack definition. The audio render plan is separate from this model.
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NodeId(u32);

impl NodeId {
    pub const fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleKind {
    Sine,
    Output,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Descriptor {
    pub name: &'static str,
    pub inputs: u8,
    pub outputs: u8,
}

impl ModuleKind {
    pub const fn descriptor(self) -> Descriptor {
        match self {
            Self::Sine => Descriptor {
                name: "Sine oscillator",
                inputs: 0,
                outputs: 1,
            },
            Self::Output => Descriptor {
                name: "Monitor",
                inputs: 1,
                outputs: 0,
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RackError {
    Full,
    UnknownNode,
}

pub const MAX_NODES: usize = 256;

#[derive(Debug, Clone, Default)]
pub struct Rack {
    nodes: BTreeMap<NodeId, ModuleKind>,
    next_id: u32,
}

impl Rack {
    pub fn add(&mut self, kind: ModuleKind) -> Result<NodeId, RackError> {
        if self.nodes.len() >= MAX_NODES {
            return Err(RackError::Full);
        }
        self.next_id = self.next_id.checked_add(1).ok_or(RackError::Full)?;
        let id = NodeId(self.next_id);
        self.nodes.insert(id, kind);
        Ok(id)
    }

    pub fn remove(&mut self, id: NodeId) -> Result<ModuleKind, RackError> {
        self.nodes.remove(&id).ok_or(RackError::UnknownNode)
    }

    pub fn kind(&self, id: NodeId) -> Option<ModuleKind> {
        self.nodes.get(&id).copied()
    }

    pub fn nodes(&self) -> impl Iterator<Item = (NodeId, ModuleKind)> + '_ {
        self.nodes.iter().map(|(&id, &kind)| (id, kind))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn stable_identity_and_descriptors() {
        let mut rack = Rack::default();
        let a = rack.add(ModuleKind::Sine).unwrap();
        let b = rack.add(ModuleKind::Output).unwrap();
        assert_eq!(a.get(), 1);
        assert_eq!(b.get(), 2);
        assert_eq!(rack.kind(a), Some(ModuleKind::Sine));
        assert_eq!(ModuleKind::Sine.descriptor().outputs, 1);
        assert_eq!(ModuleKind::Output.descriptor().inputs, 1);
        assert_eq!(rack.remove(a), Ok(ModuleKind::Sine));
        assert_eq!(rack.remove(a), Err(RackError::UnknownNode));
        assert_eq!(rack.kind(a), None);
        let c = rack.add(ModuleKind::Sine).unwrap();
        assert_eq!(c.get(), 3);
        assert_eq!(
            rack.nodes().collect::<Vec<_>>(),
            [(b, ModuleKind::Output), (c, ModuleKind::Sine)]
        );
    }

    #[test]
    fn capacity_and_id_overflow_are_non_destructive() {
        let mut rack = Rack::default();
        for _ in 0..MAX_NODES {
            rack.add(ModuleKind::Sine).unwrap();
        }
        assert_eq!(rack.add(ModuleKind::Output), Err(RackError::Full));
        assert_eq!(rack.nodes().count(), MAX_NODES);
        let mut exhausted = Rack {
            next_id: u32::MAX,
            ..Rack::default()
        };
        assert_eq!(exhausted.add(ModuleKind::Output), Err(RackError::Full));
        assert_eq!(exhausted.nodes().count(), 0);
    }
}
