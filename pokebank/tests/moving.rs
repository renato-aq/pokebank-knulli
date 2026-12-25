//! Mover Pokémon entre dois saves, na memória.

mod common;

use common::{BLOCK_B, Builder, Mon, Version, assert_block_is_sound};
use pokebank::{Error, Location, PcSlot, Save, Slot, move_pokemon};

fn open(builder: &Builder) -> Save {
    Save::from_bytes(builder.build()).unwrap()
}

fn party(number: u8) -> Location {
    Location::party(number).unwrap()
}

fn pc(box_number: u8, slot: u8) -> PcSlot {
    PcSlot::new(box_number, slot).unwrap()
}

fn party_names(save: &Save) -> Vec<String> {
    save.party()
        .iter()
        .map(|member| match &member.slot {
            Slot::Occupied(pokemon) => pokemon.nickname(),
            other => panic!("{other:?}"),
        })
        .collect()
}

/// Tenta mover, confere que deu erro e que nenhum byte mudou.
fn refuse(source: &mut Save, from: Location, destination: &mut Save, to: PcSlot) -> Error {
    let before = (source.as_bytes().to_vec(), destination.as_bytes().to_vec());
    let error = move_pokemon(source, from, destination, to).unwrap_err();
    assert!(before.0 == source.as_bytes(), "a origem mudou");
    assert!(before.1 == destination.as_bytes(), "o destino mudou");
    error
}

/// O resultado tem que ser, byte por byte, o save que teria sido montado já com o Pokémon no
/// lugar novo.
#[test]
fn box_to_box_changes_exactly_the_right_bytes_both_ways() {
    // A posição 20 da caixa 2 fica dividida entre duas seções do arquivo.
    for (from_version, to_version) in [
        (Version::FireRed, Version::Emerald),
        (Version::Emerald, Version::FireRed),
    ] {
        for slot in [(1, 1), (2, 20), (14, 30)] {
            let mon = Mon::named("TRAVELER", 282);
            let neighbor = Mon::named("NEIGHBOR", 7);
            let source = Builder::new(from_version).boxed(5, 5, &neighbor);
            let destination = Builder::new(to_version).boxed(6, 6, &neighbor);

            let mut from = open(&source.clone().boxed(slot.0, slot.1, &mon));
            let mut to = open(&destination);
            let at = pc(slot.0 as u8, slot.1 as u8);
            let moved = move_pokemon(&mut from, Location::Pc(at), &mut to, at).unwrap();

            assert_eq!(moved.nickname(), "TRAVELER");
            assert!(from.as_bytes() == source.build());
            assert!(to.as_bytes() == destination.boxed(slot.0, slot.1, &mon).build());
        }
    }
}

#[test]
fn every_pc_slot_can_receive() {
    let mon = Mon::named("TRAVELER", 282);
    for at in PcSlot::all() {
        let mut from = open(&Builder::new(Version::FireRed).boxed(1, 1, &mon));
        let mut to = open(&Builder::new(Version::Emerald));
        move_pokemon(&mut from, Location::Pc(pc(1, 1)), &mut to, at).unwrap();
        assert_block_is_sound(to.as_bytes(), BLOCK_B);
        assert_block_is_sound(from.as_bytes(), BLOCK_B);
        // Abrir de novo confere tudo outra vez pelo caminho normal.
        let to = Save::from_bytes(to.as_bytes().to_vec()).unwrap();
        assert!(
            matches!(to.slot(Location::Pc(at)), Slot::Occupied(p) if p.nickname() == "TRAVELER")
        );
    }
}

#[test]
fn leaving_the_party_closes_the_gap() {
    let mons = ["A", "B", "C", "D", "E", "F"].map(|name| Mon::named(name, 25));
    for version in [Version::FireRed, Version::Emerald] {
        for leaving in 1..=6u8 {
            let mut from = open(&Builder::new(version).party(&mons));
            let mut to = open(&Builder::new(Version::Emerald));
            move_pokemon(&mut from, party(leaving), &mut to, pc(1, 1)).unwrap();

            let mut expected = vec!["A", "B", "C", "D", "E", "F"];
            let name = expected.remove(usize::from(leaving) - 1);
            assert_eq!(party_names(&from), expected);
            assert!(
                matches!(to.slot(Location::Pc(pc(1, 1))), Slot::Occupied(p) if p.nickname() == name)
            );
            assert_block_is_sound(from.as_bytes(), BLOCK_B);
        }
    }
}

#[test]
fn round_trip_restores_both_saves() {
    let mon = Mon::named("TRAVELER", 151);
    let mut fire_red = open(&Builder::new(Version::FireRed).boxed(1, 1, &mon));
    let mut emerald = open(&Builder::new(Version::Emerald));
    let before = (fire_red.as_bytes().to_vec(), emerald.as_bytes().to_vec());

    let (here, there) = (pc(1, 1), pc(9, 9));
    move_pokemon(&mut fire_red, Location::Pc(here), &mut emerald, there).unwrap();
    move_pokemon(&mut emerald, Location::Pc(there), &mut fire_red, here).unwrap();
    assert!(before.0 == fire_red.as_bytes() && before.1 == emerald.as_bytes());
}

