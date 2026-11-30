//! Desenho em software compartilhado entre as plataformas: sprite e formato do balão.
//! Cada plataforma só implementa `Surface` (um buffer BGRA pré-multiplicado) e desenha o texto.

use crate::easter::{self, Egg};
use crate::hats::{self, Hat};
use crate::sprites::Sheet;

/// Enfeites desenhados por cima do sprite.
#[derive(Debug, Clone, Copy, Default)]
pub struct Look {
    pub hat: Hat,
    /// Cadeira de praia: 0 = sem cadeira; (0, 1] = abrindo/fechando; 1 = aberta com o pet sentado.
    pub chair: f32,
    /// Trabalhando (esperando o Claude): capacete de obra por cima do chapéu e planta baixa na mão.
    pub working: bool,
    /// Relógio (s) e se está no ar: animam a hélice e a auréola.
    pub time: f32,
    pub airborne: bool,
    /// Easter egg do nome (crachá no peito, óculos, capacete azul).
    pub egg: Option<Egg>,
    /// Trabalhando "cozinhando": chapéu de cozinheiro e frigideira pegando fogo no lugar do capacete e da planta.
    pub cooking: bool,
}

/// Chave do que está desenhado (ver `Look::visual_key`).
pub type VisualKey = (Hat, Option<Egg>, bool, u32, bool, i32, u8);

impl Look {
    /// Qual dos dois quadros da chama (8 por segundo).
    fn flame_frame(&self) -> usize {
        ((self.time * 8.0) as i32).rem_euclid(2) as usize
    }

    /// Tudo no visual que muda o desenho (o relógio só conta quando anima a hélice ou a auréola).
    /// Duas `Look` com a mesma chave desenham exatamente a mesma imagem.
    #[cfg_attr(windows, allow(dead_code))]
    pub fn visual_key(&self) -> VisualKey {
        let spin = self.hat.art_at(self.time, self.airborne).as_ptr() != self.hat.art().as_ptr();
        let bob = (self.hat.bob(self.time) * 8.0).round() as i32;
        let flame = if self.working && self.cooking { 1 + self.flame_frame() as u8 } else { 0 };
        (self.hat, self.egg, self.working, self.chair.to_bits(), spin, bob, flame)
    }
}

/// Imagem RGBA comum (prévia na janela de personalização e testes).
pub struct Raster {
    pub w: i32,
    pub h: i32,
    pub rgba: Vec<u8>,
}

impl Raster {
    pub fn new(w: i32, h: i32) -> Self {
        Self { w, h, rgba: vec![0; (w * h * 4) as usize] }
    }
}

impl Surface for Raster {
    fn size(&self) -> (i32, i32) {
        (self.w, self.h)
    }

    fn put(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if x >= 0 && y >= 0 && x < self.w && y < self.h && rgba[3] != 0 {
            let i = ((y * self.w + x) * 4) as usize;
            self.rgba[i..i + 4].copy_from_slice(&rgba);
        }
    }
}

pub trait Surface {
    fn size(&self) -> (i32, i32);
    /// Pinta um pixel RGBA (não pré-multiplicado) por cima do buffer.
    fn put(&mut self, x: i32, y: i32, rgba: [u8; 4]);

    fn fill_rect(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, c: [u8; 4]) {
        let (w, h) = self.size();
        for y in y0.max(0)..y1.min(h) {
            for x in x0.max(0)..x1.min(w) {
                self.put(x, y, c);
            }
        }
    }
}

/// Retângulo do sprite dentro da janela (px).
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct SpriteRect {
    pub x0: i32,
    pub y0: i32,
    pub w: i32,
    pub h: i32,
}

