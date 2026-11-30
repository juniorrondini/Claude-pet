//! Sprite sheet do mascote (caranguejinho do Claude Code).
//! Carrega assets/pet.png + pet.json (gerados via Codex/gpt-image e importados por
//! tools/import_sprites.py) ou, se não existirem, usa a versão desenhada em código.

use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;

pub const FRAME: u32 = 32;

#[derive(Debug, Clone, Copy, Deserialize)]
pub struct Anim {
    pub row: u32,
    pub frames: u32,
    pub fps: f32,
}

#[derive(Debug, Deserialize)]
struct SheetMeta {
    frame_w: u32,
    frame_h: u32,
    animations: HashMap<String, Anim>,
}

pub struct Sheet {
    pub img: image::RgbaImage,
    pub fw: u32,
    pub fh: u32,
    anims: HashMap<String, Anim>,
    /// Topo da cabeça de cada quadro (linha * colunas + coluna), calculado uma vez ao carregar.
    heads: Vec<Option<(i32, i32)>>,
    /// (centro do corpo, chão) do primeiro quadro de "idle".
    anchor: (i32, i32),
}

impl Sheet {
    /// Ordem: `assets/` ao lado do .exe (para trocar as sprites sem recompilar) →
    /// sprites embutidas no .exe → versão desenhada em código.
    pub fn load() -> Self {
        if let Some(s) = Self::load_assets() {
            return s;
        }
        if let Some(s) = Self::from_bytes(EMBEDDED_PNG, EMBEDDED_JSON) {
            return s;
        }
        let (img, anims) = procedural_sheet();
        Self { img, fw: FRAME, fh: FRAME, anims, heads: Vec::new(), anchor: (FRAME as i32 / 2, FRAME as i32) }.indexed()
    }

    fn load_assets() -> Option<Self> {
        let dir = asset_dir()?;
        let png = std::fs::read(dir.join("pet.png")).ok()?;
        let json = std::fs::read_to_string(dir.join("pet.json")).ok()?;
        Self::from_bytes(&png, &json)
    }

    fn from_bytes(png: &[u8], json: &str) -> Option<Self> {
        let img = image::load_from_memory(png).ok()?.to_rgba8();
        let meta: SheetMeta = serde_json::from_str(json).ok()?;
        if meta.frame_w == 0 || meta.frame_h == 0 || !meta.animations.contains_key("idle") {
            return None;
        }
        let anchor = (meta.frame_w as i32 / 2, meta.frame_h as i32);
        Some(Self { img, fw: meta.frame_w, fh: meta.frame_h, anims: meta.animations, heads: Vec::new(), anchor }.indexed())
    }

    /// Canto superior esquerdo (px) do frame atual da animação (cai para "idle" se não existir).
    pub fn frame_origin(&self, anim: &str, time: f64) -> (u32, u32) {
        let a = self
            .anims
            .get(anim)
            .or_else(|| self.anims.get("idle"))
            .copied()
            .unwrap_or(Anim { row: 0, frames: 1, fps: 1.0 });
        let frame = ((time.max(0.0) * a.fps as f64) as u32) % a.frames.max(1);
        let cols = (self.img.width() / self.fw).max(1);
        let rows = (self.img.height() / self.fh).max(1);
        (frame.min(cols - 1) * self.fw, a.row.min(rows - 1) * self.fh)
    }
}

impl Sheet {
    /// (x do centro do corpo, y do chão) no quadro, medidos no primeiro quadro de "idle".
    /// A cadeira de praia é desenhada em relação a eles.
    pub fn chair_anchor(&self) -> (i32, i32) {
        self.anchor
    }

    /// Calcula as tabelas de âncoras (uma vez, ao carregar) para o desenho não refazer a varredura a cada quadro.
    fn indexed(mut self) -> Self {
        let (cols, rows) = (self.cols(), (self.img.height() / self.fh).max(1));
        self.heads = (0..rows)
            .flat_map(|r| (0..cols).map(move |c| (c, r)))
            .map(|(c, r)| self.compute_head_anchor((c * self.fw, r * self.fh)))
            .collect();
        self.anchor = self.compute_anchor();
        self
    }

