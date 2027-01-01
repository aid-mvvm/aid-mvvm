use crate::error::CoreError;
use serde::{Deserialize, Serialize, de};
use std::collections::BTreeMap;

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
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize)]
pub struct ScreenId {
    pub value: String,
}

#[derive(Deserialize)]
struct ScreenIdData {
    value: String,
}

impl<'de> Deserialize<'de> for ScreenId {
    fn deserialize<D>(deserializer: D) -> Result<Self, D::Error>
    where
        D: serde::Deserializer<'de>,
    {
        let data = ScreenIdData::deserialize(deserializer)?;
        if data.value.trim().is_empty() {
            return Err(de::Error::custom("screen id must not be empty"));
        }
        Ok(Self { value: data.value })
    }
}

impl ScreenId {
    pub fn new(value: impl Into<String>) -> Result<Self, CoreError> {
        let value = value.into();
        if value.trim().is_empty() {
            return Err(CoreError::EmptyScreenId);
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

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Enum)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(
    Debug, Default, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize,
)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum EffectPriority {
    High,
    #[default]
    Normal,
    Background,
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectSchedule {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_id: Option<ScreenId>,
    #[serde(default)]
    pub priority: EffectPriority,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prerequisite_effect_ids: Vec<EffectId>,
}

impl EffectSchedule {
    pub fn normal() -> Self {
        Self::default()
    }

    pub fn new(priority: EffectPriority) -> Self {
        Self {
            screen_id: None,
            priority,
            prerequisite_effect_ids: Vec::new(),
        }
    }

    pub fn with_screen_id(mut self, screen_id: ScreenId) -> Self {
        self.screen_id = Some(screen_id);
        self
    }

    pub fn with_prerequisites(mut self, ids: impl IntoIterator<Item = EffectId>) -> Self {
        self.prerequisite_effect_ids = ids.into_iter().collect();
        self
    }

    pub fn is_default(&self) -> bool {
        self.screen_id.is_none()
            && self.priority == EffectPriority::Normal
            && self.prerequisite_effect_ids.is_empty()
    }

    pub fn validate(&self) -> Result<(), CoreError> {
        if let Some(screen_id) = &self.screen_id
            && !screen_id.is_valid()
        {
            return Err(CoreError::EmptyScreenId);
        }
        for id in &self.prerequisite_effect_ids {
            if !id.is_valid() {
                return Err(CoreError::EmptyEffectId);
            }
        }
        Ok(())
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectMetadata {
    pub effect_id: EffectId,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_id: Option<ScreenId>,
    #[serde(default)]
    pub priority: EffectPriority,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub prerequisite_effect_ids: Vec<EffectId>,
}

impl EffectMetadata {
    pub fn from_schedule(effect_id: EffectId, schedule: EffectSchedule) -> Self {
        Self {
            effect_id,
            screen_id: schedule.screen_id,
            priority: schedule.priority,
            prerequisite_effect_ids: schedule.prerequisite_effect_ids,
        }
    }

    pub fn is_default_schedule(&self) -> bool {
        self.screen_id.is_none()
            && self.priority == EffectPriority::Normal
            && self.prerequisite_effect_ids.is_empty()
    }
}

#[cfg_attr(
    all(feature = "uniffi", not(target_arch = "wasm32")),
    derive(uniffi::Record)
)]
#[cfg_attr(all(feature = "wasm", target_arch = "wasm32"), derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EffectPriorityChange {
    pub effect_id: EffectId,
    pub priority: EffectPriority,
    #[serde(default)]
    pub clear_prerequisites: bool,
}

pub fn reconcile_screen_effects_on_back(
    removed_screen_ids: &[ScreenId],
    visible_screen_id: Option<&ScreenId>,
    active_effects: &[EffectMetadata],
) -> (Vec<EffectId>, Vec<EffectPriorityChange>) {
    let mut cancelled = Vec::new();
    let mut promotions = Vec::new();
    for metadata in active_effects {
        let Some(screen_id) = &metadata.screen_id else {
            continue;
        };
        if removed_screen_ids.contains(screen_id) {
            cancelled.push(metadata.effect_id.clone());
        } else if visible_screen_id == Some(screen_id)
            && (metadata.priority != EffectPriority::High
                || !metadata.prerequisite_effect_ids.is_empty())
        {
            promotions.push(EffectPriorityChange {
                effect_id: metadata.effect_id.clone(),
                priority: EffectPriority::High,
                clear_prerequisites: true,
            });
        }
    }
    (cancelled, promotions)
}

pub trait HasEffectId {
    fn effect_id(&self) -> &EffectId;

    fn effect_schedule(&self) -> EffectSchedule {
        EffectSchedule::default()
    }
}

#[derive(Debug, Default, Clone)]
pub struct EffectTracker {
    active: BTreeMap<EffectId, EffectMetadata>,
}

impl EffectTracker {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(&mut self, id: EffectId) -> Result<(), CoreError> {
        self.register_with_schedule(id, EffectSchedule::default())
    }

    pub fn register_with_schedule(
        &mut self,
        id: EffectId,
        schedule: EffectSchedule,
    ) -> Result<(), CoreError> {
        if !id.is_valid() {
            return Err(CoreError::EmptyEffectId);
        }
        schedule.validate()?;
        if self.active.contains_key(&id) {
            return Err(CoreError::DuplicateEffectId {
                effect_id: id.value.clone(),
            });
        }
        let metadata = EffectMetadata::from_schedule(id.clone(), schedule);
        self.active.insert(id, metadata);
        Ok(())
    }

    pub fn is_active(&self, id: &EffectId) -> bool {
        self.active.contains_key(id)
    }

    pub fn active_ids(&self) -> Vec<EffectId> {
        self.active.keys().cloned().collect()
    }

    pub fn metadata(&self, id: &EffectId) -> Option<&EffectMetadata> {
        self.active.get(id)
    }

    pub fn active_metadata(&self) -> Vec<EffectMetadata> {
        self.active.values().cloned().collect()
    }

    pub fn active_ids_for_screen(&self, screen_id: &ScreenId) -> Vec<EffectId> {
        self.active
            .values()
            .filter(|metadata| metadata.screen_id.as_ref() == Some(screen_id))
            .map(|metadata| metadata.effect_id.clone())
            .collect()
    }

    pub fn is_ready(&self, id: &EffectId) -> bool {
        match self.active.get(id) {
            Some(metadata) => !metadata
                .prerequisite_effect_ids
                .iter()
                .any(|prerequisite| self.active.contains_key(prerequisite)),
            None => false,
        }
    }

    pub fn change_priority(
        &mut self,
        change: &EffectPriorityChange,
    ) -> Option<EffectPriorityChange> {
        let metadata = self.active.get_mut(&change.effect_id)?;
        metadata.priority = change.priority;
        if change.clear_prerequisites {
            metadata.prerequisite_effect_ids.clear();
        }
        Some(change.clone())
    }

    pub fn complete(&mut self, id: &EffectId) -> bool {
        let removed = self.active.remove(id).is_some();
        if removed {
            for metadata in self.active.values_mut() {
                metadata
                    .prerequisite_effect_ids
                    .retain(|prerequisite| prerequisite != id);
            }
        }
        removed
    }

    pub fn cancel(&mut self, id: &EffectId) -> Option<CancelEffect> {
        if self.complete(id) {
            Some(CancelEffect {
                effect_id: id.clone(),
            })
        } else {
            None
        }
    }

    pub fn cancel_all(&mut self) -> Vec<CancelEffect> {
        let ids: Vec<EffectId> = self.active.keys().cloned().collect();
        self.active.clear();
        ids.into_iter()
            .map(|effect_id| CancelEffect { effect_id })
            .collect()
    }
}
