//! Abrir um save e listar o que há nele.

mod common;

use common::{BLOCK_B, Builder, FILE_SIZE, Mon, Version};
use pokebank::{Error, Game, Location, PcSlot, Save, Slot};

fn nickname(save: &Save, at: Location) -> String {
    match save.slot(at) {
        Slot::Occupied(pokemon) => pokemon.nickname(),
        other => panic!("esperava um Pokémon em {at}, achei {other:?}"),
    }
}

#[test]
fn reads_party_and_boxes_of_both_games() {
    for (version, game) in [
        (Version::FireRed, Game::FireRedLeafGreen),
        (Version::Emerald, Game::Emerald),
    ] {
        let file = Builder::new(version)
            .party(&[Mon::named("ONE", 4), Mon::named("TWO", 277)])
            .boxed(1, 1, &Mon::named("FIRST", 25))
            .boxed(14, 30, &Mon::named("LAST", 411))
            .build();
        let save = Save::from_bytes(file).unwrap();

        assert_eq!(save.game(), game);
        assert_eq!(save.trainer_name(), "RENATO");
        assert_eq!(save.trainer_id().public, 12345);
        assert_eq!(save.trainer_id().secret, 0xBEEF);
        assert_eq!(save.box_name(14).unwrap(), "BOX 14");
        assert_eq!(save.box_name(15), None);

        let party = save.party();
        assert_eq!(party.len(), 2);
        assert_eq!((party[1].level, party[1].current_hp), (10, 20));
        assert_eq!(nickname(&save, Location::party(2).unwrap()), "TWO");
        assert_eq!(save.slot(Location::party(3).unwrap()), Slot::Empty);
        assert_eq!(nickname(&save, Location::pc(1, 1).unwrap()), "FIRST");
        assert_eq!(nickname(&save, Location::pc(14, 30).unwrap()), "LAST");
        assert_eq!(save.slot(Location::pc(7, 7).unwrap()), Slot::Empty);
        assert_eq!(save.first_empty_pc_slot(), PcSlot::new(1, 2).ok());
    }
}

#[test]
fn reads_every_field_in_all_24_substructure_orders() {
    // Um número alto qualquer que é múltiplo de 24, para a ordem ser só o resto.
    const BASE: u32 = 24 * 141_000_000;
    for order in 0..24 {
        let mon = Mon {
            personality: BASE + order,
            species: 410,
            item: 200,
            experience: 1_059_860,
            egg: order % 2 == 0,
            nickname: "Abc 123",
            trainer: "MAY",
            ..Mon::default()
        };
        let file = Builder::new(Version::Emerald).boxed(1, 1, &mon).build();
        let Slot::Occupied(pokemon) = Save::from_bytes(file)
            .unwrap()
            .slot(Location::pc(1, 1).unwrap())
        else {
            panic!("ordem {order} não foi lida");
        };
        assert_eq!(pokemon.species(), 410);
        assert_eq!(pokemon.species_name(), "Deoxys");
        assert_eq!(pokemon.held_item(), Some(200));
        assert_eq!(pokemon.experience(), 1_059_860);
        assert_eq!(pokemon.is_egg(), order % 2 == 0);
        assert_eq!(pokemon.nickname(), "Abc 123");
        assert_eq!(pokemon.original_trainer_name(), "MAY");
        assert_eq!(pokemon.original_trainer_id().public, 12345);
    }
}

#[test]
fn finds_sections_in_any_rotation() {
    for rotation in 0..14 {
        let mut file = vec![0xFF; FILE_SIZE];
        Builder::new(Version::FireRed)
            .boxed(3, 5, &Mon::named("FOUND", 25))
            .write_block(&mut file, 0, 2, rotation);
        let save = Save::from_bytes(file).unwrap();
        assert_eq!(nickname(&save, Location::pc(3, 5).unwrap()), "FOUND");
    }
}

fn two_blocks(counter_a: u32, counter_b: u32) -> Vec<u8> {
    let mut file = vec![0; FILE_SIZE];
    let mut builder = Builder::new(Version::Emerald);
    builder.trainer = "BLOCKA";
    builder.write_block(&mut file, 0, counter_a, 0);
    builder.trainer = "BLOCKB";
    builder.write_block(&mut file, BLOCK_B, counter_b, 1);
    file
}

#[test]
fn uses_the_most_recent_block() {
    for (a, b, expected) in [
        (10, 9, "BLOCKA"),
        (10, 11, "BLOCKB"),
        (5, 5, "BLOCKB"),
        (0, u32::MAX, "BLOCKA"), // o contador deu a volta
    ] {
        let save = Save::from_bytes(two_blocks(a, b)).unwrap();
        assert_eq!(save.trainer_name(), expected, "contadores {a} e {b}");
        assert!(!save.has_damaged_block());
    }
}

#[test]
fn falls_back_to_the_older_block_and_says_so() {
    let mut file = two_blocks(10, 11);
    file[BLOCK_B + 100] ^= 1;
    let save = Save::from_bytes(file).unwrap();
    assert_eq!(save.trainer_name(), "BLOCKA");
    assert!(save.has_damaged_block());
}

#[test]
fn refuses_files_it_does_not_understand() {
    assert!(matches!(
        Save::from_bytes(vec![0; 65536]),
        Err(Error::TooSmall { size: 65536 })
    ));
    assert!(matches!(
        Save::from_bytes(vec![0xFF; FILE_SIZE]),
        Err(Error::NoValidSave)
    ));
    assert!(matches!(
        Save::from_bytes(Builder::new(Version::Ruby).build()),
        Err(Error::UnsupportedGame)
    ));
    let mut both_damaged = two_blocks(1, 2);
    both_damaged[100] ^= 1;
    both_damaged[BLOCK_B + 100] ^= 1;
    assert!(matches!(
        Save::from_bytes(both_damaged),
        Err(Error::NoValidSave)
    ));
}

#[test]
fn a_repeated_section_makes_the_block_damaged() {
    let mut file = two_blocks(10, 9);
    file.copy_within(4096..8192, 0);
    let save = Save::from_bytes(file).unwrap();
    assert_eq!(save.trainer_name(), "BLOCKB");
    assert!(save.has_damaged_block());
}

#[test]
fn recognizes_damaged_pokemon() {
    let good = Mon::default().boxed();
    let mut wrong_checksum = good;
    wrong_checksum[40] ^= 1;
    let mut bad_egg = good;
    bad_egg[19] |= 1;
    let mut without_species_flag = good;
    without_species_flag[19] = 0;
    let unused_species = Mon::named("GLITCH", 260).boxed();

    for raw in [
        wrong_checksum,
        bad_egg,
        without_species_flag,
        unused_species,
    ] {
        let file = Builder::new(Version::FireRed).boxed_raw(1, 1, raw).build();
        let save = Save::from_bytes(file).unwrap();
        assert_eq!(save.slot(Location::pc(1, 1).unwrap()), Slot::Damaged);
        // Nem por isso o lugar conta como livre.
        assert_eq!(save.first_empty_pc_slot(), PcSlot::new(1, 2).ok());
    }
}

#[test]
fn locations_only_accept_numbers_that_exist() {
    assert!(Location::party(0).is_err());
    assert!(Location::party(7).is_err());
    assert!(PcSlot::new(0, 1).is_err());
    assert!(PcSlot::new(15, 1).is_err());
    assert!(PcSlot::new(1, 31).is_err());
    assert_eq!(PcSlot::all().count(), 420);
}