    fn cols(&self) -> u32 {
        (self.img.width() / self.fw).max(1)
    }

    fn compute_anchor(&self) -> (i32, i32) {
        let frame = self.frame_origin("idle", 0.0);
        let cx = self.compute_head_anchor(frame).map_or(self.fw as i32 / 2, |(cx, _)| cx);
        let ground = (0..self.fh)
            .rev()
            .find(|&y| (0..self.fw).any(|x| self.img.get_pixel(frame.0 + x, frame.1 + y).0[3] > 200))
            .map_or(self.fh as i32 - 1, |y| y as i32 + 1);
        (cx, ground)
    }

    /// Caixas (x0, y0, x1, y1, em px do quadro, sem espelhar) dos olhos esquerdo e direito: os pixels escuros
    /// logo abaixo do topo da cabeça. Serve para encaixar óculos.
    pub fn eye_boxes(&self, frame: (u32, u32)) -> Option<[(i32, i32, i32, i32); 2]> {
        let (cx, top) = self.head_anchor(frame)?;
        let mut boxes: [Option<(i32, i32, i32, i32)>; 2] = [None, None];
        let y_end = (top + (self.fh as i32) / 3).min(self.fh as i32);
        for y in top..y_end {
            for x in (cx - 18).max(0)..(cx + 18).min(self.fw as i32) {
                let p = self.img.get_pixel(frame.0 + x as u32, frame.1 + y as u32).0;
                if p[3] > 200 && p[0] < 80 && p[1] < 80 && p[2] < 80 {
                    let b = &mut boxes[usize::from(x >= cx)];
                    *b = Some(match *b {
                        None => (x, y, x, y),
                        Some((x0, y0, x1, y1)) => (x0.min(x), y0.min(y), x1.max(x), y1.max(y)),
                    });
                }
            }
        }
        Some([boxes[0]?, boxes[1]?])
    }

    /// Topo da cabeça no quadro: (x do centro, y da primeira linha do corpo), em px do quadro, sem espelhar.
    /// Ignora estrelinhas, "Z", pontinhos e a garra levantada olhando só para o laranja do corpo.
    pub fn head_anchor(&self, frame: (u32, u32)) -> Option<(i32, i32)> {
        let idx = (frame.1 / self.fh) * self.cols() + frame.0 / self.fw;
        match self.heads.get(idx as usize) {
            Some(h) => *h,
            None => self.compute_head_anchor(frame),
        }
    }

    fn compute_head_anchor(&self, frame: (u32, u32)) -> Option<(i32, i32)> {
        let is_body = |x: u32, y: u32| {
            let p = self.img.get_pixel(frame.0 + x, frame.1 + y).0;
            p[3] > 200 && p[0] > 150 && p[0] as i32 > p[1] as i32 + 45 && p[2] < 125
        };
        for y in 0..self.fh {
            let xs: Vec<u32> = (0..self.fw).filter(|&x| is_body(x, y)).collect();
            if xs.len() < (self.fw as usize) / 6 {
                continue;
            }
            // usa duas linhas abaixo (a primeira pode ter o brilho irregular) para achar a largura do corpo
            let y2 = (y + 2).min(self.fh - 1);
            let xs2: Vec<u32> = (0..self.fw).filter(|&x| is_body(x, y2)).collect();
            let (a, b) = (*xs.first()?, *xs.last()?);
            let (a2, b2) = (*xs2.first().unwrap_or(&a), *xs2.last().unwrap_or(&b));
            // a garra costuma estar fora do corpo: usa o vão mais estreito entre as duas linhas
            let (lo, hi) = if b - a <= b2 - a2 { (a, b) } else { (a2, b2) };
            return Some((((lo + hi) / 2) as i32, y as i32));
        }
        None
    }
}

/// Sprites geradas (gpt-image via Codex) embutidas no executável.
const EMBEDDED_PNG: &[u8] = include_bytes!("../assets/pet.png");
const EMBEDDED_JSON: &str = include_str!("../assets/pet.json");

fn asset_dir() -> Option<PathBuf> {
    let dir = std::env::current_exe().ok()?.parent()?.join("assets");
    dir.join("pet.png").is_file().then_some(dir)
}

