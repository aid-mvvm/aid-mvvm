#[cfg(not(target_arch = "wasm32"))]
pub mod uniffi_facade;
#[cfg(not(target_arch = "wasm32"))]
pub use uniffi_facade::App;

#[cfg(target_arch = "wasm32")]
pub mod wasm_facade;
#[cfg(target_arch = "wasm32")]
pub use wasm_facade::App;