/// Desenha o frame ancorado embaixo e centralizado. `k`: px de tela por px do quadro.
pub fn draw_sprite<S: Surface>(
    s: &mut S,
    sheet: &Sheet,
    frame: (u32, u32),
    flip: bool,
    k: f32,
    look: &Look,
) -> SpriteRect {
    let (win_w, win_h) = s.size();
    let (fw, fh) = (sheet.fw as i32, sheet.fh as i32);
    let sprite_w = (fw as f32 * k).round() as i32;
    let sprite_h = (fh as f32 * k).round() as i32;
    let sx0 = win_w / 2 - sprite_w / 2;
    let sy0 = win_h - sprite_h;
    let edge = |i: i32| (i as f32 * k).round() as i32;
    // sentado: o corpo afunda na cadeira (só na segunda metade da abertura)
    let sink = if look.chair > 0.0 {
        let unit = (sheet.fw as f32 / 32.0).max(1.0);
        (CHAIR_SINK * unit * smoothstep((look.chair - 0.5) * 2.0) * k).round() as i32
    } else {
        0
    };
    let whale = look.egg.is_some_and(Egg::whale);
    let robot = look.egg.is_some_and(Egg::robot);
    // baleia: as perninhas encurtam (o corpo desce e o que passa do chão é cortado)
    let sink = if whale {
        let unit = (sheet.fw as f32 / 32.0).max(1.0);
        sink + (WHALE_SINK * unit * k).round() as i32
    } else {
        sink
    };
    let ground_y = sy0 + edge(sheet.chair_anchor().1);
    let chair = (look.chair > 0.0).then(|| ChairGeom::new(sheet, k, look.chair, (sx0, sy0)));
    if let Some(c) = &chair {
        c.draw(s, ChairLayer::Back);
    }
    // sentado, as perninhas ficam escondidas embaixo do assento: não desenha abaixo dele
    let mut clip_y = match &chair {
        Some(c) if look.chair > 0.5 => c.seat_bottom_y(),
        _ => i32::MAX,
    };
    if whale {
        clip_y = clip_y.min(ground_y);
    }
    for y in 0..fh {
        if sy0 + sink + edge(y) >= clip_y {
            break;
        }
        for x in 0..fw {
            let srcx = if flip { fw - 1 - x } else { x };
            let mut p = sheet.img.get_pixel(frame.0 + srcx as u32, frame.1 + y as u32).0;
            if p[3] == 0 {
                continue;
            }
            if whale {
                p = whale_tint(p);
            } else if robot && sy_frame_is_leg(y, sheet) {
                p = tint(p, [0x0F, 0x62, 0xFE]);
            }
            s.fill_rect(sx0 + edge(x), sy0 + sink + edge(y), sx0 + edge(x + 1), sy0 + sink + edge(y + 1), p);
        }
    }
    if let Some(egg) = look.egg {
        draw_egg(s, sheet, frame, flip, k, egg, (sx0, sy0 + sink));
    }
    let mut hat_box = None;
    if look.hat != Hat::None {
        let art = look.hat.art_at(look.time, look.airborne);
        let dy = look.hat.bob(look.time) * (sheet.fw as f32 / 32.0).max(1.0);
        hat_box = draw_art(s, sheet, frame, flip, k, art, (sx0, sy0 + sink), None, dy);
    }
    // Pilha de chapéus, de baixo para cima: o escolhido; o capacete do Bob (sempre, ele é o robô do IBM
    // Bob); ao trabalhar, o capacete (ou a peça do easter egg: preto, logo do Grok); e, ao cozinhar, o de
    // cozinheiro. Sem peça de easter egg, o cozinheiro ocupa o lugar do capacete.
    let origin = (sx0, sy0 + sink);
    let special = look.egg.and_then(Egg::work_hat);
    let mut pieces: Vec<&[&str]> = Vec::new();
    if robot {
        pieces.push(easter::HARD_HAT_BLUE);
    }
    if look.working {
        if look.cooking {
            if !robot {
                pieces.extend(special);
            }
            pieces.push(Hat::Chef.art());
        } else if !robot {
            pieces.push(special.unwrap_or(hats::HARD_HAT));
        }
    }
    draw_stack(s, sheet, frame, flip, k, origin, hat_box, look.hat.hard_hat_tilt(), &pieces);
    if look.working {
        if look.cooking {
            draw_held(s, sheet, flip, k, (sx0, sy0), hats::FRYING_PAN[look.flame_frame()], 10.0, 7.0);
        } else {
            draw_held(s, sheet, flip, k, (sx0, sy0), hats::BLUEPRINT, 9.0, 8.0);
        }
    }
    if let Some(c) = &chair {
        c.draw(s, ChairLayer::Front);
    }
    SpriteRect { x0: sx0, y0: sy0, w: sprite_w, h: sprite_h }
}

/// Quanto o corpo afunda na cadeira (px da arte).
const CHAIR_SINK: f32 = 3.0;

