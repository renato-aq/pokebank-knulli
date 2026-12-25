//! Uma folha de pixels na memória e as poucas formas de que a tela precisa.
//!
//! Desenhar em memória, sem SDL, deixa os testes gerarem a tela sem janela nenhuma.

use fontdue::{Font, FontSettings};

pub const WIDTH: usize = 640;
pub const HEIGHT: usize = 480;

/// Uma cor no formato `0xRRGGBB`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u32);

impl Color {
    /// Mistura duas cores. `amount` 0 devolve `self`, 1 devolve `other`.
    pub fn mix(self, other: Self, amount: f32) -> Self {
        let channel = |shift: u32| {
            let from = (self.0 >> shift & 0xFF) as f32;
            let to = (other.0 >> shift & 0xFF) as f32;
            ((from + (to - from) * amount).round() as u32) << shift
        };
        Self(channel(16) | channel(8) | channel(0))
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Cresce (ou encolhe, se negativo) para todos os lados.
    pub fn grow(self, by: f32) -> Self {
        Self::new(
            self.x - by,
            self.y - by,
            self.w + 2.0 * by,
            self.h + 2.0 * by,
        )
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Medium,
    SemiBold,
}

pub struct Canvas {
    pixels: Vec<Color>,
    medium: Font,
    semi_bold: Font,
}

impl Default for Canvas {
    fn default() -> Self {
        // As fontes vão dentro do executável: nenhum arquivo para se perder no cartão.
        let load = |bytes: &[u8]| {
            Font::from_bytes(bytes, FontSettings::default()).expect("a fonte embutida é válida")
        };
        Self {
            pixels: vec![Color(0); WIDTH * HEIGHT],
            medium: load(include_bytes!("../fonts/BarlowSemiCondensed_500Medium.ttf")),
            semi_bold: load(include_bytes!(
                "../fonts/BarlowSemiCondensed_600SemiBold.ttf"
            )),
        }
    }
}

impl Canvas {
    pub fn pixels(&self) -> &[Color] {
        &self.pixels
    }

    /// Escreve os pixels como bytes B, G, R, X, o formato da textura no SDL.
    pub fn copy_to_bgrx(&self, target: &mut [u8], bytes_per_row: usize) {
        let rows = target.chunks_mut(bytes_per_row);
        for (row, pixels) in rows.zip(self.pixels.chunks(WIDTH)) {
            for (bytes, color) in row.as_chunks_mut::<4>().0.iter_mut().zip(pixels) {
                *bytes = (color.0 | 0xFF00_0000).to_le_bytes();
            }
        }
    }

    fn blend(&mut self, x: i32, y: i32, color: Color, amount: f32) {
        if amount <= 0.0 || !(0..WIDTH as i32).contains(&x) || !(0..HEIGHT as i32).contains(&y) {
            return;
        }
        let pixel = &mut self.pixels[y as usize * WIDTH + x as usize];
        *pixel = pixel.mix(color, amount.min(1.0));
    }

    /// Pinta uma forma descrita pela distância até a borda (negativa do lado de dentro). O
    /// pixel da borda fica meio pintado, e é isso que deixa as curvas lisas.
    fn shape(&mut self, area: Rect, color: Color, distance: impl Fn(f32, f32) -> f32) {
        let (left, top) = (area.x.floor() as i32 - 1, area.y.floor() as i32 - 1);
        let right = (area.x + area.w).ceil() as i32 + 1;
        let bottom = (area.y + area.h).ceil() as i32 + 1;
        for y in top..bottom {
            for x in left..right {
                let from_edge = distance(x as f32 + 0.5, y as f32 + 0.5);
                self.blend(x, y, color, 0.5 - from_edge);
            }
        }
    }

    pub fn fill(&mut self, area: Rect, radius: f32, color: Color) {
        self.shape(area, color, |x, y| rounded(area, radius, x, y));
    }

    /// Só o contorno, desenhado para dentro da área.
    pub fn outline(&mut self, area: Rect, radius: f32, thickness: f32, color: Color) {
        self.shape(area, color, |x, y| {
            let outside = rounded(area, radius, x, y);
            outside.max(-outside - thickness)
        });
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), thickness: f32, color: Color) {
        let area = Rect::new(
            from.0.min(to.0),
            from.1.min(to.1),
            (from.0 - to.0).abs(),
            (from.1 - to.1).abs(),
        );
        let (dx, dy) = (to.0 - from.0, to.1 - from.1);
        self.shape(area.grow(thickness), color, |x, y| {
            let (px, py) = (x - from.0, y - from.1);
            let along = ((px * dx + py * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            (px - dx * along).hypot(py - dy * along) - thickness / 2.0
        });
    }

    /// Um triângulo apontando para a esquerda ou para a direita.
    pub fn arrow(&mut self, x: f32, y: f32, size: f32, points_right: bool, color: Color) {
        let direction = if points_right { 1.0 } else { -1.0 };
        let area = Rect::new(x - size, y - size, 2.0 * size, 2.0 * size);
        self.shape(area, color, |px, py| {
            let (px, py) = ((px - x) * direction, (py - y).abs());
            // Dois lados inclinados e a base.
            ((px + py - size * 0.5) * 0.707).max(-px - size * 0.4)
        });
    }

    /// Escurece a tela inteira, para uma caixa de diálogo aparecer por cima.
    pub fn dim(&mut self, color: Color, amount: f32) {
        for pixel in &mut self.pixels {
            *pixel = pixel.mix(color, amount);
        }
    }

    /// Escreve uma linha com a base das letras em `y` e devolve a largura.
    pub fn text(
        &mut self,
        x: f32,
        y: f32,
        size: f32,
        weight: Weight,
        color: Color,
        text: &str,
    ) -> f32 {
        let mut pen = x;
        for letter in text.chars() {
            if let '♂' | '♀' = letter {
                self.gender_sign(letter, pen, y, size, color);
            } else {
                let (metrics, coverage) = self.font(weight).rasterize(letter, size);
                let left = pen.round() as i32 + metrics.xmin;
                let top = y.round() as i32 - metrics.ymin - metrics.height as i32;
                for (index, &amount) in coverage.iter().enumerate() {
                    let column = (index % metrics.width) as i32;
                    let row = (index / metrics.width) as i32;
                    self.blend(left + column, top + row, color, f32::from(amount) / 255.0);
                }
            }
            pen += self.advance(letter, size, weight);
        }
        pen - x
    }

    pub fn text_width(&self, size: f32, weight: Weight, text: &str) -> f32 {
        text.chars()
            .map(|letter| self.advance(letter, size, weight))
            .sum()
    }

    pub fn text_centered(
        &mut self,
        center: f32,
        y: f32,
        size: f32,
        weight: Weight,
        color: Color,
        text: &str,
    ) {
        let width = self.text_width(size, weight, text);
        self.text(center - width / 2.0, y, size, weight, color, text);
    }

    /// Corta o meio de um texto que não cabe. Nomes de ROM costumam mudar só no fim
    /// ("... teste"), e o fim precisa aparecer.
    pub fn shorten(&self, text: &str, size: f32, weight: Weight, max_width: f32) -> String {
        if self.text_width(size, weight, text) <= max_width {
            return text.to_owned();
        }
        let letters: Vec<char> = text.chars().collect();
        for kept in (2..letters.len()).rev() {
            let (start, end) = (kept.div_ceil(2), kept / 2);
            let short: String = letters[..start]
                .iter()
                .chain(&['…'])
                .chain(&letters[letters.len() - end..])
                .collect();
            if self.text_width(size, weight, &short) <= max_width {
                return short;
            }
        }
        "…".to_owned()
    }

    /// Quebra um texto em linhas. Uma palavra maior que a linha, como um caminho de arquivo,
    /// é cortada onde der.
    pub fn wrap(&self, text: &str, size: f32, weight: Weight, max_width: f32) -> Vec<String> {
        let fits = |line: &str| self.text_width(size, weight, line) <= max_width;
        let mut lines = vec![String::new()];
        for word in text.split_whitespace() {
            let line = lines.last_mut().expect("sempre há uma linha");
            let joined = if line.is_empty() {
                word.to_owned()
            } else {
                format!("{line} {word}")
            };
            if fits(&joined) {
                *line = joined;
                continue;
            }
            if !line.is_empty() {
                lines.push(String::new());
            }
            for letter in word.chars() {
                let line = lines.last_mut().expect("sempre há uma linha");
                line.push(letter);
                if !fits(line) && line.chars().count() > 1 {
                    line.pop();
                    lines.push(letter.to_string());
                }
            }
        }
        lines
    }

    fn font(&self, weight: Weight) -> &Font {
        match weight {
            Weight::Medium => &self.medium,
            Weight::SemiBold => &self.semi_bold,
        }
    }

    fn advance(&self, letter: char, size: f32, weight: Weight) -> f32 {
        match letter {
            '♂' | '♀' => size * 0.62,
            _ => self.font(weight).metrics(letter, size).advance_width,
        }
    }

    /// A fonte não tem ♂ e ♀, que aparecem em Nidoran e em apelidos. São um círculo e traços.
    fn gender_sign(&mut self, sign: char, x: f32, y: f32, size: f32, color: Color) {
        let (thickness, radius) = (size * 0.09, size * 0.17);
        let at = |dx: f32, dy: f32| (x + size * dx, y - size * dy);
        let center = if sign == '♂' {
            at(0.23, 0.2)
        } else {
            at(0.29, 0.46)
        };
        let circle = Rect::new(center.0, center.1, 0.0, 0.0).grow(radius);
        self.outline(circle, radius, thickness, color);
        let strokes = if sign == '♂' {
            [
                (at(0.35, 0.32), at(0.53, 0.52)),
                (at(0.36, 0.53), at(0.53, 0.53)),
                (at(0.53, 0.53), at(0.53, 0.35)),
            ]
        } else {
            [
                (at(0.29, 0.29), at(0.29, 0.02)),
                (at(0.16, 0.14), at(0.42, 0.14)),
                (at(0.16, 0.14), at(0.42, 0.14)),
            ]
        };
        for (from, to) in strokes {
            self.line(from, to, thickness, color);
        }
    }
}

/// Distância de um ponto até a borda de um retângulo de cantos redondos.
fn rounded(area: Rect, radius: f32, x: f32, y: f32) -> f32 {
    let dx = (x - (area.x + area.w / 2.0)).abs() - (area.w / 2.0 - radius);
    let dy = (y - (area.y + area.h / 2.0)).abs() - (area.h / 2.0 - radius);
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - radius
}
