use crate::error::CoreError;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EffectId {
    pub value: String,
}

impl EffectId {
    pub fn new(value: impl Into<String>) -> Result<Self, CoreError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(CoreError::EmptyEffectId);
        }
        Ok(Self { value })
    }

    pub fn as_str(&self) -> &str {
        &self.value
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectStatus {
    Active,
    Completed,
    Cancelled,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CancelEffect {
    pub effect_id: EffectId,
}

pub trait HasEffectId {
    fn effect_id(&self) -> &EffectId;
}

#[derive(Debug, Default, Clone)]
pub struct EffectTracker {
    active: BTreeSet<EffectId>,
}

impl EffectTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, id: EffectId) -> Result<(), CoreError> {
        if self.active.contains(&id) {
            return Err(CoreError::DuplicateEffectId {
                effect_id: id.value.clone(),
            });
        }
        self.active.insert(id);
        Ok(())
    }

    pub fn is_active(&self, id: &EffectId) -> bool {
        self.active.contains(id)
    }

    pub fn active_ids(&self) -> Vec<EffectId> {
        self.active.iter().cloned().collect()
    }

    pub fn complete(&mut self, id: &EffectId) -> bool {
        self.active.remove(id)
    }

    pub fn cancel_all(&mut self) -> Vec<CancelEffect> {
        let ids: Vec<EffectId> = self.active.iter().cloned().collect();
        self.active.clear();
        ids.into_iter()
            .map(|effect_id| CancelEffect { effect_id })
            .collect()
    }
}