fn smoothstep(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[derive(Clone, Copy, PartialEq)]
enum ChairLayer {
    /// Encosto e armação: atrás do pet.
    Back,
    /// Assento, pernas e braços: na frente do pet.
    Front,
}

/// Cadeira de praia listrada, em pixel art. Medidas em "pixels da arte" (como os chapéus):
/// x em relação ao centro do corpo, h = altura acima do chão.
struct ChairGeom {
    k: f32,
    origin: (i32, i32),
    unit: f32,
    cx: f32,
    ground: f32,
    /// Escalas da animação de abrir (largura e altura).
    ws: f32,
    hs: f32,
}

const WOOD: [u8; 4] = [0x8B, 0x5A, 0x2B, 255];
const WOOD_DARK: [u8; 4] = [0x63, 0x3E, 0x1E, 255];
const STRIPE_A: [u8; 4] = [0x3E, 0x6F, 0xC9, 255];
const STRIPE_B: [u8; 4] = [0xF4, 0xF1, 0xE8, 255];
const STRIPE_SHADE: [u8; 4] = [0x2D, 0x52, 0x9C, 255];

impl ChairGeom {
    fn new(sheet: &Sheet, k: f32, open: f32, origin: (i32, i32)) -> Self {
        let (cx, ground) = sheet.chair_anchor();
        let e = smoothstep(open);
        Self {
            k,
            origin,
            unit: (sheet.fw as f32 / 32.0).max(1.0),
            cx: cx as f32,
            ground: ground as f32,
            ws: 0.1 + 0.9 * e,
            hs: 0.4 + 0.6 * e,
        }
    }

    /// Retângulo [dx0, dx1) x [h0, h1) em px da arte.
    fn rect<S: Surface>(&self, s: &mut S, dx: (f32, f32), h: (f32, f32), c: [u8; 4]) {
        let to_x = |dx: f32| self.origin.0 + ((self.cx + dx * self.ws * self.unit) * self.k).round() as i32;
        let to_y = |h: f32| self.origin.1 + ((self.ground - h * self.hs * self.unit) * self.k).round() as i32;
        let (x0, x1) = (to_x(dx.0), to_x(dx.1));
        let (y0, y1) = (to_y(h.1), to_y(h.0));
        s.fill_rect(x0, y0, x1.max(x0 + 1), y1.max(y0 + 1), c);
    }

    /// Linha (px da janela) da base do assento.
    fn seat_bottom_y(&self) -> i32 {
        self.origin.1 + ((self.ground - 4.0 * self.hs * self.unit) * self.k).round() as i32
    }

    fn stripes<S: Surface>(&self, s: &mut S, dx: (i32, i32), h: (f32, f32)) {
        let mut x = dx.0;
        while x < dx.1 {
            let c = if ((x - dx.0) / 2) % 2 == 0 { STRIPE_A } else { STRIPE_B };
            self.rect(s, (x as f32, (x + 2).min(dx.1) as f32), h, c);
            x += 2;
        }
    }

    fn draw<S: Surface>(&self, s: &mut S, layer: ChairLayer) {
        match layer {
            ChairLayer::Back => {
                // postes e barra de cima
                self.rect(s, (-12.0, -10.0), (3.0, 25.0), WOOD);
                self.rect(s, (10.0, 12.0), (3.0, 25.0), WOOD);
                self.rect(s, (-12.0, 12.0), (24.0, 26.0), WOOD);
                self.rect(s, (-12.0, 12.0), (24.0, 25.0), WOOD_DARK);
                // lona do encosto
                self.stripes(s, (-10, 10), (6.0, 24.0));
            }
            ChairLayer::Front => {
                // pernas
                self.rect(s, (-11.0, -9.0), (0.0, 4.0), WOOD);
                self.rect(s, (9.0, 11.0), (0.0, 4.0), WOOD);
                // assento
                self.stripes(s, (-12, 12), (4.0, 8.0));
                self.rect(s, (-12.0, 12.0), (4.0, 5.0), STRIPE_SHADE);
                // braços
                self.rect(s, (-13.0, -9.0), (8.0, 10.0), WOOD);
                self.rect(s, (9.0, 13.0), (8.0, 10.0), WOOD);
                self.rect(s, (-13.0, -9.0), (8.0, 8.8), WOOD_DARK);
                self.rect(s, (9.0, 13.0), (8.0, 8.8), WOOD_DARK);
            }
        }
    }
}

/// Miniatura do chapéu (1 px por pixel da arte; a UI amplia sem suavizar). None para "Nenhum".
pub fn hat_thumbnail(hat: Hat) -> Option<Raster> {
    let art = hat.art();
    let w = art.iter().map(|r| r.chars().count()).max()? as i32;
    let mut r = Raster::new(w, art.len() as i32);
    for (y, row) in art.iter().enumerate() {
        for (x, ch) in row.chars().enumerate() {
            if let Some(c) = crate::easter::color(ch) {
                r.put(x as i32, y as i32, c);
            }
        }
    }
    Some(r)
}

/// Retângulo em px do quadro (já espelhado se `flip`), sempre com ao menos 1 px na tela.
#[allow(clippy::too_many_arguments)]
fn fill_frame_rect<S: Surface>(
    s: &mut S,
    sheet: &Sheet,
    flip: bool,
    k: f32,
    origin: (i32, i32),
    (x0, y0, x1, y1): (f32, f32, f32, f32),
    c: [u8; 4],
) {
    let (x0, x1) = if flip { (sheet.fw as f32 - x1, sheet.fw as f32 - x0) } else { (x0, x1) };
    let px = |v: f32| (v * k).round() as i32;
    let (a, b) = (origin.0 + px(x0), origin.1 + px(y0));
    s.fill_rect(a, b, (origin.0 + px(x1)).max(a + 1), (origin.1 + px(y1)).max(b + 1), c);
}

/// Empilha as peças sobre o chapéu escolhido (`below`): em base dura a peça fica equilibrada na quina,
/// inclinada, e a próxima compensa um pouco; senão empilha reto (ou direto na cabeça).
#[allow(clippy::too_many_arguments)]
fn draw_stack<S: Surface>(
    s: &mut S,
    sheet: &Sheet,
    frame: (u32, u32),
    flip: bool,
    k: f32,
    origin: (i32, i32),
    mut below: Option<ArtBox>,
    mut tilt: Option<f32>,
    pieces: &[&[&str]],
) {
    for art in pieces {
        match (below, tilt) {
            (Some(b), Some(deg)) => {
                below = Some(draw_art_rotated(s, art, origin, k, &b, deg));
                tilt = Some(-deg * 0.5);
            }
            _ => {
                below = draw_art(s, sheet, frame, flip, k, art, origin, below.map(|b| b.top), 0.0);
                tilt = None;
            }
        }
    }
}

/// Escurece/clareia `p` na cor `rgb` mantendo luz e sombra do sprite (referência: o laranja do corpo).
fn tint(p: [u8; 4], rgb: [u8; 3]) -> [u8; 4] {
    let f = p[0] as f32 / 217.0;
    let c = |base: u8| (base as f32 * f).round().clamp(0.0, 255.0) as u8;
    [c(rgb[0]), c(rgb[1]), c(rgb[2]), p[3]]
}

/// A linha `y` (px do quadro) é de perna? (abaixo do corpo: os 6 últimos px da arte acima do chão)
fn sy_frame_is_leg(y: i32, sheet: &Sheet) -> bool {
    let unit = (sheet.fw as f32 / 32.0).max(1.0);
    y as f32 >= sheet.chair_anchor().1 as f32 - 6.0 * unit
}

/// Quanto a baleia afunda (px da arte): as perninhas viram cotocos.
const WHALE_SINK: f32 = 3.0;

/// Pinta o laranja do corpo de azul-baleia, mantendo luz e sombra do sprite (olhos e enfeites ficam como estão).
fn whale_tint(p: [u8; 4]) -> [u8; 4] {
    let is_body = p[0] > 150 && p[0] as i32 > p[1] as i32 + 45 && p[2] < 125;
    if !is_body {
        return p;
    }
    let f = p[0] as f32 / 217.0; // 217 = vermelho do corpo; sombras < 1, brilhos > 1
    let c = |base: f32| (base * f).round().clamp(0.0, 255.0) as u8;
    [c(0x4D as f32 * 0.95), c(0x6B as f32 * 0.95), c(0xE0 as f32), p[3]]
}

/// Detalhe do easter egg: crachá no peito, óculos ou as partes da baleia.
fn draw_egg<S: Surface>(s: &mut S, sheet: &Sheet, frame: (u32, u32), flip: bool, k: f32, egg: Egg, origin: (i32, i32)) {
    let unit = (sheet.fw as f32 / 32.0).max(1.0);
    let (cx, ground) = sheet.chair_anchor();
    let (cx, ground) = (cx as f32, ground as f32);
    if let Some(badge) = egg.badge() {
        // crachá preso no canto de baixo do corpo, do lado oposto ao da planta (no meio ele pareceria uma boca)
        let w = badge[0].chars().count() as f32;
        let top = ground - (egg.badge_lift() + badge.len() as f32) * unit;
        // a placa centralizada não espelha (o código `</>` continua legível quando ele anda para a esquerda)
        let (bcx, bflip) = if egg.badge_centered() && flip { (sheet.fw as f32 - cx, false) } else { (cx, flip) };
        let left = if egg.badge_centered() { bcx - w * unit / 2.0 } else { cx - 8.2 * unit - w * unit * 0.1 };
        for (ry, row) in badge.iter().enumerate() {
            for (rx, ch) in row.chars().enumerate() {
                let Some(c) = easter::color(ch) else { continue };
                let (x, y) = (left + rx as f32 * unit, top + ry as f32 * unit);
                fill_frame_rect(s, sheet, bflip, k, origin, (x, y, x + unit, y + unit), c);
            }
        }
    }
    if egg.whale() {
        // barriga clara na parte de baixo do corpo e o rabo do lado de trás (oposto ao que ele olha)
        let belly = [0xDC, 0xE8, 0xFF, 255];
        fill_frame_rect(s, sheet, flip, k, origin, (cx - 8.0 * unit, ground - 9.0 * unit, cx + 8.0 * unit, ground - 6.0 * unit), belly);
        let tail = easter::WHALE_TAIL;
        let left = cx - (8.0 + tail[0].chars().count() as f32 + 0.5) * unit;
        let top = ground - (5.0 + tail.len() as f32) * unit;
        for (ry, row) in tail.iter().enumerate() {
            for (rx, ch) in row.chars().enumerate() {
                let Some(c) = easter::color(ch) else { continue };
                let (x, y) = (left + rx as f32 * unit, top + ry as f32 * unit);
                fill_frame_rect(s, sheet, flip, k, origin, (x, y, x + unit, y + unit), c);
            }
        }
    }
    if egg.goggles() {
        let Some([l, r]) = sheet.eye_boxes(frame) else { return };
        const FRAME: [u8; 4] = [0x3A, 0x3F, 0x55, 255];
        const LENS: [u8; 4] = [0x8E, 0xB6, 0xF0, 255];
        let pad = unit;
        // tira que passa pela cabeça, atrás das lentes
        let mid = (l.1 + l.3 + 2) as f32 / 2.0;
        fill_frame_rect(s, sheet, flip, k, origin, (cx - 16.0, mid - unit * 0.5, cx + 16.0, mid + unit * 0.5), FRAME);
        for (x0, y0, x1, y1) in [l, r] {
            let (x0, y0, x1, y1) = (x0 as f32 - pad, y0 as f32 - pad, x1 as f32 + 1.0 + pad, y1 as f32 + 1.0 + pad);
            // aro da lente (4 lados) e um brilhinho no canto
            for rect in [
                (x0, y0, x1, y0 + unit),
                (x0, y1 - unit, x1, y1),
                (x0, y0, x0 + unit, y1),
                (x1 - unit, y0, x1, y1),
            ] {
                fill_frame_rect(s, sheet, flip, k, origin, rect, FRAME);
            }
            fill_frame_rect(s, sheet, flip, k, origin, (x0 + unit, y0 + unit, x0 + 2.0 * unit, y0 + 1.6 * unit), LENS);
        }
    }
}

/// Onde uma peça foi desenhada (px do quadro): para apoiar outra nela.
#[derive(Debug, Clone, Copy)]
struct ArtBox {
    left: f32,
    top: f32,
    unit: f32,
    /// Primeira coluna preenchida da linha de cima (a quina onde algo pode se apoiar).
    first_col: usize,
}

/// Desenha `art` girada `deg` graus (anti-horário: o lado direito sobe) em torno de um ponto de apoio na
/// base, colocado na quina de cima, à esquerda, da peça `under`. Amostra pixel a pixel (sem buracos).
fn draw_art_rotated<S: Surface>(
    s: &mut S,
    art: &[&str],
    origin: (i32, i32),
    k: f32,
    under: &ArtBox,
    deg: f32,
) -> ArtBox {
    let unit = under.unit;
    let rows = art.len() as f32;
    let cols = art.iter().map(|r| r.chars().count()).max().unwrap_or(0) as f32;
    // ponto de apoio na arte: perto do canto inferior esquerdo, um pouco para dentro
    let pivot_art = (2.0, rows - 0.3);
    // onde ele fica no quadro: a quina de cima do chapéu de baixo (um tico para dentro)
    let pivot_frame = (under.left + (under.first_col as f32 + 0.5) * unit, under.top + 1.3 * unit);
    let (sin, cos) = deg.to_radians().sin_cos();
    let to_screen = |fx: f32, fy: f32| (origin.0 as f32 + fx * k, origin.1 as f32 + fy * k);
    let (px, py) = to_screen(pivot_frame.0, pivot_frame.1);
    // caixa de busca na tela: os 4 cantos da arte girados
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (ax, ay) in [(0.0, 0.0), (cols, 0.0), (0.0, rows), (cols, rows)] {
        let (rx, ry) = ((ax - pivot_art.0) * unit, (ay - pivot_art.1) * unit);
        let (dx, dy) = (rx * cos + ry * sin, -rx * sin + ry * cos);
        let (sx, sy) = (px + dx * k, py + dy * k);
        x0 = x0.min(sx);
        y0 = y0.min(sy);
        x1 = x1.max(sx);
        y1 = y1.max(sy);
    }
    for y in y0.floor() as i32..=y1.ceil() as i32 {
        for x in x0.floor() as i32..=x1.ceil() as i32 {
            // inverso da rotação: do pixel da tela de volta para a arte
            let (dx, dy) = ((x as f32 + 0.5 - px) / k, (y as f32 + 0.5 - py) / k);
            let (rx, ry) = (dx * cos - dy * sin, dx * sin + dy * cos);
            let (ax, ay) = (rx / unit + pivot_art.0, ry / unit + pivot_art.1);
            if ax < 0.0 || ay < 0.0 {
                continue;
            }
            let Some(ch) = art.get(ay as usize).and_then(|r| r.chars().nth(ax as usize)) else { continue };
            if let Some(c) = easter::color(ch) {
                s.put(x, y, c);
            }
        }
    }
    // caixa aproximada da peça girada, para empilhar outra por cima
    ArtBox { left: under.left, top: under.top - (rows - 1.0) * unit, unit, first_col: under.first_col }
}

/// Objeto segurado ao lado do corpo, do lado para onde ele anda (planta baixa, frigideira).
/// `dx`: centro da peça a partir do centro do corpo; `lift`: altura da base acima do chão (px da arte).
#[allow(clippy::too_many_arguments)]
fn draw_held<S: Surface>(s: &mut S, sheet: &Sheet, flip: bool, k: f32, origin: (i32, i32), art: &[&str], dx: f32, lift: f32) {
    let (cx, ground) = sheet.chair_anchor();
    let unit = (sheet.fw as f32 / 32.0).max(1.0);
    let width = art[0].chars().count() as f32;
    let cx = if flip { sheet.fw as i32 - 1 - cx } else { cx } as f32;
    let side = if flip { -1.0 } else { 1.0 };
    let left = cx + side * dx * unit - width * unit / 2.0;
    let top = ground as f32 - (lift + art.len() as f32) * unit;
    let to_px = |v: f32| (v * k).round() as i32;
    for (ry, row) in art.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            let Some(c) = crate::easter::color(ch) else { continue };
            let (fx0, fy0) = (left + rx as f32 * unit, top + ry as f32 * unit);
            s.fill_rect(
                origin.0 + to_px(fx0),
                origin.1 + to_px(fy0),
                origin.0 + to_px(fx0 + unit),
                origin.1 + to_px(fy0 + unit),
                c,
            );
        }
    }
}