/// Ícone 32x32 (frame 0 do idle) para a bandeja e janelas.
pub fn icon_rgba() -> (Vec<u8>, u32, u32) {
    let mut c = Canvas::new();
    draw_pet(&mut c, Pose::default());
    (c.px.into_iter().flatten().collect(), FRAME, FRAME)
}

// ---------------------------------------------------------------------------
// Versão desenhada em código: o caranguejinho laranja do Claude Code
// (corpo retangular, olhos pretos verticais, garrinhas dos lados e 4 perninhas).

type Rgba = [u8; 4];
const BODY: Rgba = [0xD9, 0x77, 0x57, 255];
const LIGHT: Rgba = [0xE8, 0x93, 0x76, 255];
const SHADE: Rgba = [0xB8, 0x5F, 0x44, 255];
const EYE: Rgba = [0x1A, 0x1A, 0x1A, 255];
const WHITE: Rgba = [0xF4, 0xF4, 0xF4, 255];
const GREY: Rgba = [0x55, 0x55, 0x55, 255];
const STAR: Rgba = [0xFF, 0xD5, 0x4A, 255];
const STAR_OUT: Rgba = [0x9A, 0x6B, 0x10, 255];

struct Canvas {
    px: Vec<Rgba>,
}

impl Canvas {
    fn new() -> Self {
        Self { px: vec![[0, 0, 0, 0]; (FRAME * FRAME) as usize] }
    }
    fn set(&mut self, x: i32, y: i32, c: Rgba) {
        if (0..FRAME as i32).contains(&x) && (0..FRAME as i32).contains(&y) {
            self.px[(y * FRAME as i32 + x) as usize] = c;
        }
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: Rgba) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, c);
            }
        }
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
enum Eyes {
    #[default]
    Open,
    Blink,
    Happy,  // ^ ^
    Wide,   // assustado (segurado no ar)
    Spiral, // zonzo
    Sleep,  // fechados
}

#[derive(Default, Clone, Copy)]
struct Pose {
    bob: i32,          // deslocamento vertical do corpo (-1 = pulinho)
    legs: [i32; 4],    // quanto cada perna está levantada (0 = no chão)
    dangle: [i32; 4],  // perna pendurada (comprimento extra, segurado no ar)
    eyes: Eyes,
    claw_l: i32,       // garra esquerda levantada (px)
    claw_r: i32,       // garra direita levantada (px)
    wave: Option<i32>, // garra direita bem alta acenando (inclinação)
    dots: u8,          // "..." pensando
    stars: Option<u8>, // estrelinhas girando (fase 0..5)
    zs: Option<u8>,    // "Z z z" dormindo (fase 0..3)
    sway: i32,         // deslocamento horizontal do corpo (zonzo)
}

