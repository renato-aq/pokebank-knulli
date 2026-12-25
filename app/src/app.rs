//! O estado do aplicativo e o que cada botão faz com ele.

use std::path::{Path, PathBuf};

use pokebank::{
    BOX_COUNT, Error, Game, Location, PARTY_SIZE, PcSlot, SLOTS_PER_BOX, SaveFile, Slot,
    commit_transfer, move_pokemon,
};

use crate::{
    input::Button,
    saves::{self, FoundSave},
};

pub const COLUMNS: u8 = 6;
pub const ROWS: u8 = 5;
/// Página do time. As caixas são as páginas de 1 a 14.
pub const PARTY_PAGE: u8 = 0;

/// Os dois lados da tela. FireRed/LeafGreen fica sempre à esquerda e Emerald à direita.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Left,
    Right,
}

impl Side {
    pub const BOTH: [Self; 2] = [Self::Left, Self::Right];

    pub fn other(self) -> Self {
        match self {
            Self::Left => Self::Right,
            Self::Right => Self::Left,
        }
    }

    pub fn index(self) -> usize {
        self as usize
    }

    pub fn game(self) -> Game {
        match self {
            Self::Left => Game::FireRedLeafGreen,
            Self::Right => Game::Emerald,
        }
    }
}

pub struct App {
    folder: PathBuf,
    pub screen: Screen,
    pub is_running: bool,
}

/// Cada tela carrega só os dados dela. É como um componente por rota, com o próprio estado.
pub enum Screen {
    Picker(Picker),
    Boxes(Box<Boxes>),
}

/// A primeira tela: qual save de cada jogo.
pub struct Picker {
    pub saves: [Vec<FoundSave>; 2],
    pub cursors: [usize; 2],
    pub side: Side,
    pub notice: Option<String>,
}

/// A tela principal, com os dois jogos abertos.
pub struct Boxes {
    pub panels: [Panel; 2],
    pub side: Side,
    /// De onde saiu o Pokémon que está "na mão". Ele vem sempre do lado oposto ao cursor.
    pub carrying: Option<Location>,
    pub dialog: Option<Dialog>,
}

pub struct Panel {
    pub file: SaveFile,
    pub page: u8,
    /// Posição na página, a partir de 0.
    pub cursor: u8,
    pub has_auto_state: bool,
}

/// Uma mudança que já passou pelas conferências da biblioteca e espera o sim.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub from_side: Side,
    pub from: Location,
    pub to: PcSlot,
    pub pokemon: String,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    Confirm(Plan),
    /// Desenhado uma vez antes de gravar, porque a gravação segura o programa.
    Saving(Plan),
    Done(Plan),
    Problem {
        title: &'static str,
        message: String,
    },
}

impl App {
    pub fn new(folder: impl Into<PathBuf>) -> Self {
        let folder = folder.into();
        Self {
            screen: Screen::Picker(Picker::load(&folder)),
            folder,
            is_running: true,
        }
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn press(&mut self, button: Button) {
        match &mut self.screen {
            Screen::Picker(picker) => match button {
                Button::B => self.is_running = false,
                Button::A => match picker.open() {
                    Ok(boxes) => self.screen = Screen::Boxes(Box::new(boxes)),
                    Err(notice) => picker.notice = Some(notice),
                },
                _ => picker.navigate(button),
            },
            Screen::Boxes(boxes) => {
                if boxes.press(button) == Outcome::Leave {
                    self.screen = Screen::Picker(Picker::load(&self.folder));
                }
            }
        }
    }

    /// Há uma gravação esperando a tela "Gravando" aparecer?
    pub fn has_pending_write(&self) -> bool {
        matches!(&self.screen, Screen::Boxes(boxes) if matches!(boxes.dialog, Some(Dialog::Saving(_))))
    }

    /// Grava de verdade. O programa principal chama depois de desenhar o aviso.
    pub fn write(&mut self) {
        let Screen::Boxes(boxes) = &mut self.screen else {
            return;
        };
        let Some(Dialog::Saving(plan)) = boxes.dialog.take() else {
            return;
        };
        let result = boxes.transfer(&plan);

        // Relê os dois do disco, tenha dado certo ou não. O que aparece na tela é o que está
        // gravado, e uma falha não deixa uma mudança pela metade na memória.
        if let Err(error) = boxes.reload() {
            let notice = format!("Não consegui reabrir os saves: {error}");
            let mut picker = Picker::load(&self.folder);
            picker.notice = Some(notice);
            self.screen = Screen::Picker(picker);
            return;
        }
        boxes.dialog = Some(match result {
            Ok(()) => Dialog::Done(plan),
            Err(error @ Error::SourceNotWritten { .. }) => Dialog::Problem {
                title: "O Pokémon ficou nos dois saves",
                message: sentence(&error),
            },
            Err(error) => nothing_moved(&error),
        });
    }
}

impl Picker {
    fn load(folder: &Path) -> Self {
        let found = saves::find_saves(folder);
        let of = |side: Side| {
            found
                .iter()
                .filter(|save| save.game == side.game())
                .cloned()
                .collect()
        };
        Self {
            saves: Side::BOTH.map(of),
            cursors: [0, 0],
            side: Side::Left,
            notice: None,
        }
    }

