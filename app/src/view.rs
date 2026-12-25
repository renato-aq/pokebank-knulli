//! Desenha o estado. Nada aqui muda o [`App`]: a mesma tela sai sempre do mesmo estado.

use pokebank::{Location, Pokemon, SLOTS_PER_BOX, Slot};

use crate::{
    app::{
        App, Boxes, COLUMNS, Dialog, PARTY_PAGE, Panel, Picker, Plan, Screen, Side, display_name,
    },
    canvas::{Canvas, Color, HEIGHT, Rect, WIDTH, Weight},
    saves::FoundSave,
};

const INK: Color = Color(0x16181C);
const WHITE: Color = Color(0xFFFFFF);
const MUTED: Color = Color(0xB9BDC6);
const CURSOR: Color = Color(0xFFD23F);

const W: f32 = WIDTH as f32;
const H: f32 = HEIGHT as f32;
const HALF: f32 = W / 2.0;
/// Onde acabam os dois jogos e começa a faixa preta com os detalhes e os botões.
const BAR_TOP: f32 = 352.0;
const HINTS_Y: f32 = 463.0;
const MARGIN: f32 = 14.0;

/// Cada metade da tela tem a cor do cartucho do jogo.
fn game_color(side: Side) -> Color {
    match side {
        Side::Left => Color(0xB23B22),
        Side::Right => Color(0x12704F),
    }
}

fn half(side: Side) -> f32 {
    side.index() as f32 * HALF
}

pub fn draw(app: &App, canvas: &mut Canvas) {
    canvas.fill(Rect::new(0.0, 0.0, W, H), 0.0, INK);
    match &app.screen {
        Screen::Picker(picker) => draw_picker(app, picker, canvas),
        Screen::Boxes(boxes) => draw_boxes(boxes, canvas),
    }
}

// ---------------------------------------------------------------- escolha dos saves

const VISIBLE_SAVES: usize = 3;
const SAVE_HEIGHT: f32 = 82.0;

fn draw_picker(app: &App, picker: &Picker, canvas: &mut Canvas) {
    for side in Side::BOTH {
        draw_save_list(picker, side, canvas);
    }

    let is_empty = picker.saves.iter().all(Vec::is_empty);
    let (title, detail) = if let Some(notice) = &picker.notice {
        (notice.clone(), None)
    } else if is_empty {
        (
            "Não achei nenhum save de FireRed, LeafGreen ou Emerald.".to_owned(),
            Some(format!(
                "Procurei em {}. Salve pelo menu do jogo e feche o jogo antes de voltar aqui.",
                app.folder().display()
            )),
        )
    } else {
        (
            "Escolha um save de cada jogo.".to_owned(),
            Some(
                "Antes, salve pelo menu do jogo e feche o jogo. Depois, entre por Continue: \
                 um save state antigo desfaz a mudança."
                    .to_owned(),
            ),
        )
    };
    let mut y = BAR_TOP + 28.0;
    for line in canvas.wrap(&title, 21.0, Weight::SemiBold, W - 2.0 * MARGIN) {
        canvas.text(MARGIN, y, 21.0, Weight::SemiBold, WHITE, &line);
        y += 24.0;
    }
    if let Some(detail) = detail {
        for line in canvas.wrap(&detail, 18.0, Weight::Medium, W - 2.0 * MARGIN) {
            canvas.text(MARGIN, y, 18.0, Weight::Medium, MUTED, &line);
            y += 21.0;
        }
    }
    draw_hints(canvas, &[("A", "Abrir os dois"), ("B", "Sair")]);
}

fn draw_save_list(picker: &Picker, side: Side, canvas: &mut Canvas) {
    let color = game_color(side);
    let left = half(side);
    let is_active = picker.side == side;
    draw_half(side, is_active, canvas);
    canvas.text(
        left + MARGIN,
        40.0,
        25.0,
        Weight::SemiBold,
        WHITE,
        &side.game().to_string(),
    );

    let saves = &picker.saves[side.index()];
    let cursor = picker.cursors[side.index()];
    if saves.is_empty() {
        canvas.text(
            left + MARGIN,
            90.0,
            20.0,
            Weight::Medium,
            WHITE,
            "Nenhum save encontrado",
        );
    }
    // A lista rola quando o cursor passa do que cabe.
    let first = (cursor + 1).saturating_sub(VISIBLE_SAVES);
    for (row, save) in saves.iter().skip(first).take(VISIBLE_SAVES).enumerate() {
        let area = Rect::new(
            left + MARGIN,
            60.0 + row as f32 * (SAVE_HEIGHT + 10.0),
            HALF - 2.0 * MARGIN,
            SAVE_HEIGHT,
        );
        let is_chosen = first + row == cursor;
        draw_save(save, area, is_chosen, color, canvas);
        if is_chosen && is_active {
            draw_cursor(area, canvas);
        }
    }
    if saves.len() > VISIBLE_SAVES {
        let text = format!("{} de {}", cursor + 1, saves.len());
        let width = canvas.text_width(18.0, Weight::Medium, &text);
        canvas.text(
            left + HALF - MARGIN - width,
            40.0,
            18.0,
            Weight::Medium,
            WHITE,
            &text,
        );
    }
}

