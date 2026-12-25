//! Procura os saves no cartão.

use std::{
    fs,
    path::{Path, PathBuf},
};

use pokebank::{Game, SaveFile, TrainerId};

/// Um save de FireRed/LeafGreen ou Emerald que a biblioteca conseguiu ler.
#[derive(Clone, Debug)]
pub struct FoundSave {
    pub path: PathBuf,
    pub game: Game,
    pub trainer: String,
    pub trainer_id: TrainerId,
}

impl FoundSave {
    /// O nome do arquivo sem a extensão, que é também o nome da ROM.
    pub fn name(&self) -> String {
        name_of(&self.path)
    }
}

pub fn name_of(path: &Path) -> String {
    path.file_stem()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

const EXTENSIONS: [&str; 2] = ["srm", "sav"];
/// Um save de GBA tem 128 KB, e alguns emuladores põem um pouco mais no fim. O limite evita
/// ler arquivos enormes de outros consoles à toa.
const SIZES: std::ops::RangeInclusive<u64> = 0x2_0000..=0x4_0000;
/// `/userdata/saves/gba/subpasta` e nada mais fundo que isso.
const MAX_DEPTH: u8 = 2;

/// Todos os saves reconhecidos dentro da pasta, em ordem alfabética.
///
/// Arquivos de outros jogos são ignorados em silêncio: a pasta de saves do Knulli tem de tudo.
pub fn find_saves(folder: &Path) -> Vec<FoundSave> {
    let mut found = Vec::new();
    search(folder, 0, &mut found);
    found.sort_by_key(|save| (save.name().to_lowercase(), save.path.clone()));
    found
}

fn search(folder: &Path, depth: u8, found: &mut Vec<FoundSave>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Ok(metadata) = fs::metadata(&path) else {
            continue;
        };
        if metadata.is_dir() {
            if depth < MAX_DEPTH {
                search(&path, depth + 1, found);
            }
        } else if SIZES.contains(&metadata.len()) && has_save_extension(&path) {
            found.extend(read(&path));
        }
    }
}

fn has_save_extension(path: &Path) -> bool {
    // O Mac cria arquivos "._nome" ao copiar para cartões exFAT. Não são saves.
    let is_hidden = path
        .file_name()
        .is_some_and(|name| name.to_string_lossy().starts_with('.'));
    !is_hidden
        && path.extension().is_some_and(|extension| {
            EXTENSIONS
                .iter()
                .any(|known| extension.eq_ignore_ascii_case(known))
        })
}

fn read(path: &Path) -> Option<FoundSave> {
    let file = SaveFile::open(path).ok()?;
    let save = file.save();
    Some(FoundSave {
        path: file.path().to_owned(),
        game: save.game(),
        trainer: save.trainer_name(),
        trainer_id: save.trainer_id(),
    })
}

/// O RetroArch guarda o save state automático ao lado do save, como `Nome.state.auto`. Se o
/// jogo abrir por ele, volta para antes da mudança.
pub fn has_auto_state(save: &Path) -> bool {
    save.with_extension("state.auto").exists()
}
