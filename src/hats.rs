//! Chapéus do mascote: pixel art desenhada em código por cima do sprite, ancorada na cabeça de cada quadro.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Hat {
    #[default]
    None,
    Cartola,
    Bone,
    Festa,
    Coroa,
    Natal,
    Bruxo,
    Chef,
    Cauboi,
    Pirata,
    Viking,
    Boina,
    Palha,
    Sombrero,
    Policial,
    Marinheiro,
    Gorro,
    Aureola,
    Chifres,
    Gato,
    Flores,
    Helice,
}

pub const ALL: [Hat; 22] = [
    Hat::None,
    Hat::Cartola,
    Hat::Bone,
    Hat::Festa,
    Hat::Coroa,
    Hat::Natal,
    Hat::Bruxo,
    Hat::Chef,
    Hat::Cauboi,
    Hat::Pirata,
    Hat::Viking,
    Hat::Boina,
    Hat::Palha,
    Hat::Sombrero,
    Hat::Policial,
    Hat::Marinheiro,
    Hat::Gorro,
    Hat::Aureola,
    Hat::Chifres,
    Hat::Gato,
    Hat::Flores,
    Hat::Helice,
];

impl Hat {
    pub fn label(self) -> &'static str {
        match self {
            Hat::None => "Nenhum",
            Hat::Cartola => "Cartola",
            Hat::Bone => "Boné",
            Hat::Festa => "Chapéu de festa",
            Hat::Coroa => "Coroa",
            Hat::Natal => "Gorro de Natal",
            Hat::Bruxo => "Chapéu de bruxo",
            Hat::Chef => "Chef",
            Hat::Cauboi => "Caubói",
            Hat::Pirata => "Pirata",
            Hat::Viking => "Viking",
            Hat::Boina => "Boina",
            Hat::Palha => "Chapéu de palha",
            Hat::Sombrero => "Sombrero",
            Hat::Policial => "Policial",
            Hat::Marinheiro => "Marinheiro",
            Hat::Gorro => "Gorro de lã",
            Hat::Aureola => "Auréola",
            Hat::Chifres => "Chifrinhos",
            Hat::Gato => "Orelhas de gato",
            Hat::Flores => "Coroa de flores",
            Hat::Helice => "Boné de hélice",
        }
    }

    /// Chapéus duros/pontudos: o capacete de obra não senta em cima, fica equilibrado numa quina
    /// do chapéu, inclinado por este ângulo (graus). `None` = senta reto (chapéus macios ou sem chapéu).
    pub fn hard_hat_tilt(self) -> Option<f32> {
        match self {
            Hat::Coroa => Some(20.0),
            Hat::Cartola => Some(11.0),
            Hat::Viking => Some(13.0),
            Hat::Policial => Some(10.0),
            Hat::Festa => Some(16.0),
            Hat::Bruxo => Some(16.0),
            Hat::Chifres => Some(12.0),
            Hat::Gato => Some(12.0),
            _ => None,
        }
    }

    /// Velocidade máxima de queda (fração da gravidade, em px/s por px/s²) para chapéus que seguram a queda.
    /// `None` = cai normalmente.
    pub fn fall_cap(self) -> Option<f32> {
        match self {
            Hat::Helice => Some(0.06), // hélice girando: desce planando devagar
            Hat::Aureola => Some(0.14), // anjinho: cai de leve
            _ => None,
        }
    }

    /// Arte no instante `time` (s). A hélice gira (alterna as pás) enquanto ele está no ar.
    pub fn art_at(self, time: f32, airborne: bool) -> &'static [&'static str] {
        if self == Hat::Helice && airborne && ((time * 18.0) as i32) % 2 == 1 {
            return HELICE_SPIN;
        }
        self.art()
    }

    /// Deslocamento vertical (px da arte) no instante `time`: a auréola flutua.
    pub fn bob(self, time: f32) -> f32 {
        if self == Hat::Aureola { (time * 3.0).sin() * 0.7 } else { 0.0 }
    }

    /// Pixel art (cada caractere = 1 pixel da arte; ver `color`). Linhas de cima para baixo.
    pub fn art(self) -> &'static [&'static str] {
        match self {
            Hat::None => &[],
            Hat::Cartola => &[
                "...LDDDDDDD...",
                "...LDDDDDDD...",
                "...LDDDDDDD...",
                "...LDDDDDDD...",
                "...RRRRRRRR...",
                "...LDDDDDDD...",
                "..DDDDDDDDDD..",
                ".DDDDDDDDDDDD.",
            ],
            Hat::Bone => &[
                "....BBBBBB.....",
                "..BBBBBBBBBB...",
                ".BBBBLLBBBBBB..",
                ".BBBBBBBBBBBBB.",
                "bbbbbbbbbbbbbbb",
                "..........VVVVV",
            ],
            Hat::Festa => &[
                ".....YY.....",
                ".....YY.....",
                "......P.....",
                ".....PPP....",
                ".....PWP....",
                "....PPPPP...",
                "....PWPWP...",
                "...PPPPPPP..",
                "...WPPPPPW..",
                "..PPPPPPPPP.",
                "..bbbbbbbbb.",
            ],
            Hat::Coroa => &[
                "Y....Y....Y",
                "YY...Y...YY",
                "YYY.YYY.YYY",
                "YYYYYYYYYYY",
                "YYRYYBYYRYY",
                "YYYYYYYYYYY",
                "OOOOOOOOOOO",
            ],
            Hat::Natal => &[
                ".........WW.",
                "......RRRRW.",
                "....RRRRRRR.",
                "...RRRRRRRR.",
                "..RRRRRRRRR.",
                "WWWWWWWWWWWW",
                "WWWWWWWWWWWW",
            ],
            Hat::Bruxo => &[
                "......P.....",
                ".....PP.....",
                ".....PPP....",
                ".....PYP....",
                "....PPPPP...",
                "....PPPPPP..",
                "...PPPYPPP..",
                "...PPPPPPPP.",
                "..PPPPPPPPPP",
                "..BBBBBBBBBB",
                "DDDDDDDDDDDDDD",
            ],
            Hat::Chef => &[
                "...WWW.WWW...",
                "..WWWWWWWWW..",
                ".WWWWWWWWWWW.",
                ".WWWWWWWWWWW.",
                "..WWWWWWWWW..",
                "..WgWWWWWgW..",
                "..WWWWWWWWW..",
                "..ggggggggg..",
            ],
            Hat::Cauboi => &[
                "....NNNNNN....",
                "...NNNNNNNN...",
                "...NNNNNNNN...",
                "...nnnnnnnn...",
                "NN..NNNNNN..NN",
                ".NNNNNNNNNNNN.",
                "..NNNNNNNNNN..",
            ],
            Hat::Pirata => &[
                ".....DDDD.....",
                "...DDDDDDDD...",
                "..DDWDDDDWDD..",
                ".DDDWWDDWWDDD.",
                "DDDDDWWWWDDDDD",
                "DDDDDDWWDDDDDD",
                "YDDDDDDDDDDDDY",
            ],
            Hat::Viking => &[
                "W............W",
                "WW..GGGGGG..WW",
                ".W.GGLGGGGG.W.",
                ".WGGGGGGGGGGW.",
                "..GGGGGGGGGG..",
                "..NNNNNNNNNN..",
            ],
            Hat::Boina => &[
                ".....R.......",
                "...RRRRRRR...",
                ".RRRRRRRRRRR.",
                "RRRRRRRRRRRR.",
                ".rrrrrrrrrr..",
            ],
            Hat::Palha => &[
                "....TTTTTT....",
                "...TTTTTTTT...",
                "...RRRRRRRR...",
                "...TTTTTTTT...",
                "TTTTTTTTTTTTTT",
                ".tttttttttttt.",
            ],
            Hat::Sombrero => &[
                ".......Y.......",
                "......AAA......",
                ".....AAAAA.....",
                ".....ARARA.....",
                "....AAAAAAA....",
                "YAAAAAAAAAAAAAY",
                "RtttttttttttttR",
            ],
            Hat::Policial => &[
                "...ZZZZZZZZZZ...",
                "..ZZZZYYZZZZZZ..",
                "..ZZZZYYZZZZZZ..",
                "..ZZZZZZZZZZZZ..",
                "..DDDDDDDDDDDD..",
                "...DDDDDDDDDD...",
            ],
            Hat::Marinheiro => &[
                "..WWWWWWWWWW..",
                ".WWWWWWWWWWWW.",
                ".WZZZZZZZZZZW.",
                "WWWWWWWWWWWWWW",
                "..ZZZZZZZZZZ..",
            ],
            Hat::Gorro => &[
                ".......WW.....",
                "......WWWW....",
                "....KKKKKKK...",
                "...KKKKKKKKK..",
                "..KKKKKKKKKKK.",
                "..KKKKKKKKKKK.",
                "..WWWWWWWWWWW.",
                "..WwWwWwWwWwW.",
            ],
            Hat::Aureola => &[
                "...YYYYYYYY...",
                "..Y........Y..",
                "...YYYYYYYY...",
                "..............",
            ],
            Hat::Chifres => &[
                "R..........R",
                "RR........RR",
                "RR........RR",
                ".RR......RR.",
                "..RR....RR..",
            ],
            Hat::Gato => &[
                "..G........G..",
                ".GGG......GGG.",
                ".GKG......GKG.",
                "GGKGG....GGKGG",
                "GGGGGGGGGGGGGG",
            ],
            Hat::Flores => &[
                ".K..W..K..W.K.",
                "KYK.WYW.KYK.WYW",
                ".K..W..K..W.K.",
                "EEEEEEEEEEEEEE",
            ],
            Hat::Helice => &[
                "..WWWWWWWWWW..",
                "......DD......",
                "..BBBBBBBBBB..",
                ".BBBBBRRBBBBB.",
                "BBBBBBBBBBBBB.",
                "bbbbbbbbbbbbbb",
                "..........VVVV",
            ],
        }
    }
}

