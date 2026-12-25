//! Os jogos não usam ASCII: cada letra tem um código próprio.

const TERMINATOR: u8 = 0xFF;

/// Converte um texto do jogo (tabela ocidental) para `String`.
/// O que a tabela não cobre vira `?`, incluindo nomes de jogos japoneses.
pub(crate) fn decode(bytes: &[u8]) -> String {
    bytes
        .iter()
        .take_while(|&&byte| byte != TERMINATOR)
        .map(|&byte| decode_char(byte))
        .collect::<String>()
        .trim_end()
        .to_owned()
}

fn decode_char(byte: u8) -> char {
    // Letras e números são faixas contínuas, então basta somar a distância até o início.
    let from = |start: u8, first: char| char::from(first as u8 + (byte - start));
    match byte {
        0xBB..=0xD4 => from(0xBB, 'A'),
        0xD5..=0xEE => from(0xD5, 'a'),
        0xA1..=0xAA => from(0xA1, '0'),
        0x00 => ' ',
        0x01 => 'À',
        0x02 => 'Á',
        0x03 => 'Â',
        0x04 => 'Ç',
        0x05 => 'È',
        0x06 => 'É',
        0x07 => 'Ê',
        0x08 => 'Ë',
        0x09 => 'Ì',
        0x0B => 'Î',
        0x0C => 'Ï',
        0x0D => 'Ò',
        0x0E => 'Ó',
        0x0F => 'Ô',
        0x10 => 'Œ',
        0x11 => 'Ù',
        0x12 => 'Ú',
        0x13 => 'Û',
        0x14 => 'Ñ',
        0x15 => 'ß',
        0x16 => 'à',
        0x17 => 'á',
        0x19 => 'ç',
        0x1A => 'è',
        0x1B => 'é',
        0x1C => 'ê',
        0x1D => 'ë',
        0x1E => 'ì',
        0x20 => 'î',
        0x21 => 'ï',
        0x22 => 'ò',
        0x23 => 'ó',
        0x24 => 'ô',
        0x25 => 'œ',
        0x26 => 'ù',
        0x27 => 'ú',
        0x28 => 'û',
        0x29 => 'ñ',
        0x5A => 'Í',
        0x68 => 'â',
        0x6F => 'í',
        0xAB => '!',
        0xAC => '?',
        0xAD => '.',
        0xAE => '-',
        0xB0 => '…',
        0xB1 => '“',
        0xB2 => '”',
        0xB3 => '‘',
        0xB4 => '’',
        0xB5 => '♂',
        0xB6 => '♀',
        0xB8 => ',',
        0xBA => '/',
        0xF1 => 'Ä',
        0xF2 => 'Ö',
        0xF3 => 'Ü',
        0xF4 => 'ä',
        0xF5 => 'ö',
        0xF6 => 'ü',
        _ => '?',
    }
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn stops_at_the_terminator() {
        assert_eq!(decode(&[0xCC, 0xBF, 0xBE, 0xFF, 0xBB]), "RED");
    }

    #[test]
    fn decodes_digits_symbols_and_accents() {
        assert_eq!(
            decode(&[0xC7, 0xE6, 0xAD, 0x00, 0xA3, 0xB5, 0x1B]),
            "Mr. 2♂é"
        );
    }

    #[test]
    fn unknown_codes_become_question_marks() {
        assert_eq!(decode(&[0x50, 0xFF]), "?");
    }
}
