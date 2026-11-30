//! Easter eggs de nomes: se o nome do pet lembra uma IA conhecida, ele ganha um detalhe discreto.
//!
//! Princípios de desenho: um detalhe só por nome, no tamanho de pixel do próprio mascote, como um
//! crachá no peito (ou óculos, no caso do Copilot). Nada de copiar logo: só a cor e o gesto de cada
//! marca, para parecer um acessório e não um adesivo. Referências: o mascote do IBM Bob é um robozinho
//! com capacete de obra azul e código no peito; o Grok usa um círculo preto cortado por uma barra;
//! as demais seguem a cor de marca mais reconhecível.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Egg {
    Bob,
    Codex,
    Grok,
    Gemini,
    ChatGpt,
    Copilot,
    Cursor,
    Perplexity,
    DeepSeek,
}

/// (apelidos como palavras já normalizadas, easter egg)
const ALIASES: &[(&[&str], Egg)] = &[
    (&["bob", "ibmbob"], Egg::Bob),
    (&["codex"], Egg::Codex),
    (&["grok"], Egg::Grok),
    (&["gemini"], Egg::Gemini),
    (&["chatgpt", "gpt", "gpt4", "gpt5", "openai"], Egg::ChatGpt),
    (&["copilot"], Egg::Copilot),
    (&["cursor"], Egg::Cursor),
    (&["perplexity"], Egg::Perplexity),
    (&["deepseek"], Egg::DeepSeek),
];

/// Minúsculas e sem acentos; só letras e números.
fn normalize_word(w: &str) -> String {
    w.chars()
        .flat_map(|c| c.to_lowercase())
        .map(|c| match c {
            'á' | 'à' | 'â' | 'ã' | 'ä' => 'a',
            'é' | 'è' | 'ê' | 'ë' => 'e',
            'í' | 'ì' | 'î' | 'ï' => 'i',
            'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o',
            'ú' | 'ù' | 'û' | 'ü' => 'u',
            'ç' => 'c',
            c => c,
        })
        .filter(|c| c.is_alphanumeric())
        .collect()
}

/// Procura um easter egg no nome: "Bob", "IBM Bob", "meu grok", "Gemini 2" funcionam; "Bobby" e "ClaudePet" não.
pub fn detect(name: &str) -> Option<Egg> {
    let words: Vec<String> = name.split(|c: char| !c.is_alphanumeric()).map(normalize_word).filter(|w| !w.is_empty()).collect();
    // "chat gpt" / "ibm bob" escritos separados
    let joined = words.join("");
    ALIASES
        .iter()
        .find(|(aliases, _)| aliases.iter().any(|a| words.iter().any(|w| w == a) || joined == *a))
        .map(|(_, egg)| *egg)
}

impl Egg {
    /// Crachá no peito (null = nenhum). Cada caractere é um pixel da arte; ver `color`.
    pub fn badge(self) -> Option<&'static [&'static str]> {
        Some(match self {
            // código no peito, em azul IBM
            // placa de código no peito (centralizada), como o robô do IBM Bob
            Egg::Bob => &[".IIIIIII.", "IIWIIWWII", "IWIIWIIWI", "IIWWIIWII", ".IIIIIII."],
            // prompt de terminal
            Egg::Codex => &[".kkkkk.", "kWkkkkk", "kkWkkkk", "kWkWWWk", ".kkkkk."],
            // círculo preto cortado por uma barra
            Egg::Grok => &[".kkkkk.", "kkkkkWk", "kkkkWWk", "kkkWWkk", "kkWWkkk", ".kkkkk."],
            // estrelinha de quatro pontas azul-roxa
            Egg::Gemini => &[".DDDDD.", "DDDBDDD", "DBBPBBD", "DDDPDDD", ".DDDDD."],
            // nó hexagonal verde
            Egg::ChatGpt => &[".eeeee.", "eeWWWee", "eWeeeWe", "eeWWWee", ".eeeee."],
            Egg::Copilot => return None, // usa óculos
            Egg::Cursor => &[".DDDDD.", "DDWWWDD", "DWWgWWD", "DDWWWDD", ".DDDDD."],
            Egg::Perplexity => &[".qqqqq.", "qqWqWqq", "qqqWqqq", "qqWqWqq", ".qqqqq."],
            Egg::DeepSeek => return None, // vira uma baleia inteira
        })
    }

    /// Crachá centralizado no peito (como placa/tela) em vez de preso no canto.
    pub fn badge_centered(self) -> bool {
        self == Egg::Bob
    }

    /// O Bob é o mascote do IBM Bob fundido ao caranguejo: capacete azul sempre na cabeça e pés azuis.
    pub fn robot(self) -> bool {
        self == Egg::Bob
    }

    /// Altura (px da arte) da base do crachá acima do chão.
    pub fn badge_lift(self) -> f32 {
        match self {
            Egg::Grok => 4.5,
            Egg::Bob => 5.0,
            _ => 5.5,
        }
    }

    /// O DeepSeek vira uma baleia: corpo azul, barriga clara, rabo e perninhas curtas.
    pub fn whale(self) -> bool {
        self == Egg::DeepSeek
    }

    pub fn goggles(self) -> bool {
        self == Egg::Copilot
    }

    /// Peça que substitui o capacete de obra amarelo quando ele está trabalhando.
    pub fn work_hat(self) -> Option<&'static [&'static str]> {
        match self {
            Egg::Bob => Some(HARD_HAT_BLUE),    // o IBM Bob usa capacete azul
            Egg::Codex => Some(HARD_HAT_BLACK), // capacete preto
            Egg::Grok => Some(GROK_LOGO),       // o capacete vira a logo do Grok
            _ => None,
        }
    }

    pub fn greeting(self) -> Option<&'static str> {
        match self {
            Egg::Bob => Some("Pronto para construir alguma coisa?"),
            _ => None,
        }
    }
}