/// Paleta da arte (RGBA).
pub fn color(ch: char) -> Option<[u8; 4]> {
    Some(match ch {
        'D' => [0x2B, 0x2B, 0x35, 255], // preto
        'L' => [0x4F, 0x4F, 0x5E, 255], // brilho do preto
        'R' => [0xC4, 0x3B, 0x2E, 255], // vermelho
        'B' => [0x3E, 0x6F, 0xC9, 255], // azul
        'b' => [0x2D, 0x52, 0x9C, 255], // azul escuro
        'V' => [0xE8, 0x5D, 0x3A, 255], // aba do boné
        'Y' => [0xF5, 0xC2, 0x2B, 255], // amarelo
        'O' => [0xC8, 0x8E, 0x14, 255], // dourado escuro
        'P' => [0xB0, 0x5C, 0xD6, 255], // roxo
        'W' => [0xFA, 0xFA, 0xFA, 255], // branco
        'g' => [0xC9, 0xC9, 0xD2, 255], // cinza claro
        'G' => [0x8A, 0x8D, 0x99, 255], // cinza
        'w' => [0xE3, 0xE6, 0xEE, 255], // branco sujo (lã)
        'N' => [0x8B, 0x5A, 0x2B, 255], // marrom
        'n' => [0x63, 0x3E, 0x1E, 255], // marrom escuro
        'T' => [0xE2, 0xC0, 0x7A, 255], // palha
        't' => [0xB8, 0x95, 0x55, 255], // palha escura
        'A' => [0xE0, 0x8A, 0x2E, 255], // laranja
        'r' => [0x8E, 0x2A, 0x22, 255], // vermelho escuro
        'Z' => [0x24, 0x3B, 0x73, 255], // marinho
        'K' => [0xEE, 0x7F, 0xA8, 255], // rosa
        'E' => [0x4C, 0xA5, 0x4B, 255], // verde
        'y' => [0xFF, 0xE0, 0x66, 255], // amarelo claro
        _ => return None,
    })
}

