//! Tudo o que pode dar errado, num só tipo.
//!
//! Rust não tem exceções. Uma função que pode falhar devolve `Result<T, Error>`, e o `?`
//! repassa o erro para quem chamou. O compilador avisa quando um `Result` é ignorado.

use std::{fmt, io, path::PathBuf};

use crate::save::Location;

#[derive(Debug)]
#[non_exhaustive]
pub enum Error {
    /// O arquivo é menor que os 128 KB de um save de GBA.
    TooSmall {
        size: usize,
    },
    /// Nenhum dos dois blocos do arquivo é um save íntegro.
    NoValidSave,
    /// Ruby e Sapphire ainda não são tratados.
    UnsupportedGame,
    /// O arquivo diz ter mais de 6 Pokémon no time.
    InvalidPartyCount(u8),
    /// Um dos dois blocos do save está danificado (gravação interrompida, por exemplo).
    DamagedSaveBlock,
    /// Número de caixa ou posição que não existe.
    InvalidLocation,
    EmptySlot(Location),
    DamagedPokemon(Location),
    /// A posição de destino já tem alguma coisa.
    SlotOccupied(Location),
    /// O texto da carta fica no save, não no Pokémon, então ela se perderia.
    HoldingMail,
    /// O time ficaria sem nenhum Pokémon capaz de lutar.
    LastUsablePokemon,
    /// Origem e destino são o mesmo arquivo.
    SameFile,
    /// O arquivo mudou desde que foi aberto (o emulador está rodando?).
    ChangedOnDisk(PathBuf),
    /// O que foi lido de volta do disco não é o que foi gravado.
    VerificationFailed(PathBuf),
    /// O destino foi gravado, mas a origem não: o Pokémon está nos dois saves.
    SourceNotWritten {
        source_backup: PathBuf,
        destination_backup: PathBuf,
        cause: io::Error,
    },
    Io {
        path: PathBuf,
        cause: io::Error,
    },
}

// `Display` é o equivalente do `ToString()`: o texto para uma pessoa ler.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooSmall { size } => write!(
                f,
                "o arquivo tem {size} bytes; um save de GBA tem pelo menos 131072"
            ),
            Self::NoValidSave => write!(
                f,
                "não achei um save íntegro neste arquivo (hacks de ROM podem usar outro formato)"
            ),
            Self::UnsupportedGame => {
                write!(f, "parece um save de Ruby/Sapphire, ainda sem suporte")
            }
            Self::InvalidPartyCount(n) => write!(f, "o save diz ter {n} Pokémon no time"),
            Self::DamagedSaveBlock => write!(
                f,
                "um dos dois blocos do save está danificado; abra o jogo, salve de novo e feche"
            ),
            Self::InvalidLocation => write!(
                f,
                "posição inválida: o time vai de 1 a 6, as caixas de 1 a 14, com 30 lugares cada"
            ),
            Self::EmptySlot(at) => write!(f, "não há Pokémon em {at}"),
            Self::DamagedPokemon(at) => {
                write!(f, "os dados em {at} estão danificados ou são um Bad Egg")
            }
            Self::SlotOccupied(at) => write!(f, "{at} já está ocupado"),
            Self::HoldingMail => write!(
                f,
                "este Pokémon segura uma carta (Mail); tire a carta dentro do jogo antes de mover"
            ),
            Self::LastUsablePokemon => write!(
                f,
                "o time ficaria sem nenhum Pokémon capaz de lutar; mova outro ou cure o time antes"
            ),
            Self::SameFile => write!(f, "origem e destino são o mesmo arquivo"),
            Self::ChangedOnDisk(path) => write!(
                f,
                "{} mudou depois de aberto; feche o emulador e tente de novo",
                path.display()
            ),
            Self::VerificationFailed(path) => write!(
                f,
                "o que li de volta de {} não é o que gravei; o save original não foi trocado",
                path.display()
            ),
            Self::SourceNotWritten {
                source_backup,
                destination_backup,
                cause,
            } => write!(
                f,
                "o destino foi gravado, mas a origem não ({cause}): o Pokémon está nos dois saves. \
                 Backups: origem em {}, destino em {}",
                source_backup.display(),
                destination_backup.display()
            ),
            Self::Io { path, cause } => write!(f, "{}: {cause}", path.display()),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { cause, .. } | Self::SourceNotWritten { cause, .. } => Some(cause),
            _ => None,
        }
    }
}
