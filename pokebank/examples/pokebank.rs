//! Linha de comando pequena para experimentar a biblioteca.
//!
//! cargo run --example pokebank -- listar copia/FireRed.srm
//! cargo run --example pokebank -- mover copia/FireRed.srm time:2 copia/Emerald.srm caixa:1:5

use std::{env, error::Error, process::ExitCode};

use pokebank::{Location, PcSlot, Pokemon, SaveFile, Slot, commit_transfer, move_pokemon};

const HELP: &str = "\
Uso:
  pokebank listar <save>
  pokebank mover <save de origem> <posição> <save de destino> [caixa:C:P]

Posições:
  time:2       o segundo Pokémon do time
  caixa:3:15   a posição 15 da caixa 3

Sem a posição de destino, usa a primeira vaga do PC.
Feche o emulador antes de mover e trabalhe com cópias dos saves.";

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    // `as_slice` deixa comparar a lista inteira com cada formato de comando aceito.
    let result = match args
        .iter()
        .map(String::as_str)
        .collect::<Vec<_>>()
        .as_slice()
    {
        ["listar", path] => list(path),
        ["mover", source, from, destination] => transfer(source, from, destination, None),
        ["mover", source, from, destination, to] => transfer(source, from, destination, Some(to)),
        _ => {
            eprintln!("{HELP}");
            return ExitCode::FAILURE;
        }
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Erro: {error}");
            ExitCode::FAILURE
        }
    }
}

fn list(path: &str) -> Result<(), Box<dyn Error>> {
    let file = SaveFile::open(path)?;
    let save = file.save();
    println!(
        "{}, treinador {} (ID {})",
        save.game(),
        save.trainer_name(),
        save.trainer_id()
    );
    if save.has_damaged_block() {
        println!("Atenção: um dos dois blocos do save está danificado.");
    }

    println!("\nTime");
    for member in save.party() {
        println!(
            "  time:{}  {}, nível {}",
            member.at.number(),
            describe(&member.slot),
            member.level
        );
    }

    let mut current_box = 0;
    for at in PcSlot::all() {
        let slot = save.slot(Location::Pc(at));
        if slot == Slot::Empty {
            continue;
        }
        if at.box_number() != current_box {
            current_box = at.box_number();
            println!("\n{}", save.box_name(current_box).unwrap_or_default());
        }
        println!(
            "  caixa:{}:{}  {}",
            at.box_number(),
            at.slot_number(),
            describe(&slot)
        );
    }
    Ok(())
}

fn transfer(
    source: &str,
    from: &str,
    destination: &str,
    to: Option<&str>,
) -> Result<(), Box<dyn Error>> {
    let from = parse_location(from)?;
    let mut source = SaveFile::open(source)?;
    let mut destination = SaveFile::open(destination)?;
    let to = match to.map(parse_location).transpose()? {
        Some(Location::Pc(slot)) => slot,
        Some(Location::Party(_)) => return Err("o destino precisa ser uma caixa".into()),
        None => destination
            .save()
            .first_empty_pc_slot()
            .ok_or("todas as caixas do destino estão cheias")?,
    };

    let pokemon = move_pokemon(source.save_mut(), from, destination.save_mut(), to)?;
    let backups = commit_transfer(&mut source, &mut destination)?;

    println!(
        "{} foi para {} em {}",
        summary(&pokemon),
        Location::Pc(to),
        destination.path().display()
    );
    println!("Backup da origem:  {}", backups.source.display());
    println!("Backup do destino: {}", backups.destination.display());
    Ok(())
}

fn parse_location(text: &str) -> Result<Location, Box<dyn Error>> {
    let help = || format!("não entendi a posição \"{text}\"; use time:2 ou caixa:3:15");
    let number = |part: &str| part.parse::<u8>().map_err(|_| help());

    let parts: Vec<&str> = text.split(':').collect();
    match parts.as_slice() {
        ["time", slot] => Ok(Location::party(number(slot)?)?),
        ["caixa", box_number, slot] => Ok(Location::pc(number(box_number)?, number(slot)?)?),
        _ => Err(help().into()),
    }
}

fn describe(slot: &Slot) -> String {
    match slot {
        Slot::Empty => "vazio".into(),
        Slot::Damaged => "dados danificados ou Bad Egg".into(),
        Slot::Occupied(pokemon) => summary(pokemon),
    }
}

fn summary(pokemon: &Pokemon) -> String {
    if pokemon.is_egg() {
        return format!("Ovo de {}", pokemon.species_name());
    }
    let item = match pokemon.held_item() {
        Some(_) if pokemon.holds_mail() => ", com carta".to_owned(),
        Some(item) => format!(", segura o item {item}"),
        None => String::new(),
    };
    format!(
        "{} ({}), TO {}{item}",
        pokemon.nickname(),
        pokemon.species_name(),
        pokemon.original_trainer_name()
    )
}
