//! Um Pokémon como ele fica guardado na caixa do PC: 80 bytes.
//!
//! | bytes  | conteúdo                                              |
//! |--------|-------------------------------------------------------|
//! | 0..4   | "personality", o número sorteado que define a natureza |
//! | 4..8   | ID do treinador original                              |
//! | 8..18  | apelido                                               |
//! | 19     | marcas: Bad Egg (bit 0), "tem espécie" (bit 1)        |
//! | 20..27 | nome do treinador original                            |
//! | 28..30 | checksum                                              |
//! | 32..80 | quatro partes de 12 bytes, embaralhadas e cifradas    |
//!
//! A chave da cifra é `personality XOR ID do treinador original`. As duas metades da chave
//! viajam dentro do próprio Pokémon, então mover é copiar os 80 bytes sem alterar nada.
//! Só deciframos para mostrar informações e conferir se o Pokémon está íntegro.

use std::fmt;

use crate::{species::species_name, text};

pub(crate) const BOXED_SIZE: usize = 80;

const DATA: usize = 32;
const PART_SIZE: usize = 12;
const FLAG_BAD_EGG: u8 = 0b01;
const FLAG_HAS_SPECIES: u8 = 0b10;

/// Itens 121 (Orange Mail) a 132 (Retro Mail).
const MAIL_ITEMS: std::ops::RangeInclusive<u16> = 121..=132;

/// Ordem das partes para cada resto de `personality % 24`.
/// G = crescimento, A = ataques, E = esforço, M = diversos.
const PART_ORDER: [&[u8; 4]; 24] = [
    b"GAEM", b"GAME", b"GEAM", b"GEMA", b"GMAE", b"GMEA", b"AGEM", b"AGME", b"AEGM", b"AEMG",
    b"AMGE", b"AMEG", b"EGAM", b"EGMA", b"EAGM", b"EAMG", b"EMGA", b"EMAG", b"MGAE", b"MGEA",
    b"MAGE", b"MAEG", b"MEGA", b"MEAG",
];

/// O que existe numa posição do time ou de uma caixa.
///
/// Um `enum` de Rust pode carregar dados em cada opção. O `match` obriga a tratar as três,
/// então não dá para esquecer o caso vazio como acontece com `null`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Slot {
    Empty,
    Occupied(Pokemon),
    /// Há dados, mas não são de um Pokémon íntegro. A biblioteca não mexe neles.
    Damaged,
}

impl Slot {
    pub(crate) fn parse(raw: [u8; BOXED_SIZE]) -> Self {
        if raw.iter().all(|&byte| byte == 0) {
            return Self::Empty;
        }
        Pokemon::parse(raw).map_or(Self::Damaged, Self::Occupied)
    }
}

/// O número do treinador: a parte que aparece no jogo e a secreta.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrainerId {
    pub public: u16,
    pub secret: u16,
}

impl From<u32> for TrainerId {
    fn from(id: u32) -> Self {
        Self {
            public: id as u16,
            secret: (id >> 16) as u16,
        }
    }
}

impl fmt::Display for TrainerId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:05}", self.public)
    }
}

/// Um Pokémon íntegro. Só dá para obter um passando pela conferência em `parse`, então quem
/// recebe um `Pokemon` não precisa conferir de novo.
#[derive(Clone, PartialEq, Eq)]
pub struct Pokemon {
    /// Os bytes exatamente como estavam no save.
    raw: [u8; BOXED_SIZE],
    /// A parte cifrada, já decifrada, só para leitura.
    data: [u8; BOXED_SIZE - DATA],
}

impl Pokemon {
    fn parse(raw: [u8; BOXED_SIZE]) -> Option<Self> {
        let key = u32_at(&raw, 0) ^ u32_at(&raw, 4);
        let mut data = [0; BOXED_SIZE - DATA];
        // `as_chunks::<4>()` corta a lista em pedaços de exatamente 4 bytes; o `.0` deixa de
        // lado a sobra, que aqui não existe.
        let cipher = raw[DATA..].as_chunks::<4>().0;
        for (plain, cipher) in data.as_chunks_mut::<4>().0.iter_mut().zip(cipher) {
            *plain = (u32::from_le_bytes(*cipher) ^ key).to_le_bytes();
        }

        // `wrapping_add` deixa a soma dar a volta em 65535, como no jogo. Com `+`, Rust
        // interrompe o programa em modo debug quando a conta estoura.
        let checksum = data.as_chunks::<2>().0.iter().fold(0u16, |sum, word| {
            sum.wrapping_add(u16::from_le_bytes(*word))
        });

        let pokemon = Self { raw, data };
        let flags = raw[19];
        let is_sound = checksum == u16_at(&raw, 28)
            && flags & FLAG_BAD_EGG == 0
            && flags & FLAG_HAS_SPECIES != 0
            && species_name(pokemon.species()).is_some();
        is_sound.then_some(pokemon)
    }

    pub(crate) fn raw(&self) -> &[u8; BOXED_SIZE] {
        &self.raw
    }

    pub fn personality(&self) -> u32 {
        u32_at(&self.raw, 0)
    }

    pub fn original_trainer_id(&self) -> TrainerId {
        u32_at(&self.raw, 4).into()
    }

    pub fn original_trainer_name(&self) -> String {
        text::decode(&self.raw[20..27])
    }

    pub fn nickname(&self) -> String {
        text::decode(&self.raw[8..18])
    }

    /// Número interno da espécie, que não é o da Pokédex. Veja [`species_name`].
    pub fn species(&self) -> u16 {
        u16_at(self.part(b'G'), 0)
    }

    pub fn species_name(&self) -> &'static str {
        // `parse` já recusou espécies que não existem.
        species_name(self.species()).unwrap_or("?")
    }

    /// Número do item que o Pokémon segura, se houver.
    pub fn held_item(&self) -> Option<u16> {
        Some(u16_at(self.part(b'G'), 2)).filter(|&item| item != 0)
    }

    pub fn holds_mail(&self) -> bool {
        self.held_item()
            .is_some_and(|item| MAIL_ITEMS.contains(&item))
    }

    pub fn experience(&self) -> u32 {
        u32_at(self.part(b'G'), 4)
    }

    pub fn is_egg(&self) -> bool {
        u32_at(self.part(b'M'), 4) & (1 << 30) != 0
    }

    fn part(&self, letter: u8) -> &[u8] {
        let order = PART_ORDER[(self.personality() % 24) as usize];
        let position = order
            .iter()
            .position(|&part| part == letter)
            .expect("toda linha de PART_ORDER tem as quatro letras");
        &self.data[position * PART_SIZE..][..PART_SIZE]
    }
}

impl fmt::Debug for Pokemon {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Pokemon")
            .field("species", &self.species_name())
            .field("nickname", &self.nickname())
            .field("personality", &self.personality())
            .finish_non_exhaustive()
    }
}

/// Lê um inteiro de 16 bits "little-endian" (o byte menos significativo vem primeiro).
pub(crate) fn u16_at(bytes: &[u8], at: usize) -> u16 {
    u16::from_le_bytes([bytes[at], bytes[at + 1]])
}

pub(crate) fn u32_at(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]])
}