/// Layout (32x32): corpo x 7..24, y 12..24; pernas até a linha 29; linhas 30-31 vazias.
fn draw_pet(c: &mut Canvas, p: Pose) {
    let sleeping = p.eyes == Eyes::Sleep;
    let d = p.bob;
    let sx = p.sway;
    let (top, height) = if sleeping { (17 + d, 11 - d) } else { (12 + d, 13) };
    let bottom = top + height; // primeira linha abaixo do corpo

    // pernas (4, finas), desenhadas antes do corpo
    for (i, x) in [8, 12, 18, 22].into_iter().enumerate() {
        let x = x + sx;
        if sleeping {
            c.rect(x, bottom, 2, 30 - bottom, SHADE); // dobradas
        } else {
            let len = 30 - bottom - p.legs[i] + p.dangle[i];
            c.rect(x, bottom, 2, len.max(1), SHADE);
        }
    }
    // corpo com brilho em cima e sombra embaixo
    c.rect(7 + sx, top, 18, height, BODY);
    c.rect(8 + sx, top, 16, 1, LIGHT);
    c.rect(7 + sx, bottom - 1, 18, 1, SHADE);

    // olhos
    let (e1, e2) = (11 + sx, 19 + sx);
    let ey = top + 3;
    match p.eyes {
        Eyes::Open => {
            c.rect(e1, ey, 2, 4, EYE);
            c.rect(e2, ey, 2, 4, EYE);
        }
        Eyes::Wide => {
            for e in [e1, e2] {
                c.rect(e - 1, ey - 1, 4, 5, EYE);
                c.set(e, ey, WHITE);
            }
        }
        Eyes::Blink => {
            c.rect(e1, ey + 2, 2, 1, EYE);
            c.rect(e2, ey + 2, 2, 1, EYE);
        }
        Eyes::Happy => {
            for e in [e1, e2] {
                c.rect(e, ey + 1, 2, 1, EYE);
                c.set(e - 1, ey + 2, EYE);
                c.set(e + 2, ey + 2, EYE);
            }
        }
        Eyes::Sleep => {
            for e in [e1, e2] {
                c.rect(e - 1, ey + 1, 4, 1, EYE);
            }
        }
        Eyes::Spiral => {
            // "@" 4x4: anel com pontinho no meio
            for e in [e1 - 1, e2 - 1] {
                c.rect(e, ey, 4, 1, EYE);
                c.rect(e, ey + 3, 4, 1, EYE);
                c.rect(e, ey, 1, 4, EYE);
                c.rect(e + 3, ey, 1, 3, EYE);
                c.set(e + 2, ey + 2, EYE);
            }
        }
    }

    // garras laterais
    let cy = top + 5;
    c.rect(3 + sx, cy - p.claw_l, 4, 3, BODY);
    c.rect(3 + sx, cy - p.claw_l + 2, 4, 1, SHADE);
    match p.wave {
        Some(t) => {
            c.rect(25 + sx, cy - 2, 2, 3, BODY);
            c.rect(26 + t + sx, top - 3, 3, 7, BODY);
            c.rect(26 + t + sx, top - 3, 3, 1, LIGHT);
        }
        None => {
            c.rect(25 + sx, cy - p.claw_r, 4, 3, BODY);
            c.rect(25 + sx, cy - p.claw_r + 2, 4, 1, SHADE);
        }
    }

    // pensando: bolinhas acima da cabeça
    for i in 0..p.dots as i32 {
        let x = 20 + i * 4;
        let y = 7 - i * 2;
        c.rect(x - 1, y - 1, 3, 3, GREY);
        c.set(x, y, WHITE);
    }

    // zonzo: 3 estrelinhas girando numa elipse acima da cabeça
    if let Some(phase) = p.stars {
        for k in 0..3 {
            let ang = (phase as f32 / 6.0 + k as f32 / 3.0) * std::f32::consts::TAU;
            let x = 16 + (ang.cos() * 9.0).round() as i32 + sx;
            let y = top - 5 + (ang.sin() * 2.5).round() as i32;
            c.set(x, y - 1, STAR_OUT);
            c.set(x, y + 1, STAR_OUT);
            c.set(x - 1, y, STAR_OUT);
            c.set(x + 1, y, STAR_OUT);
            c.set(x, y, STAR);
        }
    }

    // dormindo: "Z z z" aparecendo e subindo
    if let Some(phase) = p.zs {
        let letters: [(i32, i32, i32); 3] = [(18, 11, 4), (22, 5, 5), (26, 0, 5)];
        for (i, (x, y, s)) in letters.into_iter().enumerate() {
            if (i as u8) > phase {
                continue;
            }
            draw_z(c, x, y, s);
        }
    }
}

fn draw_z(c: &mut Canvas, x: i32, y: i32, s: i32) {
    // sombra cinza deslocada (+1,+1) para aparecer em fundo claro, letra branca por cima
    for (ox, oy, col) in [(1, 1, GREY), (0, 0, WHITE)] {
        for k in 0..s {
            c.set(x + k + ox, y + oy, col);
            c.set(x + k + ox, y + s - 1 + oy, col);
            c.set(x + s - 1 - k + ox, y + k + oy, col);
        }
    }
}

/// Ordem das linhas da sprite sheet: (nome, quadros, fps).
pub const ANIM_ORDER: [(&str, u32, f32); 8] = [
    ("walk", 6, 10.0),
    ("idle", 4, 2.0),
    ("talk", 4, 6.0),
    ("think", 4, 2.5),
    ("wave", 4, 6.0),
    ("held", 4, 8.0),
    ("dizzy", 6, 8.0),
    ("sleep", 4, 1.2),
];

