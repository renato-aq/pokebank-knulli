//! Monta saves sintéticos do zero, sem ROM nem save de ninguém.
//!
//! De propósito, nada aqui usa constantes ou funções internas da biblioteca: os números foram
//! escritos de novo a partir da documentação do formato. Se um dos lados errar uma posição,
//! os testes quebram em vez de concordarem no erro.
#![allow(dead_code)] // Cada arquivo de teste usa só uma parte deste módulo.

use std::{
    fs,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU32, Ordering},
};

pub const FILE_SIZE: usize = 128 * 1024;
pub const BLOCK_B: usize = 57344;

#[derive(Clone, Copy, PartialEq)]
pub enum Version {
    Ruby,
    FireRed,
    Emerald,
}

/// Os dados de um Pokémon de teste, com valores padrão razoáveis.
#[derive(Clone)]
pub struct Mon {
    pub personality: u32,
    pub trainer_id: u32,
    pub species: u16,
    pub item: u16,
    pub experience: u32,
    pub nickname: &'static str,
    pub trainer: &'static str,
    pub egg: bool,
    pub hp: u16,
    pub level: u8,
}

impl Default for Mon {
    fn default() -> Self {
        Self {
            personality: 0x1234_5678,
            trainer_id: 0xBEEF_3039, // 12345 visível, 0xBEEF secreto
            species: 25,
            item: 0,
            experience: 1000,
            nickname: "PIKACHU",
            trainer: "RED",
            egg: false,
            hp: 20,
            level: 10,
        }
    }
}

impl Mon {
    pub fn named(nickname: &'static str, species: u16) -> Self {
        Self {
            nickname,
            species,
            ..Self::default()
        }
    }

    pub fn boxed(&self) -> [u8; 80] {
        let mut growth = [0u8; 12];
        growth[0..2].copy_from_slice(&self.species.to_le_bytes());
        growth[2..4].copy_from_slice(&self.item.to_le_bytes());
        growth[4..8].copy_from_slice(&self.experience.to_le_bytes());
        let attacks = [0xA1u8; 12];
        let effort = [0xE5u8; 12];
        let mut misc = [0u8; 12];
        misc[4..8].copy_from_slice(&(u32::from(self.egg) << 30).to_le_bytes());

        // As 24 ordens são as permutações de G, A, E, M em ordem alfabética, se a letra "a"
        // valer G, "b" A, "c" E e "d" M. Gerar em vez de copiar confere a tabela.
        let mut remaining = vec![growth, attacks, effort, misc];
        let mut rank = (self.personality % 24) as usize;
        let mut plain = Vec::new();
        for permutations in [6, 2, 1, 1] {
            plain.extend(remaining.remove(rank / permutations));
            rank %= permutations;
        }

        let checksum: u32 = plain
            .chunks(2)
            .map(|word| u32::from(word[0]) + 256 * u32::from(word[1]))
            .sum();
        let key = (self.personality ^ self.trainer_id).to_le_bytes();

        let mut raw = [0u8; 80];
        raw[0..4].copy_from_slice(&self.personality.to_le_bytes());
        raw[4..8].copy_from_slice(&self.trainer_id.to_le_bytes());
        raw[8..18].copy_from_slice(&encode::<10>(self.nickname));
        raw[18] = 2; // idioma: inglês
        raw[19] = 2; // tem espécie
        raw[20..27].copy_from_slice(&encode::<7>(self.trainer));
        raw[28..30].copy_from_slice(&((checksum % 65536) as u16).to_le_bytes());
        for (index, byte) in plain.iter().enumerate() {
            raw[32 + index] = byte ^ key[index % 4];
        }
        raw
    }

    pub fn in_party(&self) -> [u8; 100] {
        let mut raw = [0u8; 100];
        raw[..80].copy_from_slice(&self.boxed());
        raw[84] = self.level;
        raw[85] = 255; // sem carta
        raw[86..88].copy_from_slice(&self.hp.to_le_bytes());
        raw[88..90].copy_from_slice(&40u16.to_le_bytes());
        raw
    }
}

pub fn encode<const N: usize>(text: &str) -> [u8; N] {
    let mut out = [0xFF; N];
    for (target, letter) in out.iter_mut().zip(text.bytes()) {
        *target = match letter {
            b'A'..=b'Z' => letter - b'A' + 0xBB,
            b'a'..=b'z' => letter - b'a' + 0xD5,
            b'0'..=b'9' => letter - b'0' + 0xA1,
            b' ' => 0,
            _ => panic!("letra sem código no teste: {letter}"),
        };
    }
    out
}

/// O conteúdo de um save. `write_block` transforma isso num dos blocos do arquivo.
#[derive(Clone)]
pub struct Builder {
    pub version: Version,
    pub trainer: &'static str,
    pub party: Vec<Mon>,
    /// (caixa, posição, bytes), contando a partir de 1.
    pub boxed: Vec<(usize, usize, [u8; 80])>,
}