fn draw_save(save: &FoundSave, area: Rect, is_chosen: bool, color: Color, canvas: &mut Canvas) {
    let (background, text) = if is_chosen {
        (color.mix(WHITE, 0.92), INK)
    } else {
        (color.mix(INK, 0.28), WHITE)
    };
    canvas.fill(area, 7.0, background);
    let name = canvas.shorten(&save.name(), 21.0, Weight::SemiBold, area.w - 24.0);
    canvas.text(
        area.x + 12.0,
        area.y + 33.0,
        21.0,
        Weight::SemiBold,
        text,
        &name,
    );
    let trainer = format!("{}, ID {}", save.trainer, save.trainer_id);
    canvas.text(
        area.x + 12.0,
        area.y + 61.0,
        19.0,
        Weight::Medium,
        text,
        &trainer,
    );
}

// ---------------------------------------------------------------- as duas boxes

const GRID_TOP: f32 = 98.0;
const CELL: f32 = 49.0;
const PARTY_ROW: f32 = 40.8;

fn draw_boxes(boxes: &Boxes, canvas: &mut Canvas) {
    for side in Side::BOTH {
        draw_panel(boxes, side, canvas);
    }
    draw_details(boxes, canvas);

    let hints: &[(&str, &str)] = if boxes.carrying.is_some() {
        &[
            ("A", "Soltar aqui"),
            ("B", "Desistir"),
            ("L1 R1", "Trocar caixa"),
        ]
    } else {
        &[("A", "Pegar"), ("B", "Voltar"), ("L1 R1", "Caixas e time")]
    };
    if let Some(dialog) = &boxes.dialog {
        draw_hints(canvas, hints);
        canvas.dim(INK, 0.72);
        draw_dialog(boxes, dialog, canvas);
    } else {
        draw_hints(canvas, hints);
    }
}

/// O lado sem o cursor fica mais escuro.
fn panel_color(side: Side, is_active: bool) -> Color {
    let color = game_color(side);
    if is_active {
        color
    } else {
        color.mix(INK, 0.38)
    }
}

fn draw_half(side: Side, is_active: bool, canvas: &mut Canvas) {
    let area = Rect::new(half(side), 0.0, HALF, BAR_TOP);
    canvas.fill(area, 0.0, panel_color(side, is_active));
}

fn draw_panel(boxes: &Boxes, side: Side, canvas: &mut Canvas) {
    let panel = boxes.panel(side);
    let save = panel.file.save();
    let left = half(side) + MARGIN - 1.0;
    let width = HALF - 2.0 * (MARGIN - 1.0);
    let is_active = boxes.side == side;
    draw_half(side, is_active, canvas);

    canvas.text(
        left,
        29.0,
        22.0,
        Weight::SemiBold,
        WHITE,
        &side.game().to_string(),
    );
    let trainer = save.trainer_name();
    let trainer_width = canvas.text_width(19.0, Weight::Medium, &trainer);
    canvas.text(
        left + width - trainer_width,
        29.0,
        19.0,
        Weight::Medium,
        WHITE,
        &trainer,
    );
    let name = canvas.shorten(&panel.name(), 17.0, Weight::Medium, width);
    canvas.text(left, 50.0, 17.0, Weight::Medium, WHITE, &name);

    draw_page_title(panel, left, width, side, is_active, canvas);
    if panel.page == PARTY_PAGE {
        draw_party(boxes, side, left, width, canvas);
    } else {
        draw_grid(boxes, side, left, canvas);
    }
}

