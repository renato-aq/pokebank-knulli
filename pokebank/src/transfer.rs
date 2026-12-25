//! A regra do jogo por trás de "mover um Pokémon".

use crate::{Error, Location, PcSlot, Pokemon, Save, Slot};

/// Tira um Pokémon de `source` e guarda numa posição livre do PC de `destination`.
///
/// O destino é sempre uma caixa, como num depósito normal. Quando você retira o Pokémon de
/// lá, o próprio jogo calcula nível, vida e atributos.
///
/// Se algo impede a mudança, a função devolve o erro antes de alterar qualquer um dos dois.
///
/// Os dois `&mut` são de propósito: o compilador não aceita passar o mesmo `Save` como
/// origem e destino.
pub fn move_pokemon(
    source: &mut Save,
    from: Location,
    destination: &mut Save,
    to: PcSlot,
) -> Result<Pokemon, Error> {
    // Primeiro todas as conferências...
    if source.has_damaged_block() || destination.has_damaged_block() {
        return Err(Error::DamagedSaveBlock);
    }
    let pokemon = match source.slot(from) {
        Slot::Occupied(pokemon) => pokemon,
        Slot::Empty => return Err(Error::EmptySlot(from)),
        Slot::Damaged => return Err(Error::DamagedPokemon(from)),
    };
    if pokemon.holds_mail() {
        return Err(Error::HoldingMail);
    }
    if let Location::Party(leaving) = from {
        let someone_can_fight = source
            .party()
            .iter()
            .any(|member| member.at != leaving && member.is_usable());
        if !someone_can_fight {
            return Err(Error::LastUsablePokemon);
        }
    }
    let target = Location::Pc(to);
    if destination.slot(target) != Slot::Empty {
        return Err(Error::SlotOccupied(target));
    }

    // ...e só depois as mudanças, que não têm mais como falhar.
    destination.put_in_pc(to, &pokemon);
    source.remove(from);
    Ok(pokemon)
}
