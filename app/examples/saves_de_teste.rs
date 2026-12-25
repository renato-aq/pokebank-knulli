//! Monta saves sintéticos para experimentar o aplicativo sem usar os seus.
//!
//! cargo run --example saves_de_teste -- <pasta>

#[path = "../../pokebank/tests/common/mod.rs"]
mod common;

use std::{env, fs, path::Path};

use common::{Builder, Mon, Version};

fn mon(species: u16, name: &'static str, level: u8) -> Mon {
    Mon {
        personality: 0x9E37_79B9u32.wrapping_mul(u32::from(species)),
        level,
        ..Mon::named(name, species)
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let folder = env::args()
        .nth(1)
        .ok_or("diga a pasta onde criar os saves")?;
    fs::create_dir_all(&folder)?;
    let write =
        |name: &str, builder: Builder| fs::write(Path::new(&folder).join(name), builder.build());

    let mut fire_red = Builder::new(Version::FireRed).party(&[
        mon(6, "CHARIZARD", 42),
        mon(25, "FAISCA", 31),
        mon(143, "SNORLAX", 38),
        mon(131, "LAPRAS", 36),
    ]);
    fire_red.trainer = "RED";
    let boxed: [(usize, usize, u16, &str); 14] = [
        (1, 1, 1, "BULBASAUR"),
        (1, 2, 7, "SQUIRTLE"),
        (1, 3, 37, "VULPIX"),
        (1, 4, 58, "GROWLITHE"),
        (1, 6, 77, "PONYTA"),
        (1, 7, 63, "ABRA"),
        (1, 8, 94, "GENGAR"),
        (1, 9, 133, "EEVEE"),
        (1, 11, 123, "SCYTHER"),
        (1, 13, 147, "DRATINI"),
        (1, 14, 113, "CHANSEY"),
        (1, 19, 129, "MAGIKARP"),
        (1, 20, 92, "GASTLY"),
        (2, 1, 150, "MEWTWO"),
    ];
    for (box_number, slot, species, name) in boxed {
        fire_red = fire_red.boxed(box_number, slot, &mon(species, name, 5));
    }
    fire_red = fire_red
        .boxed(
            1,
            15,
            &Mon {
                egg: true,
                ..mon(175, "TOGEPI", 5)
            },
        )
        .boxed(
            1,
            21,
            &Mon {
                item: 121,
                ..mon(16, "PIDGEY", 5)
            },
        );

    let mut emerald =
        Builder::new(Version::Emerald).party(&[mon(285, "SWAMPERT", 36), mon(25, "PIKACHU", 22)]);
    emerald.trainer = "MAY";
    let boxed: [(usize, usize, u16, &str); 7] = [
        (1, 1, 277, "TREECKO"),
        (1, 2, 280, "TORCHIC"),
        (1, 3, 283, "MUDKIP"),
        (1, 5, 183, "MARILL"),
        (1, 7, 41, "ZUBAT"),
        (1, 8, 74, "GEODUDE"),
        (1, 12, 81, "MAGNEMITE"),
    ];
    for (box_number, slot, species, name) in boxed {
        emerald = emerald.boxed(box_number, slot, &mon(species, name, 5));
    }

    write("FireRed teste.srm", fire_red.clone())?;
    write(
        "Pokemon - FireRed Version (USA, Europe) (Rev 1).srm",
        fire_red,
    )?;
    write("Emerald teste.srm", emerald)?;
    Ok(())
}
