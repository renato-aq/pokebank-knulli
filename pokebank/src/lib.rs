//! Biblioteca que lê e grava saves de Pokémon FireRed/LeafGreen e Emerald.
//!
//! Ela não tem tela nem faz `println!`: quem usa a biblioteca (a linha de comando em
//! `examples/`, ou a futura tela no Knulli) decide como mostrar as coisas.
//!
//! O caminho normal é:
//!
//! ```no_run
//! use pokebank::{Location, PcSlot, SaveFile, commit_transfer, move_pokemon};
//!
//! # fn main() -> Result<(), pokebank::Error> {
//! let mut fire_red = SaveFile::open("copia/FireRed.srm")?;
//! let mut emerald = SaveFile::open("copia/Emerald.srm")?;
//!
//! // Tudo acontece na memória até aqui...
//! move_pokemon(
//!     fire_red.save_mut(),
//!     Location::party(2)?,
//!     emerald.save_mut(),
//!     PcSlot::new(1, 1)?,
//! )?;
//!
//! // ...e só esta linha mexe no disco, sempre com backup antes.
//! commit_transfer(&mut fire_red, &mut emerald)?;
//! # Ok(())
//! # }
//! ```

mod error;
mod file;
mod pokemon;
mod save;
mod species;
mod text;
mod transfer;

// `pub use` escolhe o que aparece para fora, como deixar só algumas classes `public`
// num projeto C# e o resto `internal`.
pub use error::Error;
pub use file::{Backups, SaveFile, commit_transfer};
pub use pokemon::{Pokemon, Slot, TrainerId};
pub use save::{
    BOX_COUNT, Game, Location, PARTY_SIZE, PartyMember, PartySlot, PcSlot, SLOTS_PER_BOX, Save,
};
pub use species::species_name;
pub use transfer::move_pokemon;
