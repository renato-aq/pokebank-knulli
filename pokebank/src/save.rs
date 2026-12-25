//! O arquivo de save inteiro.
//!
//! O arquivo guarda dois blocos, A e B, e o jogo grava ora num, ora no outro. Vale o de
//! contador maior; o outro é a reserva caso uma gravação seja interrompida. Cada bloco tem
//! 14 seções de 4 KB, que mudam de lugar a cada gravação e têm um checksum próprio:
//!
//! * seção 0: treinador
//! * seção 1: time e mochila
//! * seções 5 a 13: as caixas do PC, uma continuação da outra

use std::fmt;

use crate::{
    Error,
    pokemon::{BOXED_SIZE, Pokemon, Slot, TrainerId, u16_at, u32_at},
    text,
};

pub const PARTY_SIZE: u8 = 6;
pub const BOX_COUNT: u8 = 14;
pub const SLOTS_PER_BOX: u8 = 30;

const MIN_FILE_SIZE: usize = 0x20000;
const BLOCK_OFFSETS: [usize; 2] = [0, 0xE000];

const SECTION_SIZE: usize = 0x1000;
const SECTION_COUNT: usize = 14;
const SECTION_ID: usize = 0xFF4;
const SECTION_CHECKSUM: usize = 0xFF6;
const SECTION_SIGNATURE: usize = 0xFF8;
const SECTION_COUNTER: usize = 0xFFC;
const SIGNATURE: u32 = 0x0801_2025;

/// Quantos bytes entram no checksum de cada seção. Os tamanhos são os do Emerald; no FireRed
/// as seções 0 e 4 são um pouco menores, mas o resto é zero e não muda a soma.
const CHECKED_BYTES: [usize; SECTION_COUNT] = [
    3884, 3968, 3968, 3968, 3848, 3968, 3968, 3968, 3968, 3968, 3968, 3968, 3968, 2000,
];

const TRAINER_SECTION: usize = 0;
const PARTY_SECTION: usize = 1;
const FIRST_PC_SECTION: usize = 5;

/// Bytes das caixas que cabem em cada seção. Alguns Pokémon ficam metade numa seção e metade
/// na seguinte.
const PC_BYTES_PER_SECTION: usize = 3968;
const PC_POKEMON: usize = 4;
const PC_BOX_NAMES: usize = 0x8344;
const BOX_NAME_SIZE: usize = 9;

/// No time o Pokémon ocupa 100 bytes: os 80 da caixa mais nível, vida e atributos.
const PARTY_MEMBER_SIZE: usize = 100;
const PARTY_LEVEL: usize = 84;
const PARTY_MAIL: usize = 85;
const PARTY_HP: usize = 86;
const NO_MAIL: u8 = 0xFF;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Game {
    /// O save não diz qual dos dois é.
    FireRedLeafGreen,
    Emerald,
}

impl Game {
    fn detect(trainer: &[u8]) -> Result<Self, Error> {
        // FireRed/LeafGreen gravam 1 aqui. O Emerald guarda uma chave sorteada. Ruby/Sapphire
        // deixam 0, a não ser durante uma sequência na Battle Tower, quando passariam por
        // Emerald; o time e as caixas ficam nos mesmos lugares, então nada é corrompido.
        match u32_at(trainer, 0xAC) {
            0 => Err(Error::UnsupportedGame),
            1 => Ok(Self::FireRedLeafGreen),
            _ => Ok(Self::Emerald),
        }
    }

    /// Onde fica, na seção 1, a quantidade de Pokémon no time. O time vem 4 bytes depois.
    fn party_offset(self) -> usize {
        match self {
            Self::FireRedLeafGreen => 0x034,
            Self::Emerald => 0x234,
        }
    }
}

impl fmt::Display for Game {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::FireRedLeafGreen => "FireRed/LeafGreen",
            Self::Emerald => "Emerald",
        })
    }
}

/// Uma posição do time. O campo é privado: quem tem um `PartySlot` tem um número válido.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartySlot(u8);