#[test]
fn eggs_and_held_items_travel_along() {
    let egg = Mon {
        egg: true,
        item: 200,
        ..Mon::default()
    };
    let mut from = open(&Builder::new(Version::Emerald).boxed(1, 1, &egg));
    let mut to = open(&Builder::new(Version::FireRed));
    let moved = move_pokemon(&mut from, Location::Pc(pc(1, 1)), &mut to, pc(1, 1)).unwrap();
    assert!(moved.is_egg());
    assert_eq!(moved.held_item(), Some(200));
    assert_eq!(to.slot(Location::Pc(pc(1, 1))), Slot::Occupied(moved));
}

#[test]
fn refuses_mail() {
    for item in [121, 132] {
        let mon = Mon {
            item,
            ..Mon::default()
        };
        let mut from = open(&Builder::new(Version::FireRed).party(&[Mon::default(), mon]));
        let mut to = open(&Builder::new(Version::Emerald));
        assert!(matches!(
            refuse(&mut from, party(2), &mut to, pc(1, 1)),
            Error::HoldingMail
        ));
    }
}

#[test]
fn refuses_to_leave_the_party_without_a_fighter() {
    let fighter = Mon::default();
    let fainted = Mon {
        hp: 0,
        ..Mon::default()
    };
    let egg = Mon {
        egg: true,
        ..Mon::default()
    };
    for team in [
        vec![fighter.clone()],
        vec![fighter.clone(), fainted.clone()],
        vec![fighter.clone(), egg.clone()],
    ] {
        let mut from = open(&Builder::new(Version::FireRed).party(&team));
        let mut to = open(&Builder::new(Version::Emerald));
        assert!(matches!(
            refuse(&mut from, party(1), &mut to, pc(1, 1)),
            Error::LastUsablePokemon
        ));
    }

    // Quem não luta pode sair.
    let mut from = open(&Builder::new(Version::FireRed).party(&[fighter, fainted]));
    let mut to = open(&Builder::new(Version::Emerald));
    move_pokemon(&mut from, party(2), &mut to, pc(1, 1)).unwrap();
}

#[test]
fn refuses_occupied_empty_and_damaged_slots() {
    let mut damaged = Mon::default().boxed();
    damaged[50] ^= 1;
    let mut from = open(
        &Builder::new(Version::FireRed)
            .boxed(1, 1, &Mon::default())
            .boxed_raw(1, 2, damaged),
    );
    let mut to = open(
        &Builder::new(Version::Emerald)
            .boxed(1, 1, &Mon::default())
            .boxed_raw(1, 2, damaged),
    );
    let (good, bad, empty) = (pc(1, 1), pc(1, 2), pc(1, 3));

    for target in [good, bad] {
        assert!(matches!(
            refuse(&mut from, Location::Pc(good), &mut to, target),
            Error::SlotOccupied(_)
        ));
    }
    assert!(matches!(
        refuse(&mut from, Location::Pc(empty), &mut to, empty),
        Error::EmptySlot(_)
    ));
    assert!(matches!(
        refuse(&mut from, party(4), &mut to, empty),
        Error::EmptySlot(_)
    ));
    assert!(matches!(
        refuse(&mut from, Location::Pc(bad), &mut to, empty),
        Error::DamagedPokemon(_)
    ));
}

#[test]
fn refuses_when_one_block_is_damaged() {
    let builder = Builder::new(Version::FireRed).boxed(1, 1, &Mon::default());
    let mut file = builder.build();
    builder.write_block(&mut file, 0, 2, 0);
    file[50] ^= 1;
    let mut from = Save::from_bytes(file).unwrap();
    let mut to = open(&Builder::new(Version::Emerald));
    assert!(matches!(
        refuse(&mut from, Location::Pc(pc(1, 1)), &mut to, pc(1, 1)),
        Error::DamagedSaveBlock
    ));
}

#[test]
fn leaves_the_other_block_and_extra_bytes_alone() {
    let builder = Builder::new(Version::Emerald);
    let mut file = builder.build();
    builder.write_block(&mut file, 0, 2, 0);
    file[0x1C000..0x20000].fill(0x5A); // Hall da Fama e outros dados
    file.extend([0x77; 16]); // relógio que o mGBA acrescenta no fim
    let before = file.clone();

    let mut from = open(&Builder::new(Version::FireRed).boxed(1, 1, &Mon::default()));
    let mut to = Save::from_bytes(file).unwrap();
    move_pokemon(&mut from, Location::Pc(pc(1, 1)), &mut to, pc(1, 1)).unwrap();

    assert_ne!(to.as_bytes()[..BLOCK_B], before[..BLOCK_B]);
    assert!(to.as_bytes()[BLOCK_B..] == before[BLOCK_B..]);
    assert_block_is_sound(to.as_bytes(), 0);
}
