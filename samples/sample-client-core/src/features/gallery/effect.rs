use aid_mvvm_core::{EffectId, HasEffectId};
use serde::{Deserialize, Serialize};

/// The gallery is navigation-only in this pass, so it emits no effects.
/// The empty enum keeps `GalleryDispatchOutcome` shaped like the items one.
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GalleryEffect {}

impl HasEffectId for GalleryEffect {
    fn effect_id(&self) -> &EffectId {
        match *self {}
    }
}
