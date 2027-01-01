use aid_mvvm_core::{EffectId, HasEffectId};
use serde::{Deserialize, Serialize};

/// The gallery is navigation-only in this pass, so it emits no effects.
/// A single `Noop` variant keeps `GalleryDispatchOutcome` shaped like
/// the items one without crossing UniFFI with an empty enum, which
/// generates invalid Python bindings. The reducer never emits this
/// variant, so `GalleryDispatchOutcome.effects` stays empty in practice.
#[cfg_attr(not(target_arch = "wasm32"), derive(uniffi::Enum))]
#[cfg_attr(target_arch = "wasm32", derive(tsify::Tsify))]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum GalleryEffect {
    Noop { effect_id: EffectId },
}

impl HasEffectId for GalleryEffect {
    fn effect_id(&self) -> &EffectId {
        match self {
            Self::Noop { effect_id } => effect_id,
        }
    }
}