/// Capacete de obra azul do Bob (mesma forma do amarelo).
pub const HARD_HAT_BLUE: &[&str] = &[
    ".....II.....",
    "...IIIIII...",
    "..IIiIIIII..",
    ".IIiIIIIIII.",
    ".IIIIIIIIII.",
    "bbbbbbbbbbbb",
];

/// Capacete de obra preto do Codex.
pub const HARD_HAT_BLACK: &[&str] = &[
    ".....kk.....",
    "...kkkkkk...",
    "..kkGkkkkk..",
    ".kkGkkkkkkk.",
    ".kkkkkkkkkk.",
    "DDDDDDDDDDDD",
];

/// Logo do Grok usada como chapéu: disco preto cortado por uma barra.
pub const GROK_LOGO: &[&str] = &[
    "..kkkkk..",
    ".kkkkkWk.",
    "kkkkkWWkk",
    "kkkkWWkkk",
    "kkkWWkkkk",
    "kkWWkkkkk",
    "kkWkkkkkk",
    ".kkkkkkk.",
    "..kkkkk..",
];

/// Rabo da baleia (DeepSeek), do lado de trás do corpo.
pub const WHALE_TAIL: &[&str] = &["dd...dd", "ddd.ddd", ".ddddd.", "..bbb..", "...b..."];

/// Cores extras (as comuns vêm de `hats::color`).
pub fn color(ch: char) -> Option<[u8; 4]> {
    Some(match ch {
        'I' => [0x0F, 0x62, 0xFE, 255], // azul IBM
        'i' => [0x45, 0x89, 0xFF, 255], // azul IBM claro
        'k' => [0x14, 0x15, 0x18, 255], // preto
        'e' => [0x10, 0xA3, 0x7F, 255], // verde
        'q' => [0x20, 0x80, 0x8D, 255], // azul-petróleo
        'd' => [0x4D, 0x6B, 0xFE, 255], // azul
        _ => return crate::hats::color(ch),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: [Egg; 9] = [
        Egg::Bob,
        Egg::Codex,
        Egg::Grok,
        Egg::Gemini,
        Egg::ChatGpt,
        Egg::Copilot,
        Egg::Cursor,
        Egg::Perplexity,
        Egg::DeepSeek,
    ];

    #[test]
    fn reconhece_os_nomes() {
        assert_eq!(detect("Bob"), Some(Egg::Bob));
        assert_eq!(detect("  bob "), Some(Egg::Bob));
        assert_eq!(detect("IBM Bob"), Some(Egg::Bob));
        assert_eq!(detect("GROK"), Some(Egg::Grok));
        assert_eq!(detect("meu codex"), Some(Egg::Codex));
        assert_eq!(detect("Gemini 2"), Some(Egg::Gemini));
        assert_eq!(detect("Chat GPT"), Some(Egg::ChatGpt));
        assert_eq!(detect("chatGPT"), Some(Egg::ChatGpt));
        assert_eq!(detect("Copilot"), Some(Egg::Copilot));
        assert_eq!(detect("Deep-Seek"), Some(Egg::DeepSeek));
    }

    #[test]
    fn nao_confunde_nomes_parecidos() {
        assert_eq!(detect("Bobby"), None);
        assert_eq!(detect("Bobo"), None);
        assert_eq!(detect("ClaudePet"), None, "o nome padrão não dispara nada");
        assert_eq!(detect("Groko"), None);
        assert_eq!(detect(""), None);
    }

    #[test]
    fn capacetes_dos_eggs_tem_cores_validas() {
        for art in [HARD_HAT_BLUE, HARD_HAT_BLACK, GROK_LOGO, WHALE_TAIL] {
            assert!(art.iter().flat_map(|r| r.chars()).all(|c| c == '.' || color(c).is_some()));
        }
        for (a, b) in HARD_HAT_BLUE.iter().zip(crate::hats::HARD_HAT) {
            assert_eq!(a.chars().count(), b.chars().count());
        }
        assert!(Egg::Bob.work_hat().is_some() && Egg::Codex.work_hat().is_some() && Egg::Grok.work_hat().is_some());
        assert!(Egg::Gemini.work_hat().is_none());
    }

    #[test]
    fn bob_e_o_robo_do_ibm_fundido_ao_caranguejo() {
        assert!(Egg::Bob.robot() && Egg::Bob.badge_centered());
        assert!(!Egg::Codex.robot());
    }

    #[test]
    fn claude_nao_muda_nada() {
        assert_eq!(detect("Claude"), None);
    }

    #[test]
    fn crachas_tem_formato_e_cores_validos() {
        for egg in ALL {
            let Some(badge) = egg.badge() else {
                assert!(egg.goggles() || egg.whale());
                continue;
            };
            let w = badge[0].chars().count();
            assert!(badge.iter().all(|r| r.chars().count() == w), "{egg:?}: linhas de larguras diferentes");
            assert!(badge.len() <= 6, "{egg:?}: não cabe no peito");
            for ch in badge.iter().flat_map(|r| r.chars()) {
                assert!(ch == '.' || color(ch).is_some(), "{egg:?}: '{ch}' sem cor");
            }
        }
    }
}