impl PartySlot {
    /// `number` vai de 1 a 6, como na tela do jogo.
    pub fn new(number: u8) -> Result<Self, Error> {
        if (1..=PARTY_SIZE).contains(&number) {
            Ok(Self(number - 1))
        } else {
            Err(Error::InvalidLocation)
        }
    }

    pub fn number(self) -> u8 {
        self.0 + 1
    }

    fn index(self) -> usize {
        usize::from(self.0)
    }
}

/// Uma posição das caixas do PC.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PcSlot {
    box_index: u8,
    slot_index: u8,
}

impl PcSlot {
    /// `box_number` vai de 1 a 14 e `slot_number` de 1 a 30, contando da esquerda para a
    /// direita e de cima para baixo.
    pub fn new(box_number: u8, slot_number: u8) -> Result<Self, Error> {
        if (1..=BOX_COUNT).contains(&box_number) && (1..=SLOTS_PER_BOX).contains(&slot_number) {
            Ok(Self {
                box_index: box_number - 1,
                slot_index: slot_number - 1,
            })
        } else {
            Err(Error::InvalidLocation)
        }
    }

    /// As 420 posições, da primeira caixa à última.
    pub fn all() -> impl Iterator<Item = Self> {
        (0..BOX_COUNT).flat_map(|box_index| {
            (0..SLOTS_PER_BOX).map(move |slot_index| Self {
                box_index,
                slot_index,
            })
        })
    }

    pub fn box_number(self) -> u8 {
        self.box_index + 1
    }

    pub fn slot_number(self) -> u8 {
        self.slot_index + 1
    }

    /// Posição dentro dos dados do PC, que começam na seção 5.
    fn offset(self) -> usize {
        let index =
            usize::from(self.box_index) * usize::from(SLOTS_PER_BOX) + usize::from(self.slot_index);
        PC_POKEMON + index * BOXED_SIZE
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Location {
    Party(PartySlot),
    Pc(PcSlot),
}

impl Location {
    pub fn party(number: u8) -> Result<Self, Error> {
        PartySlot::new(number).map(Self::Party)
    }

    pub fn pc(box_number: u8, slot_number: u8) -> Result<Self, Error> {
        PcSlot::new(box_number, slot_number).map(Self::Pc)
    }
}

impl fmt::Display for Location {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Party(slot) => write!(f, "time, posição {}", slot.number()),
            Self::Pc(slot) => write!(
                f,
                "caixa {}, posição {}",
                slot.box_number(),
                slot.slot_number()
            ),
        }
    }
}

/// Alguém do time. Nível e vida só existem aqui; ao tirar um Pokémon da caixa, o próprio
/// jogo calcula os dois de novo.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartyMember {
    pub at: PartySlot,
    pub level: u8,
    pub current_hp: u16,
    pub slot: Slot,
}

impl PartyMember {
    /// Pode lutar: é um Pokémon íntegro, não é ovo e tem vida.
    pub fn is_usable(&self) -> bool {
        self.current_hp > 0 && matches!(&self.slot, Slot::Occupied(pokemon) if !pokemon.is_egg())
    }
}

/// O que há em cada um dos dois blocos do arquivo.
enum Block {
    /// Nunca foi gravado.
    Blank,
    Damaged,
    Sound {
        counter: u32,
        sections: [usize; SECTION_COUNT],
    },
}

impl Block {
    fn read(bytes: &[u8], block_offset: usize) -> Self {
        let mut signed = 0;
        let mut counter = None;
        let mut sections = [None; SECTION_COUNT];

        for index in 0..SECTION_COUNT {
            let start = block_offset + index * SECTION_SIZE;
            let section = &bytes[start..start + SECTION_SIZE];
            if u32_at(section, SECTION_SIGNATURE) != SIGNATURE {
                continue;
            }
            signed += 1;

            let id = usize::from(u16_at(section, SECTION_ID));
            let section_counter = u32_at(section, SECTION_COUNTER);
            if id >= SECTION_COUNT
                || section_checksum(section, id) != u16_at(section, SECTION_CHECKSUM)
                || *counter.get_or_insert(section_counter) != section_counter
            {
                return Self::Damaged;
            }
            sections[id] = Some(start);
        }

        if signed == 0 {
            return Self::Blank;
        }
        // 14 lugares e 14 números diferentes: se nenhum ficou `None`, não há repetidos.
        match (counter, all_some(sections)) {
            (Some(counter), Some(sections)) => Self::Sound { counter, sections },
            _ => Self::Damaged,
        }
    }
}