fn draw_page_title(
    panel: &Panel,
    left: f32,
    width: f32,
    side: Side,
    is_active: bool,
    canvas: &mut Canvas,
) {
    let save = panel.file.save();
    let title = if panel.page == PARTY_PAGE {
        "Time".to_owned()
    } else {
        let used = (1..=SLOTS_PER_BOX)
            .filter_map(|number| Location::pc(panel.page, number).ok())
            .filter(|&at| save.slot(at) != Slot::Empty)
            .count();
        let name = save.box_name(panel.page).unwrap_or_default();
        format!("{name} ({used}/{SLOTS_PER_BOX})")
    };
    let strip = Rect::new(left, 60.0, width, 32.0);
    canvas.fill(strip, 6.0, game_color(side).mix(INK, 0.5));
    canvas.text_centered(
        left + width / 2.0,
        83.0,
        21.0,
        Weight::SemiBold,
        WHITE,
        &title,
    );
    if is_active {
        canvas.arrow(left + 16.0, 76.0, 10.0, false, CURSOR);
        canvas.arrow(left + width - 16.0, 76.0, 10.0, true, CURSOR);
    }
}

fn draw_grid(boxes: &Boxes, side: Side, left: f32, canvas: &mut Canvas) {
    let panel = boxes.panel(side);
    for index in 0..SLOTS_PER_BOX {
        let at = Location::pc(panel.page, index + 1).expect("posição da grade");
        let area = Rect::new(
            left + f32::from(index % COLUMNS) * CELL,
            GRID_TOP + f32::from(index / COLUMNS) * CELL,
            CELL,
            CELL,
        )
        .grow(-1.5);
        let color = panel_color(side, boxes.side == side);
        draw_tile(
            &panel.file.save().slot(at),
            area,
            color,
            is_lifted(boxes, side, at),
            canvas,
        );
    }
    if boxes.side == side {
        let area = Rect::new(
            left + f32::from(panel.cursor % COLUMNS) * CELL,
            GRID_TOP + f32::from(panel.cursor / COLUMNS) * CELL,
            CELL,
            CELL,
        )
        .grow(-1.5);
        if let Some(name) = boxes.carried_name() {
            draw_carried(&name, area, side, canvas);
        }
        draw_cursor(area, canvas);
    }
}

fn is_lifted(boxes: &Boxes, side: Side, at: Location) -> bool {
    boxes.carrying == Some(at) && boxes.side != side
}

fn draw_tile(slot: &Slot, area: Rect, color: Color, is_lifted: bool, canvas: &mut Canvas) {
    let label = match slot {
        Slot::Empty => {
            canvas.fill(area, 6.0, color.mix(INK, 0.3));
            return;
        }
        Slot::Damaged => "?!".to_owned(),
        Slot::Occupied(pokemon) => tile_label(pokemon),
    };
    if is_lifted {
        // Um contorno marca de onde ele vai sair.
        canvas.outline(area, 6.0, 2.0, WHITE);
        canvas.text_centered(
            area.x + area.w / 2.0,
            area.y + 29.0,
            17.0,
            Weight::SemiBold,
            WHITE,
            &label,
        );
        return;
    }
    canvas.fill(area, 6.0, color.mix(WHITE, 0.92));
    canvas.text_centered(
        area.x + area.w / 2.0,
        area.y + 29.0,
        17.0,
        Weight::SemiBold,
        INK,
        &label,
    );
}

/// O começo do nome da espécie. O nome inteiro aparece embaixo, com o cursor em cima.
fn tile_label(pokemon: &Pokemon) -> String {
    if pokemon.is_egg() {
        "Ovo".to_owned()
    } else {
        pokemon.species_name().chars().take(4).collect()
    }
}

/// O Pokémon na mão aparece um pouco deslocado, por cima da vaga.
fn draw_carried(name: &str, area: Rect, side: Side, canvas: &mut Canvas) {
    let lifted = Rect::new(area.x, area.y - 6.0, area.w, area.h);
    canvas.fill(lifted, 6.0, game_color(side.other()).mix(WHITE, 0.8));
    let label: String = name.chars().take(4).collect();
    canvas.text_centered(
        lifted.x + lifted.w / 2.0,
        lifted.y + 29.0,
        17.0,
        Weight::SemiBold,
        INK,
        &label,
    );
}

