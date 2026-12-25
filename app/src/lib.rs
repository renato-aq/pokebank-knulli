//! A tela do pokebank.
//!
//! A organização é a mesma ideia do React: um estado ([`App`]), uma função que muda o estado
//! quando um botão é apertado ([`App::press`]) e uma função que desenha o estado inteiro
//! ([`view::draw`]). Nada aqui conhece SDL. Quem fala com a tela e com os botões de verdade é
//! `main.rs`, então os testes rodam sem janela.

pub mod app;
pub mod canvas;
pub mod input;
pub mod saves;
pub mod view;

pub use app::App;
pub use canvas::Canvas;
pub use input::Button;