/// Boné de hélice com as pás "de lado" (segundo quadro da rotação).
const HELICE_SPIN: &[&str] = &[
    "....WWWWWW....",
    "......DD......",
    "..BBBBBBBBBB..",
    ".BBBBBRRBBBBB.",
    "BBBBBBBBBBBBB.",
    "bbbbbbbbbbbbbb",
    "..........VVVV",
];

/// Capacete de obra amarelo: vai por cima do chapéu escolhido enquanto o pet "trabalha" (esperando o Claude).
pub const HARD_HAT: &[&str] = &[
    ".....YY.....",
    "...YYYYYY...",
    "..YYyYYYYY..",
    ".YYyYYYYYYY.",
    ".YYYYYYYYYY.",
    "OOOOOOOOOOOO",
];

/// Planta baixa que ele carrega enquanto trabalha (azul com linhas brancas).
pub const BLUEPRINT: &[&str] = &[
    "BBBBBBBBB",
    "BWWWWBWWB",
    "BWBBWBWBB",
    "BWBBWWWWB",
    "BWWWWBBWB",
    "BBBBBBBBB",
];

/// Frigideira pegando fogo (dois quadros de chama), segurada de lado: o cabo fica junto do corpo.
pub const FRYING_PAN: [&[&str]; 2] = [
    &[
        "......R..R..",
        ".....RAR.RA.",
        ".....RAARAAR",
        "......AYAYA.",
        ".....AYYYYYA",
        ".....AAYYYAA",
        "kkkkkGGGGGGG",
        ".....DggGGG.",
    ],
    &[
        ".......R.R..",
        "......RA.RAR",
        ".....RARAARA",
        ".....AYAYAYA",
        "......YYYYY.",
        ".....AAYYYA.",
        "kkkkkGGGGGGG",
        ".....DggGGG.",
    ],
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn toda_arte_usa_so_cores_conhecidas() {
        for art in ALL.iter().map(|h| h.art()).chain([HARD_HAT, BLUEPRINT, FRYING_PAN[0], FRYING_PAN[1]]) {
            for row in art {
                for ch in row.chars() {
                    assert!(ch == '.' || crate::easter::color(ch).is_some(), "caractere '{ch}' sem cor");
                }
            }
        }
    }

    #[test]
    fn so_chapeus_duros_inclinam_o_capacete() {
        assert!(Hat::Coroa.hard_hat_tilt().is_some());
        assert!(Hat::Boina.hard_hat_tilt().is_none() && Hat::None.hard_hat_tilt().is_none());
    }

    #[test]
    fn helice_gira_e_segura_a_queda() {
        assert!(Hat::Helice.fall_cap().unwrap() < Hat::Aureola.fall_cap().unwrap());
        assert_eq!(Hat::Cartola.fall_cap(), None);
        assert_ne!(Hat::Helice.art_at(0.0, true), Hat::Helice.art_at(0.06, true), "pás alternam no ar");
        assert_eq!(Hat::Helice.art_at(0.06, false), Hat::Helice.art(), "parado, não gira");
        assert!(Hat::Aureola.bob(0.5).abs() <= 0.7 && Hat::Cartola.bob(0.5) == 0.0);
    }

    #[test]
    fn serializa_em_minusculas() {
        #[derive(Serialize, Deserialize)]
        struct W {
            hat: Hat,
        }
        let s = toml::to_string(&W { hat: Hat::Cartola }).unwrap();
        assert_eq!(s.trim(), "hat = \"cartola\"");
        assert_eq!(toml::from_str::<W>("hat = \"bruxo\"").unwrap().hat, Hat::Bruxo);
    }
}