fn poses(name: &str) -> Vec<Pose> {
    let d = Pose::default();
    match name {
        "walk" => [
            (0, [2, 0, 2, 0]),
            (-1, [1, 0, 1, 0]),
            (0, [0, 0, 0, 0]),
            (0, [0, 2, 0, 2]),
            (-1, [0, 1, 0, 1]),
            (0, [0, 0, 0, 0]),
        ]
        .iter()
        .map(|&(bob, legs)| Pose { bob, legs, ..d })
        .collect(),
        "idle" => vec![d, Pose { claw_l: 1, claw_r: 1, ..d }, d, Pose { eyes: Eyes::Blink, ..d }],
        "talk" => [(2, 0), (0, 2), (2, 0), (0, 0)]
            .iter()
            .map(|&(l, r)| Pose { claw_l: l, claw_r: r, eyes: Eyes::Happy, ..d })
            .collect(),
        "think" => (0..4u8)
            .map(|i| Pose {
                dots: i,
                claw_r: 3,
                eyes: if i == 3 { Eyes::Blink } else { Eyes::Open },
                ..d
            })
            .collect(),
        "wave" => [0, 1, 0, 1]
            .iter()
            .map(|&t| Pose { wave: Some(t), eyes: Eyes::Happy, bob: -(t % 2), ..d })
            .collect(),
        "held" => (0..4i32)
            .map(|i| {
                let a = i % 2;
                Pose {
                    dangle: [a, 1 - a, a, 1 - a],
                    eyes: Eyes::Wide,
                    claw_l: 4 + a,
                    claw_r: 5 - a,
                    ..d
                }
            })
            .collect(),
        "dizzy" => (0..6u8)
            .map(|i| Pose {
                stars: Some(i),
                eyes: Eyes::Spiral,
                sway: [0, 1, 1, 0, -1, -1][i as usize],
                ..d
            })
            .collect(),
        "sleep" => (0..4u8)
            .map(|i| Pose { eyes: Eyes::Sleep, zs: Some(i), bob: (i % 2) as i32, ..d })
            .collect(),
        _ => vec![d],
    }
}

fn procedural_sheet() -> (image::RgbaImage, HashMap<String, Anim>) {
    let cols = ANIM_ORDER.iter().map(|a| a.1).max().unwrap_or(1);
    let mut img = image::RgbaImage::new(cols * FRAME, ANIM_ORDER.len() as u32 * FRAME);
    let mut anims = HashMap::new();
    for (row, (name, _, fps)) in ANIM_ORDER.iter().enumerate() {
        let ps = poses(name);
        anims.insert(name.to_string(), Anim { row: row as u32, frames: ps.len() as u32, fps: *fps });
        for (col, pose) in ps.iter().enumerate() {
            let mut c = Canvas::new();
            draw_pet(&mut c, *pose);
            for (i, px) in c.px.iter().enumerate() {
                let (x, y) = (i as u32 % FRAME, i as u32 / FRAME);
                img.put_pixel(col as u32 * FRAME + x, row as u32 * FRAME + y, image::Rgba(*px));
            }
        }
    }
    (img, anims)
}

/// Exporta o sprite desenhado em código (referência para o gpt-image / Codex).
pub fn export_procedural(path: &std::path::Path) -> image::ImageResult<()> {
    procedural_sheet().0.save(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn acha_o_topo_da_cabeca_em_todas_as_animacoes() {
        let sheet = Sheet::load();
        for anim in ["idle", "walk", "talk", "think", "wave", "held", "dizzy", "sleep"] {
            for t in [0.0, 0.2, 0.4, 0.6] {
                let (cx, top) = sheet.head_anchor(sheet.frame_origin(anim, t)).expect(anim);
                let w = sheet.fw as i32;
                assert!((w / 4..w * 3 / 4).contains(&cx), "{anim}: centro {cx} fora do corpo");
                assert!(top > 0 && top < sheet.fh as i32 * 3 / 4, "{anim}: topo {top}");
            }
        }
    }
}