fn draw_party(boxes: &Boxes, side: Side, left: f32, width: f32, canvas: &mut Canvas) {
    let panel = boxes.panel(side);
    let color = panel_color(side, boxes.side == side);
    let party = panel.file.save().party();
    for index in 0..pokebank::PARTY_SIZE {
        let area = Rect::new(
            left,
            GRID_TOP + f32::from(index) * PARTY_ROW,
            width,
            PARTY_ROW,
        )
        .grow(-1.5);
        if let Some(member) = party.get(usize::from(index)) {
            let lifted = is_lifted(boxes, side, Location::Party(member.at));
            let ink = if lifted { WHITE } else { INK };
            if lifted {
                canvas.outline(area, 6.0, 2.0, WHITE);
            } else {
                canvas.fill(area, 6.0, color.mix(WHITE, 0.92));
            }
            let name = match &member.slot {
                Slot::Occupied(pokemon) => display_name(pokemon),
                _ => "Dados danificados".to_owned(),
            };
            let baseline = area.y + 26.0;
            canvas.text(area.x + 12.0, baseline, 20.0, Weight::SemiBold, ink, &name);
            let level = format!("Nv. {}", member.level);
            let level_width = canvas.text_width(19.0, Weight::Medium, &level);
            canvas.text(
                area.x + area.w - 12.0 - level_width,
                baseline,
                19.0,
                Weight::Medium,
                ink,
                &level,
            );
        } else {
            canvas.fill(area, 6.0, color.mix(INK, 0.3));
        }
        if boxes.side == side && panel.cursor == index {
            draw_cursor(area, canvas);
        }
    }
}

fn draw_details(boxes: &Boxes, canvas: &mut Canvas) {
    let (title, detail) = if let Some(name) = boxes.carried_name() {
        (
            format!("Levando {name}"),
            if boxes.selected() == Slot::Empty {
                format!("Escolha uma vaga em {}.", boxes.side.game())
            } else {
                "Esta vaga está ocupada. Escolha uma livre.".to_owned()
            },
        )
    } else {
        match boxes.selected() {
            Slot::Empty => ("Vaga livre".to_owned(), String::new()),
            Slot::Damaged => (
                "Dados danificados".to_owned(),
                "Pode ser um Bad Egg. O pokebank não mexe nele.".to_owned(),
            ),
            Slot::Occupied(pokemon) => describe(&pokemon),
        }
    };
    canvas.text(
        MARGIN,
        BAR_TOP + 34.0,
        27.0,
        Weight::SemiBold,
        WHITE,
        &title,
    );
    canvas.text(MARGIN, BAR_TOP + 62.0, 20.0, Weight::Medium, MUTED, &detail);
}

fn describe(pokemon: &Pokemon) -> (String, String) {
    if pokemon.is_egg() {
        return (
            "Ovo".to_owned(),
            "Continua chocando no outro jogo.".to_owned(),
        );
    }
    let (nickname, species) = (pokemon.nickname(), pokemon.species_name());
    let title = if nickname.eq_ignore_ascii_case(species) {
        species.to_owned()
    } else {
        format!("{nickname} ({species})")
    };
    let item = match pokemon.held_item() {
        Some(_) if pokemon.holds_mail() => ". Segura uma carta: tire no jogo para poder mover",
        Some(_) => ". O item que ele segura vai junto",
        None => "",
    };
    let trainer = format!(
        "Treinador original: {}, ID {}{item}.",
        pokemon.original_trainer_name(),
        pokemon.original_trainer_id()
    );
    (title, trainer)
}

// ---------------------------------------------------------------- peças comuns

fn draw_cursor(area: Rect, canvas: &mut Canvas) {
    // A borda escura por fora mantém o amarelo visível em cima de qualquer cor.
    canvas.outline(area.grow(4.5), 10.0, 2.0, INK);
    canvas.outline(area.grow(3.0), 9.0, 4.0, CURSOR);
}

/// As dicas de botão no rodapé: a tecla num quadrado claro e o que ela faz.
fn draw_hints(canvas: &mut Canvas, hints: &[(&str, &str)]) {
    draw_keys(canvas, MARGIN, HINTS_Y, hints, WHITE, INK);
}

fn draw_keys(
    canvas: &mut Canvas,
    mut x: f32,
    y: f32,
    hints: &[(&str, &str)],
    color: Color,
    background: Color,
) {
    for (button, action) in hints {
        let label = canvas.text_width(17.0, Weight::SemiBold, button);
        let key = Rect::new(x, y - 19.0, (label + 14.0).max(26.0), 26.0);
        canvas.fill(key, 6.0, color);
        let center = key.x + key.w / 2.0;
        canvas.text_centered(center, y, 17.0, Weight::SemiBold, background, button);
        x += key.w + 8.0;
        x += canvas.text(x, y, 19.0, Weight::Medium, color, action) + 22.0;
    }
}

