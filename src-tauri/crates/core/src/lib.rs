//! Núcleo do Ligeirinho Launcher (GPL-3.0-only).
//!
//! Partes deste crate são portadas do núcleo do Cubiq Launcher
//! (https://github.com/PwiePixel/Cubiq-launcher, GPL-3.0-only, © PwiePixel); cada
//! arquivo portado diz de onde veio. Veja o arquivo NOTICE na raiz do repositório.

pub mod error;
pub mod paths;
pub mod system;

pub use error::{Erro, Resultado};