/// Peça de pixel art sentada no topo da cabeça do quadro atual (ou numa base dada, em px do quadro).
/// Cada pixel da arte vale `fw/32` px do quadro (2 px num quadro de 64), o mesmo "tamanho de pixel" do
/// mascote. Retorna o y (px do quadro) do topo da peça, para empilhar outra por cima.
#[allow(clippy::too_many_arguments)]
fn draw_art<S: Surface>(
    s: &mut S,
    sheet: &Sheet,
    frame: (u32, u32),
    flip: bool,
    k: f32,
    art: &[&str],
    origin: (i32, i32),
    on_top_of: Option<f32>,
    dy: f32,
) -> Option<ArtBox> {
    let (cx, top) = sheet.head_anchor(frame)?;
    let unit = (sheet.fw as f32 / 32.0).max(1.0);
    let width = art.iter().map(|r| r.chars().count()).max().unwrap_or(0) as f32;
    let cx = if flip { sheet.fw as i32 - 1 - cx } else { cx } as f32;
    // base da arte um pouco para dentro da cabeça (o chapéu "abraça" o topo); empilhado: sobre o de baixo
    let base = on_top_of.map_or(top as f32 + unit, |t| t + unit * 1.5);
    let left = cx - width * unit / 2.0;
    let y0 = base - art.len() as f32 * unit + dy;
    let to_px = |v: f32| (v * k).round() as i32;
    for (ry, row) in art.iter().enumerate() {
        for (rx, ch) in row.chars().enumerate() {
            let Some(c) = crate::easter::color(ch) else { continue };
            let (fx0, fy0) = (left + rx as f32 * unit, y0 + ry as f32 * unit);
            s.fill_rect(
                origin.0 + to_px(fx0),
                origin.1 + to_px(fy0),
                origin.0 + to_px(fx0 + unit),
                origin.1 + to_px(fy0 + unit),
                c,
            );
        }
    }
    let first_col = art.first().and_then(|r| r.chars().position(|c| c != '.')).unwrap_or(0);
    Some(ArtBox { left, top: y0, unit, first_col })
}

