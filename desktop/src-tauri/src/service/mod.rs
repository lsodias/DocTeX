//! Camada de serviço Rust puro do DocTeX Desktop.
//!
//! Mantida desacoplada do runtime gráfico (WebView/GTK) para permitir execução
//! determinística de testes automatizados nos 3 sistemas operacionais.

pub mod compiler;
pub mod diagnostics;
pub mod environment;
pub mod project;