    fn navigate(&mut self, button: Button) {
        self.notice = None;
        let last = self.saves[self.side.index()].len().saturating_sub(1);
        let cursor = &mut self.cursors[self.side.index()];
        match button {
            Button::Up => *cursor = cursor.saturating_sub(1),
            Button::Down => *cursor = (*cursor + 1).min(last),
            Button::Left => self.side = Side::Left,
            Button::Right => self.side = Side::Right,
            _ => {}
        }
    }

    fn open(&self) -> Result<Boxes, String> {
        let chosen = |side: Side| {
            self.saves[side.index()]
                .get(self.cursors[side.index()])
                .ok_or_else(|| format!("Falta um save de {}.", side.game()))
        };
        let open = |save: &FoundSave| {
            Panel::open(&save.path).map_err(|error| format!("{}: {error}", save.name()))
        };
        let (left, right) = (chosen(Side::Left)?, chosen(Side::Right)?);
        Ok(Boxes {
            panels: [open(left)?, open(right)?],
            side: Side::Left,
            carrying: None,
            dialog: None,
        })
    }
}

impl Panel {
    fn open(path: &Path) -> Result<Self, Error> {
        let file = SaveFile::open(path)?;
        Ok(Self {
            has_auto_state: saves::has_auto_state(file.path()),
            file,
            page: 1,
            cursor: 0,
        })
    }

    pub fn name(&self) -> String {
        saves::name_of(self.file.path())
    }

    /// Onde o cursor está, em termos do save.
    pub fn location(&self) -> Location {
        let number = self.cursor + 1;
        let location = if self.page == PARTY_PAGE {
            Location::party(number)
        } else {
            Location::pc(self.page, number)
        };
        location.expect("o cursor nunca sai da página")
    }

    fn turn_page(&mut self, step: i8, allow_party: bool) {
        let first = if allow_party { PARTY_PAGE } else { 1 };
        self.page = match (self.page, step) {
            (page, -1) if page <= first => BOX_COUNT,
            (BOX_COUNT, 1) => first,
            (page, step) => page.saturating_add_signed(step),
        };
        if self.page == PARTY_PAGE {
            self.cursor = self.cursor.min(PARTY_SIZE - 1);
        }
    }

    /// Anda dentro da página. Devolve `false` quando o cursor sairia pela lateral.
    fn step(&mut self, button: Button) -> bool {
        // O time é uma lista de uma coluna; a caixa é uma grade de 6 por 5.
        let (columns, rows) = if self.page == PARTY_PAGE {
            (1, PARTY_SIZE)
        } else {
            (COLUMNS, ROWS)
        };
        let (column, row) = (self.cursor % columns, self.cursor / columns);
        match button {
            Button::Up if row > 0 => self.cursor -= columns,
            Button::Down if row + 1 < rows => self.cursor += columns,
            Button::Left if column > 0 => self.cursor -= 1,
            Button::Right if column + 1 < columns => self.cursor += 1,
            Button::Left | Button::Right => return false,
            _ => {}
        }
        true
    }

    /// Entra pela lateral vinda do outro painel, na linha mais próxima.
    fn enter_from(&mut self, side: Side, row: u8) {
        self.cursor = if self.page == PARTY_PAGE {
            row.min(PARTY_SIZE - 1)
        } else {
            let column = if side == Side::Left { 0 } else { COLUMNS - 1 };
            row.min(ROWS - 1) * COLUMNS + column
        };
    }

    fn row(&self) -> u8 {
        if self.page == PARTY_PAGE {
            self.cursor
        } else {
            self.cursor / COLUMNS
        }
    }

    /// Leva o cursor para a primeira vaga, a partir da caixa que está na tela.
    fn go_to_empty_slot(&mut self) -> bool {
        let start = self.page.max(1);
        let boxes = (start..=BOX_COUNT).chain(1..start);
        for page in boxes {
            for number in 1..=SLOTS_PER_BOX {
                let at = Location::pc(page, number).expect("caixa e posição válidas");
                if self.file.save().slot(at) == Slot::Empty {
                    self.page = page;
                    self.cursor = number - 1;
                    return true;
                }
            }
        }
        false
    }
}

#[derive(PartialEq)]
enum Outcome {
    Stay,
    Leave,
}

impl Boxes {
    pub fn panel(&self, side: Side) -> &Panel {
        &self.panels[side.index()]
    }

    fn panel_mut(&mut self, side: Side) -> &mut Panel {
        &mut self.panels[side.index()]
    }

    /// O Pokémon sob o cursor.
    pub fn selected(&self) -> Slot {
        let panel = self.panel(self.side);
        panel.file.save().slot(panel.location())
    }