fn all_some(sections: [Option<usize>; SECTION_COUNT]) -> Option<[usize; SECTION_COUNT]> {
    let mut found = [0; SECTION_COUNT];
    for (target, section) in found.iter_mut().zip(sections) {
        *target = section?;
    }
    Some(found)
}

fn section_checksum(section: &[u8], id: usize) -> u16 {
    let sum = section[..CHECKED_BYTES[id]]
        .as_chunks::<4>()
        .0
        .iter()
        .fold(0u32, |sum, word| {
            sum.wrapping_add(u32::from_le_bytes(*word))
        });
    ((sum >> 16) as u16).wrapping_add(sum as u16)
}

/// Um save aberto na memória.
///
/// Guarda o arquivo inteiro e só troca os bytes necessários. O que a biblioteca não conhece
/// (Hall da Fama, dados que alguns emuladores põem no fim do arquivo) fica intacto.
#[derive(Clone, Debug)]
pub struct Save {
    bytes: Vec<u8>,
    game: Game,
    /// Onde começa cada seção do bloco em uso, na ordem do número da seção.
    sections: [usize; SECTION_COUNT],
    has_damaged_block: bool,
}

impl Save {
    pub fn from_bytes(bytes: Vec<u8>) -> Result<Self, Error> {
        if bytes.len() < MIN_FILE_SIZE {
            return Err(Error::TooSmall { size: bytes.len() });
        }

        let blocks = BLOCK_OFFSETS.map(|offset| Block::read(&bytes, offset));
        let has_damaged_block = blocks.iter().any(|block| matches!(block, Block::Damaged));
        let sections = match blocks {
            [
                Block::Sound {
                    counter: a,
                    sections: in_a,
                },
                Block::Sound {
                    counter: b,
                    sections: in_b,
                },
            ] => {
                // Em caso de empate vale o B. A subtração "com volta" cobre o contador que
                // passou do valor máximo.
                if (a.wrapping_sub(b) as i32) > 0 {
                    in_a
                } else {
                    in_b
                }
            }
            [Block::Sound { sections, .. }, _] | [_, Block::Sound { sections, .. }] => sections,
            _ => return Err(Error::NoValidSave),
        };

        let game = Game::detect(&bytes[sections[TRAINER_SECTION]..])?;
        let save = Self {
            bytes,
            game,
            sections,
            has_damaged_block,
        };
        match save.party_count() {
            count if count > PARTY_SIZE => Err(Error::InvalidPartyCount(count)),
            _ => Ok(save),
        }
    }

    /// O arquivo completo, pronto para gravar. Para gravar com backup, use
    /// [`SaveFile`](crate::SaveFile).
    pub fn as_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn game(&self) -> Game {
        self.game
    }

    pub fn trainer_name(&self) -> String {
        text::decode(&self.section(TRAINER_SECTION)[..7])
    }

    pub fn trainer_id(&self) -> TrainerId {
        u32_at(self.section(TRAINER_SECTION), 0x0A).into()
    }

    /// Um dos blocos está estragado e o jogo pode mostrar um save mais antigo que o esperado.
    pub fn has_damaged_block(&self) -> bool {
        self.has_damaged_block
    }

    pub fn party(&self) -> Vec<PartyMember> {
        (0..self.party_count())
            .map(|index| {
                let at = PartySlot(index);
                let member = &self.section(PARTY_SECTION)[self.party_member_offset(at.index())..]
                    [..PARTY_MEMBER_SIZE];
                PartyMember {
                    at,
                    level: member[PARTY_LEVEL],
                    current_hp: u16_at(member, PARTY_HP),
                    slot: Slot::parse(copy_array(member)),
                }
            })
            .collect()
    }