/// Onde o balão ficou (caixa e origem do texto), para a plataforma escrever o texto.
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
pub struct BubbleLayout {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    /// Fim do rabinho (ponta).
    pub y1: i32,
    pub text_x: i32,
    pub text_y: i32,
}

/// Largura máxima do texto do balão (px), já descontando margens e a lampadinha.
pub fn bubble_max_text_w(win_w: i32, tip: bool, dpi: f32) -> i32 {
    let s = |v: f32| (v * dpi).round() as i32;
    win_w - s(28.0) - if tip { s(14.0) } else { 0 }
}

/// Balão com borda, rabinho apontando para baixo em (`cx`, `bottom`). `text` = tamanho do texto já medido.
pub fn draw_bubble_shape<S: Surface>(
    sf: &mut S,
    tip: bool,
    cx: i32,
    bottom: i32,
    text: (i32, i32),
    dpi: f32,
) -> BubbleLayout {
    let (win_w, _) = sf.size();
    let s = |v: f32| (v * dpi).round() as i32;
    let icon_w = if tip { s(14.0) } else { 0 };
    let (pad_x, pad_y, tail, border) = (s(10.0), s(6.0), s(8.0), s(2.0).max(2));
    let bw = text.0 + icon_w + pad_x * 2;
    let bh = text.1 + pad_y * 2;
    let x0 = (cx - bw / 2).clamp(1, (win_w - bw - 1).max(1));
    let y1 = bottom - tail;
    let y0 = (y1 - bh).max(1);
    let r = s(8.0);

    const FILL: [u8; 4] = [0xFF, 0xF8, 0xF0, 255];
    const EDGE: [u8; 4] = [0x8A, 0x3F, 0x2A, 255];

    let inside = |x: i32, y: i32, x0: i32, y0: i32, x1: i32, y1: i32, r: i32| -> bool {
        if x < x0 || x >= x1 || y < y0 || y >= y1 {
            return false;
        }
        let cx = if x < x0 + r { x0 + r } else if x >= x1 - r { x1 - r - 1 } else { x };
        let cy = if y < y0 + r { y0 + r } else if y >= y1 - r { y1 - r - 1 } else { y };
        let (dx, dy) = (x - cx, y - cy);
        dx * dx + dy * dy <= r * r
    };
    let x1 = x0 + bw;
    for y in y0..y1 {
        for x in x0..x1 {
            if inside(x, y, x0 + border, y0 + border, x1 - border, y1 - border, (r - border).max(1)) {
                sf.put(x, y, FILL);
            } else if inside(x, y, x0, y0, x1, y1, r) {
                sf.put(x, y, EDGE);
            }
        }
    }
    // rabinho
    let tcx = cx.clamp(x0 + r + tail, x1 - r - tail);
    for k in 0..tail + border {
        let half = (tail + border - k) * 3 / 4;
        for x in tcx - half..=tcx + half {
            let edge = x <= tcx - half + border - 1 || x >= tcx + half - border + 1 || k >= tail - 1;
            let y = y1 - border + k;
            if k < border {
                if !edge {
                    sf.put(x, y, FILL);
                }
            } else {
                sf.put(x, y, if edge { EDGE } else { FILL });
            }
        }
    }

    // lampadinha de "dica" em pixel art
    if tip {
        let u = (dpi * 1.5).round().max(1.0) as i32;
        let ix = x0 + pad_x;
        let iy = y0 + (bh - 9 * u) / 2;
        const BULB: [&str; 9] = [
            ".YYY.", "YYYYY", "YYWYY", "YYYYY", ".YYY.", "..Y..", ".GGG.", ".GGG.", "..G..",
        ];
        for (ry, row) in BULB.iter().enumerate() {
            for (rx, ch) in row.chars().enumerate() {
                let c = match ch {
                    'Y' => [0xF5, 0xC2, 0x2B, 255],
                    'W' => [0xFF, 0xFF, 0xFF, 255],
                    'G' => [0x6B, 0x6B, 0x6B, 255],
                    _ => continue,
                };
                let (px, py) = (ix + rx as i32 * u, iy + ry as i32 * u);
                sf.fill_rect(px, py, px + u, py + u, c);
            }
        }
    }

    BubbleLayout { x0, y0, x1, y1: bottom, text_x: x0 + pad_x + icon_w, text_y: y0 + pad_y }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Gera uma folha com todos os chapéus em cada animação para conferir no olho:
    /// `CLAUDEPET_DUMP=/tmp/chapeus.png cargo test --release gerar_previa -- --ignored`
    #[test]
    #[ignore]
    fn gerar_previa_dos_chapeus() {
        let Some(out) = std::env::var_os("CLAUDEPET_DUMP") else { return };
        let sheet = Sheet::load();
        const K: f32 = 2.0;
        let (cw, ch) = ((sheet.fw as f32 * K) as i32 + 8, (sheet.fh as f32 * K) as i32 + 30);
        let anims = ["idle", "walk", "wave", "held", "dizzy", "sleep"];
        let mut sheet_img = Raster::new(cw * hats::ALL.len() as i32, ch * anims.len() as i32);
        for (row, anim) in anims.iter().enumerate() {
            for (col, hat) in hats::ALL.iter().enumerate() {
                let mut cell = Raster::new(cw, ch);
                let frame = sheet.frame_origin(anim, 0.3);
                draw_sprite(&mut cell, &sheet, frame, col % 2 == 1, K, &Look { hat: *hat, ..Look::default() });
                for y in 0..ch {
                    for x in 0..cw {
                        let i = ((y * cw + x) * 4) as usize;
                        let p = [cell.rgba[i], cell.rgba[i + 1], cell.rgba[i + 2], cell.rgba[i + 3]];
                        sheet_img.put(col as i32 * cw + x, row as i32 * ch + y, p);
                    }
                }
            }
        }
        image::RgbaImage::from_raw(sheet_img.w as u32, sheet_img.h as u32, sheet_img.rgba).unwrap().save(out).unwrap();
    }

    /// Prévia da cadeira abrindo (0..1), sentado com cada chapéu e fechando:
    /// `CLAUDEPET_DUMP=/tmp/cadeira.png cargo test gerar_previa_da_cadeira -- --ignored`
    #[test]
    #[ignore]
    fn gerar_previa_da_cadeira() {
        let Some(out) = std::env::var_os("CLAUDEPET_DUMP") else { return };
        let sheet = Sheet::load();
        const K: f32 = 3.0;
        let (cw, ch) = ((sheet.fw as f32 * K) as i32 + 8, (sheet.fh as f32 * K) as i32 + 30);
        let steps = [0.05, 0.2, 0.4, 0.6, 0.8, 1.0];
        let mut img = Raster::new(cw * steps.len() as i32, ch * 2);
        for (col, open) in steps.iter().enumerate() {
            for (row, hat) in [Hat::None, Hat::Coroa].iter().enumerate() {
                let mut cell = Raster::new(cw, ch);
                let frame = sheet.frame_origin("idle", 0.0);
                draw_sprite(&mut cell, &sheet, frame, false, K, &Look { hat: *hat, chair: *open, ..Look::default() });
                for y in 0..ch {
                    for x in 0..cw {
                        let i = ((y * cw + x) * 4) as usize;
                        img.put(col as i32 * cw + x, row as i32 * ch + y, [cell.rgba[i], cell.rgba[i + 1], cell.rgba[i + 2], cell.rgba[i + 3]]);
                    }
                }
            }
        }
        image::RgbaImage::from_raw(img.w as u32, img.h as u32, img.rgba).unwrap().save(out).unwrap();
    }

    /// Todos os chapéus parados (linhas 1–2) e trabalhando, andando (linhas 3–4):
    /// `CLAUDEPET_DUMP=/tmp/todos.png cargo test gerar_previa_de_todos -- --ignored`
    #[test]
    #[ignore]
    fn gerar_previa_de_todos() {
        let Some(out) = std::env::var_os("CLAUDEPET_DUMP") else { return };
        let sheet = Sheet::load();
        const K: f32 = 2.0;
        let (cw, ch) = ((sheet.fw as f32 * K) as i32 + 8, (sheet.fh as f32 * K) as i32 + 30);
        let per_row = 11;
        let mut img = Raster::new(cw * per_row as i32, ch * 4);
        for working in [false, true] {
            for (i, hat) in hats::ALL.iter().enumerate() {
                let mut cell = Raster::new(cw, ch);
                let frame = sheet.frame_origin(if working { "walk" } else { "idle" }, 0.1);
                draw_sprite(&mut cell, &sheet, frame, false, K, &Look { hat: *hat, chair: 0.0, working, ..Look::default() });
                let (col, row) = ((i % per_row) as i32, (i / per_row) as i32 + if working { 2 } else { 0 });
                for y in 0..ch {
                    for x in 0..cw {
                        let j = ((y * cw + x) * 4) as usize;
                        img.put(col * cw + x, row * ch + y, [cell.rgba[j], cell.rgba[j + 1], cell.rgba[j + 2], cell.rgba[j + 3]]);
                    }
                }
            }
        }
        image::RgbaImage::from_raw(img.w as u32, img.h as u32, img.rgba).unwrap().save(out).unwrap();
    }

    /// Cada easter egg parado e andando, com e sem capacete de obra:
    /// `CLAUDEPET_DUMP=/tmp/eggs.png cargo test gerar_previa_dos_eggs -- --ignored`
    #[test]
    #[ignore]
    fn gerar_previa_dos_eggs() {
        let Some(out) = std::env::var_os("CLAUDEPET_DUMP") else { return };
        let sheet = Sheet::load();
        const K: f32 = 3.0;
        let eggs = [Egg::Bob, Egg::Codex, Egg::Grok, Egg::Gemini, Egg::ChatGpt, Egg::Copilot, Egg::Cursor, Egg::Perplexity, Egg::DeepSeek];
        let (cw, ch) = ((sheet.fw as f32 * K) as i32 + 8, (sheet.fh as f32 * K) as i32 + 30);
        let mut img = Raster::new(cw * eggs.len() as i32, ch * 3);
        for (col, egg) in eggs.iter().enumerate() {
            for (row, (anim, working, flip)) in [("idle", false, false), ("walk", true, true), ("idle", true, false)].into_iter().enumerate() {
                let mut cell = Raster::new(cw, ch);
                let frame = sheet.frame_origin(anim, 0.1);
                draw_sprite(&mut cell, &sheet, frame, flip, K, &Look { egg: Some(*egg), working, ..Look::default() });
                for y in 0..ch {
                    for x in 0..cw {
                        let j = ((y * cw + x) * 4) as usize;
                        img.put(col as i32 * cw + x, row as i32 * ch + y, [cell.rgba[j], cell.rgba[j + 1], cell.rgba[j + 2], cell.rgba[j + 3]]);
                    }
                }
            }
        }
        image::RgbaImage::from_raw(img.w as u32, img.h as u32, img.rgba).unwrap().save(out).unwrap();
    }

    /// Imagens da documentação: um PNG por chapéu e por easter egg na pasta indicada
    /// `CLAUDEPET_DOCS=/tmp/img cargo test gerar_imagens_da_documentacao -- --ignored`
    #[test]
    #[ignore]
    fn gerar_imagens_da_documentacao() {
        let Some(dir) = std::env::var_os("CLAUDEPET_DOCS") else { return };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sheet = Sheet::load();
        const K: f32 = 3.0;
        let (cw, ch) = ((sheet.fw as f32 * K) as i32, (sheet.fh as f32 * K) as i32 + 36);
        let save = |name: String, anim: &str, flip: bool, look: Look| {
            let mut cell = Raster::new(cw, ch);
            draw_sprite(&mut cell, &sheet, sheet.frame_origin(anim, 0.1), flip, K, &look);
            image::RgbaImage::from_raw(cw as u32, ch as u32, cell.rgba).unwrap().save(dir.join(name)).unwrap();
        };
        for hat in hats::ALL {
            save(format!("hat_{hat:?}.png").to_lowercase(), "idle", false, Look { hat, ..Look::default() });
        }
        for hat in [Hat::None, Hat::Coroa, Hat::Cartola, Hat::Festa, Hat::Boina] {
            save(format!("work_{hat:?}.png").to_lowercase(), "walk", false, Look { hat, working: true, ..Look::default() });
        }
        for (hat, t) in [(Hat::None, 0.0), (Hat::None, 0.13), (Hat::Coroa, 0.0), (Hat::Festa, 0.13)] {
            let name = format!("cook_{hat:?}_{}.png", (t * 100.0) as i32).to_lowercase();
            save(name, "walk", false, Look { hat, working: true, cooking: true, time: t, ..Look::default() });
        }
        let eggs = [Egg::Bob, Egg::Codex, Egg::Grok, Egg::Gemini, Egg::ChatGpt, Egg::Copilot, Egg::Cursor, Egg::Perplexity, Egg::DeepSeek];
        for egg in eggs {
            let look = Look { egg: Some(egg), ..Look::default() };
            save(format!("egg_{egg:?}_idle.png").to_lowercase(), "idle", false, look);
            save(format!("egg_{egg:?}_work.png").to_lowercase(), "walk", true, Look { working: true, ..look });
            save(format!("egg_{egg:?}_cook.png").to_lowercase(), "walk", true, Look { working: true, cooking: true, ..look });
        }
    }
}
