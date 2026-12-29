use crate::error::CoreError;
use serde::{Deserialize, Serialize, de};
use std::collections::BTreeSet;

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct EffectId {
    pub value: String,
}

#[derive(Deserialize)]
struct EffectIdData {
    value: String,
}

impl<'de> Deserialize<'de> for EffectId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let data = EffectIdData::deserialize(deserializer)?;
        if data.value.trim().is_empty() {
            return Err(de::Error::custom("effect id must not be empty"));
        }
        Ok(Self { value: data.value })
    }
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

    pub fn is_valid(&self) -> bool {
        !self.value.trim().is_empty()
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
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
        if !id.is_valid() {
            return Err(CoreError::EmptyEffectId);
        }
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