    pub fn slot(&self, at: Location) -> Slot {
        match at {
            Location::Party(at) if at.0 >= self.party_count() => Slot::Empty,
            Location::Party(at) => Slot::parse(copy_array(
                &self.section(PARTY_SECTION)[self.party_member_offset(at.index())..],
            )),
            Location::Pc(at) => {
                let mut raw = [0; BOXED_SIZE];
                self.read_pc(at.offset(), &mut raw);
                Slot::parse(raw)
            }
        }
    }

    /// Nome da caixa, de 1 a 14. `None` se o número não existe.
    pub fn box_name(&self, box_number: u8) -> Option<String> {
        if !(1..=BOX_COUNT).contains(&box_number) {
            return None;
        }
        let mut raw = [0; BOX_NAME_SIZE];
        self.read_pc(
            PC_BOX_NAMES + usize::from(box_number - 1) * BOX_NAME_SIZE,
            &mut raw,
        );
        Some(text::decode(&raw))
    }

    /// A primeira posição livre do PC.
    pub fn first_empty_pc_slot(&self) -> Option<PcSlot> {
        PcSlot::all().find(|&at| self.slot(Location::Pc(at)) == Slot::Empty)
    }

    pub(crate) fn put_in_pc(&mut self, at: PcSlot, pokemon: &Pokemon) {
        self.write_pc(at.offset(), pokemon.raw());
    }

    pub(crate) fn remove(&mut self, at: Location) {
        match at {
            Location::Pc(at) => self.write_pc(at.offset(), &[0; BOXED_SIZE]),
            Location::Party(at) => self.remove_from_party(at),
        }
    }

    /// O time não pode ter buracos: quem está depois anda uma posição para a frente.
    fn remove_from_party(&mut self, at: PartySlot) {
        let count = usize::from(self.party_count());
        if at.index() >= count {
            return;
        }
        let removed = self.party_member_offset(at.index());
        let last = self.party_member_offset(count - 1);
        let end = last + PARTY_MEMBER_SIZE;
        let count_offset = self.game.party_offset();

        let section = self.section_mut(PARTY_SECTION);
        section.copy_within(removed + PARTY_MEMBER_SIZE..end, removed);
        section[last..end].fill(0);
        section[last + PARTY_MAIL] = NO_MAIL;
        section[count_offset] -= 1;
        self.update_checksum(PARTY_SECTION);
    }

    fn party_count(&self) -> u8 {
        self.section(PARTY_SECTION)[self.game.party_offset()]
    }

    fn party_member_offset(&self, index: usize) -> usize {
        self.game.party_offset() + 4 + index * PARTY_MEMBER_SIZE
    }

    fn section(&self, id: usize) -> &[u8] {
        &self.bytes[self.sections[id]..][..SECTION_SIZE]
    }

    fn section_mut(&mut self, id: usize) -> &mut [u8] {
        &mut self.bytes[self.sections[id]..][..SECTION_SIZE]
    }

    fn update_checksum(&mut self, id: usize) {
        let checksum = section_checksum(self.section(id), id);
        self.section_mut(id)[SECTION_CHECKSUM..][..2].copy_from_slice(&checksum.to_le_bytes());
    }

    fn read_pc(&self, offset: usize, target: &mut [u8]) {
        for (position, byte) in (offset..).zip(target) {
            *byte = self.section(FIRST_PC_SECTION + position / PC_BYTES_PER_SECTION)
                [position % PC_BYTES_PER_SECTION];
        }
    }

    fn write_pc(&mut self, offset: usize, source: &[u8]) {
        for (position, &byte) in (offset..).zip(source) {
            self.section_mut(FIRST_PC_SECTION + position / PC_BYTES_PER_SECTION)
                [position % PC_BYTES_PER_SECTION] = byte;
        }
        let last = offset + source.len() - 1;
        for part in offset / PC_BYTES_PER_SECTION..=last / PC_BYTES_PER_SECTION {
            self.update_checksum(FIRST_PC_SECTION + part);
        }
    }
}

fn copy_array(bytes: &[u8]) -> [u8; BOXED_SIZE] {
    let mut raw = [0; BOXED_SIZE];
    raw.copy_from_slice(&bytes[..BOXED_SIZE]);
    raw
}
