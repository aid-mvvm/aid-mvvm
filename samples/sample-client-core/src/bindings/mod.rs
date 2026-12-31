#[cfg(not(target_arch = "wasm32"))]
pub mod uniffi_facade;

#[cfg(target_arch = "wasm32")]
pub mod wasm_facade;