fn draw_dialog(boxes: &Boxes, dialog: &Dialog, canvas: &mut Canvas) {
    let body = |text: String| (text, Weight::Medium, INK);
    let strong = |text: String| (text, Weight::SemiBold, INK);

    let (title, paragraphs, hints): (String, Vec<_>, &[(&str, &str)]) = match dialog {
        Dialog::Confirm(plan) => {
            let mut paragraphs = vec![
                strong(format!("De: {}, {}", plan.from_side.game(), place(boxes, plan.from_side, plan.from))),
                strong(format!("Para: {}", destination(boxes, plan))),
                body("Os dois jogos precisam estar fechados. Faço um backup dos dois saves antes de gravar.".to_owned()),
            ];
            paragraphs.extend(
                auto_state_warning(boxes).map(|text| (text, Weight::SemiBold, Color(0xA3240F))),
            );
            (
                format!("Mover {}?", plan.pokemon),
                paragraphs,
                &[("A", "Mover"), ("B", "Agora não")],
            )
        }
        Dialog::Saving(plan) => (
            format!("Movendo {}", plan.pokemon),
            vec![body(
                "Gravando os dois saves. Não desligue o portátil.".to_owned(),
            )],
            &[],
        ),
        Dialog::Done(plan) => {
            let mut paragraphs = vec![
                strong(destination(boxes, plan)),
                body("No jogo, entre por Continue, não por um save state antigo. Os backups ficaram na pasta dos saves, com final .bak.".to_owned()),
            ];
            paragraphs.extend(
                auto_state_warning(boxes).map(|text| (text, Weight::SemiBold, Color(0xA3240F))),
            );
            (
                format!("{} mudou de jogo", plan.pokemon),
                paragraphs,
                &[("A", "Continuar")],
            )
        }
        Dialog::Problem { title, message } => (
            (*title).to_owned(),
            vec![body(message.clone())],
            &[("A", "Entendi")],
        ),
    };

    const WIDTH: f32 = 540.0;
    const PADDING: f32 = 26.0;
    const LINE: f32 = 25.0;
    let lines: Vec<Vec<String>> = paragraphs
        .iter()
        .map(|(text, weight, _)| canvas.wrap(text, 20.0, *weight, WIDTH - 2.0 * PADDING))
        .collect();
    let text_height: f32 = lines
        .iter()
        .map(|lines| lines.len() as f32 * LINE + 7.0)
        .sum();
    let footer = if hints.is_empty() { 0.0 } else { 46.0 };
    let height = 66.0 + text_height + footer + 12.0;
    let area = Rect::new(
        (W - WIDTH) / 2.0,
        ((H - height) / 2.0).max(8.0),
        WIDTH,
        height,
    );
    canvas.fill(area, 12.0, WHITE);

    let left = area.x + PADDING;
    canvas.text(left, area.y + 44.0, 28.0, Weight::SemiBold, INK, &title);
    let mut y = area.y + 82.0;
    for ((_, weight, color), lines) in paragraphs.iter().zip(&lines) {
        for line in lines {
            canvas.text(left, y, 20.0, *weight, *color, line);
            y += LINE;
        }
        y += 7.0;
    }
    if !hints.is_empty() {
        let bottom = area.y + height;
        canvas.fill(
            Rect::new(left, bottom - 50.0, WIDTH - 2.0 * PADDING, 1.0),
            0.0,
            MUTED,
        );
        draw_keys(canvas, left, bottom - 17.0, hints, INK, WHITE);
    }
}

fn destination(boxes: &Boxes, plan: &Plan) -> String {
    let side = plan.from_side.other();
    format!(
        "{}, {}",
        side.game(),
        place(boxes, side, Location::Pc(plan.to))
    )
}

/// O lugar com o nome que a caixa tem no jogo, que o jogador pode ter trocado.
fn place(boxes: &Boxes, side: Side, at: Location) -> String {
    match at {
        Location::Party(slot) => format!("time, vaga {}", slot.number()),
        Location::Pc(slot) => {
            let name = boxes.panel(side).file.save().box_name(slot.box_number());
            format!("{}, vaga {}", name.unwrap_or_default(), slot.slot_number())
        }
    }
}

fn auto_state_warning(boxes: &Boxes) -> Option<String> {
    let names: Vec<String> = Side::BOTH
        .into_iter()
        .map(|side| boxes.panel(side))
        .filter(|panel| panel.has_auto_state)
        .map(Panel::name)
        .collect();
    if names.is_empty() {
        return None;
    }
    Some(format!(
        "Achei um save state automático de {}. Se o jogo abrir por ele, o Pokémon pode sumir. \
         Antes de jogar, desligue Salvar/Carregar Automático (Auto Save/Load) no Knulli.",
        names.join(" e de ")
    ))
}