impl Builder {
    pub fn new(version: Version) -> Self {
        Self {
            version,
            trainer: "RENATO",
            party: vec![Mon::named("STARTER", 1)],
            boxed: Vec::new(),
        }
    }

    pub fn party(mut self, party: &[Mon]) -> Self {
        self.party = party.to_vec();
        self
    }

    pub fn boxed(self, box_number: usize, slot: usize, mon: &Mon) -> Self {
        self.boxed_raw(box_number, slot, mon.boxed())
    }

    pub fn boxed_raw(mut self, box_number: usize, slot: usize, raw: [u8; 80]) -> Self {
        self.boxed.push((box_number, slot, raw));
        self
    }

    fn sections(&self) -> Vec<[u8; 4096]> {
        let mut sections = vec![[0u8; 4096]; 14];

        sections[0][0..7].copy_from_slice(&encode::<7>(self.trainer));
        sections[0][10..14].copy_from_slice(&0xBEEF_3039u32.to_le_bytes());
        let game_code: u32 = match self.version {
            Version::Ruby => 0,
            Version::FireRed => 1,
            Version::Emerald => 0x9ABC_DEF0,
        };
        sections[0][172..176].copy_from_slice(&game_code.to_le_bytes());

        let team = if self.version == Version::FireRed {
            52
        } else {
            564
        };
        sections[1][team] = self.party.len() as u8;
        for (index, mon) in self.party.iter().enumerate() {
            sections[1][team + 4 + index * 100..][..100].copy_from_slice(&mon.in_party());
        }

        // O PC é montado inteiro (33744 bytes) e só depois cortado em pedaços.
        let mut pc = vec![0u8; 33744];
        for (box_number, slot, raw) in &self.boxed {
            let index = (box_number - 1) * 30 + (slot - 1);
            pc[4 + index * 80..][..80].copy_from_slice(raw);
        }
        for index in 0..14 {
            pc[33604 + index * 9..][..9]
                .copy_from_slice(&encode::<9>(&format!("BOX {}", index + 1)));
        }
        for (piece, section) in pc.chunks(3968).zip(&mut sections[5..]) {
            section[..piece.len()].copy_from_slice(piece);
        }
        sections
    }

    /// Grava num dos blocos. `rotation` diz qual seção fica no primeiro lugar.
    pub fn write_block(&self, file: &mut [u8], block: usize, counter: u32, rotation: usize) {
        for (id, mut section) in self.sections().into_iter().enumerate() {
            section[4084..4086].copy_from_slice(&(id as u16).to_le_bytes());
            let sum = checksum(&section, id);
            section[4086..4088].copy_from_slice(&sum.to_le_bytes());
            section[4088..4092].copy_from_slice(&[0x25, 0x20, 0x01, 0x08]);
            section[4092..4096].copy_from_slice(&counter.to_le_bytes());
            let place = (id + 14 - rotation) % 14;
            file[block + place * 4096..][..4096].copy_from_slice(&section);
        }
    }

    /// Um arquivo com um save só, no bloco B, como depois do primeiro "salvar" do jogo.
    pub fn build(&self) -> Vec<u8> {
        let mut file = vec![0xFF; FILE_SIZE];
        self.write_block(&mut file, BLOCK_B, 1, 13);
        file
    }
}

pub fn checksum(section: &[u8], id: usize) -> u16 {
    let size = match id {
        0 => 3884,
        4 => 3848,
        13 => 2000,
        _ => 3968,
    };
    let sum: u64 = section[..size]
        .chunks(4)
        .map(|word| u64::from(u32::from_le_bytes(word.try_into().unwrap())))
        .sum();
    let sum = sum % (1 << 32);
    ((sum / 65536 + sum % 65536) % 65536) as u16
}

/// Confere, sem usar a biblioteca, se todos os checksums de um bloco estão certos.
pub fn assert_block_is_sound(file: &[u8], block: usize) {
    for section in file[block..block + 14 * 4096].chunks(4096) {
        let id = usize::from(section[4084]);
        let stored = u16::from_le_bytes([section[4086], section[4087]]);
        assert_eq!(checksum(section, id), stored, "checksum da seção {id}");
    }
}

/// Uma pasta temporária que some no fim do teste.
pub struct TempDir(PathBuf);

impl TempDir {
    pub fn new() -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path =
            std::env::temp_dir().join(format!("pokebank-test-{}-{number}", std::process::id()));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    pub fn file(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let path = self.0.join(name);
        fs::write(&path, bytes).unwrap();
        path
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    pub fn names(&self) -> Vec<String> {
        let mut names: Vec<_> = fs::read_dir(&self.0)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        names.sort();
        names
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