    /// O nome do Pokémon que está na mão.
    pub fn carried_name(&self) -> Option<String> {
        let from = self.carrying?;
        match self.panel(self.side.other()).file.save().slot(from) {
            Slot::Occupied(pokemon) => Some(display_name(&pokemon)),
            _ => None,
        }
    }

    fn press(&mut self, button: Button) -> Outcome {
        if let Some(dialog) = &self.dialog {
            self.dialog = match (dialog.clone(), button) {
                (Dialog::Confirm(plan), Button::A) => {
                    self.carrying = None;
                    Some(Dialog::Saving(plan))
                }
                (Dialog::Confirm(_), Button::B) => None,
                (Dialog::Done(_) | Dialog::Problem { .. }, Button::A | Button::B) => None,
                (dialog, _) => Some(dialog),
            };
            return Outcome::Stay;
        }

        match button {
            Button::A if self.carrying.is_some() => self.drop_here(),
            Button::A => self.pick_up(),
            Button::B if self.carrying.is_some() => {
                self.carrying = None;
                self.side = self.side.other();
            }
            Button::B => return Outcome::Leave,
            Button::L1 | Button::R1 => {
                let step = if button == Button::L1 { -1 } else { 1 };
                // Quem chega vai sempre para uma caixa, então o time não é destino.
                let allow_party = self.carrying.is_none();
                self.panel_mut(self.side).turn_page(step, allow_party);
            }
            direction => self.walk(direction),
        }
        Outcome::Stay
    }

    fn walk(&mut self, direction: Button) {
        let side = self.side;
        let row = self.panel(side).row();
        if self.panel_mut(side).step(direction) || self.carrying.is_some() {
            return;
        }
        let next = if direction == Button::Left {
            Side::Left
        } else {
            Side::Right
        };
        if next != side {
            self.side = next;
            self.panel_mut(next).enter_from(side, row);
        }
    }

    fn pick_up(&mut self) {
        let from = self.panel(self.side).location();
        match self.selected() {
            Slot::Empty => return,
            Slot::Damaged => {
                self.dialog = Some(nothing_moved(&Error::DamagedPokemon(from)));
                return;
            }
            Slot::Occupied(pokemon) if pokemon.holds_mail() => {
                self.dialog = Some(nothing_moved(&Error::HoldingMail));
                return;
            }
            Slot::Occupied(_) => {}
        }
        let destination = self.side.other();
        if self.panel_mut(destination).go_to_empty_slot() {
            self.carrying = Some(from);
            self.side = destination;
        } else {
            self.dialog = Some(Dialog::Problem {
                title: "Não movi nada",
                message: format!("As 14 caixas de {} estão cheias.", destination.game()),
            });
        }
    }

    /// Ensaia a mudança em cópias. Se a biblioteca recusar, o aviso aparece antes do "sim".
    fn drop_here(&mut self) {
        let (Some(from), Location::Pc(to)) = (self.carrying, self.panel(self.side).location())
        else {
            return;
        };
        let from_side = self.side.other();
        let mut source = self.panel(from_side).file.save().clone();
        let mut destination = self.panel(self.side).file.save().clone();
        self.dialog = Some(
            match move_pokemon(&mut source, from, &mut destination, to) {
                Ok(pokemon) => Dialog::Confirm(Plan {
                    from_side,
                    from,
                    to,
                    pokemon: display_name(&pokemon),
                }),
                Err(error) => nothing_moved(&error),
            },
        );
    }

    fn transfer(&mut self, plan: &Plan) -> Result<(), Error> {
        // Rust não deixa pegar dois `&mut` da mesma lista por índice. Separar a lista em duas
        // variáveis mostra ao compilador que são itens diferentes.
        let [left, right] = &mut self.panels;
        let (source, destination) = match plan.from_side {
            Side::Left => (&mut left.file, &mut right.file),
            Side::Right => (&mut right.file, &mut left.file),
        };
        move_pokemon(
            source.save_mut(),
            plan.from,
            destination.save_mut(),
            plan.to,
        )?;
        commit_transfer(source, destination)?;
        Ok(())
    }

    fn reload(&mut self) -> Result<(), Error> {
        for panel in &mut self.panels {
            let fresh = Panel::open(panel.file.path())?;
            panel.file = fresh.file;
            panel.has_auto_state = fresh.has_auto_state;
        }
        Ok(())
    }
}

pub fn display_name(pokemon: &pokebank::Pokemon) -> String {
    if pokemon.is_egg() {
        "Ovo".to_owned()
    } else {
        pokemon.nickname()
    }
}

fn nothing_moved(error: &Error) -> Dialog {
    Dialog::Problem {
        title: "Não movi nada",
        message: sentence(error),
    }
}

/// As mensagens da biblioteca são pedaços de frase. Aqui viram uma frase inteira.
fn sentence(error: &Error) -> String {
    let text = error.to_string();
    let mut letters = text.chars();
    let first = letters.next().into_iter().flat_map(char::to_uppercase);
    let mut sentence: String = first.chain(letters).collect();
    if !sentence.ends_with(['.', '!', ')']) {
        sentence.push('.');
    }
    sentence
}
