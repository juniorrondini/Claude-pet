//! Configuração em %APPDATA%\ClaudePet\config.toml (Windows) ou ~/.config/ClaudePet/config.toml (Linux),
//! criada com padrões se não existir.

use crate::hats::Hat;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Modelo passado ao `claude --model` ("haiku", "sonnet", "opus" ou nome completo).
    pub model: String,
    /// Intervalo (min, max) em minutos entre os balões "clique em mim para uma dica".
    pub tip_interval_min: [f32; 2],
    /// Velocidade de caminhada em pixels lógicos por segundo.
    pub walk_speed: f32,
    /// Escala do sprite (sprite de 32 px * scale).
    pub scale: f32,
    /// Se o chat já abre com "Enviar print da tela" marcado.
    pub capture_default: bool,
    /// Nome do mascote (aparece no chat e na personalidade do Claude).
    pub pet_name: String,
    /// Chapéu do mascote: none | cartola | bone | festa | coroa | natal | bruxo.
    pub hat: Hat,
    /// Easter eggs: nomes como "Bob", "Codex" ou "Grok" ganham um detalhe no visual.
    pub easter_eggs: bool,
    /// Trabalha (capacete de obra) também quando o Claude Code está ocupado num terminal.
    pub watch_terminal: bool,
    /// Caminho opcional do claude (senão: PATH, depois ~/.local/bin).
    pub claude_path: Option<String>,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            model: "haiku".into(),
            tip_interval_min: [3.0, 8.0],
            walk_speed: 40.0,
            scale: 3.0,
            capture_default: true,
            pet_name: DEFAULT_NAME.into(),
            hat: Hat::None,
            easter_eggs: true,
            watch_terminal: true,
            claude_path: None,
        }
    }
}

/// Windows: %APPDATA%\ClaudePet — Linux: $XDG_CONFIG_HOME/ClaudePet (padrão ~/.config/ClaudePet).
pub const DEFAULT_NAME: &str = "ClaudePet";
pub const MAX_NAME_CHARS: usize = 24;

/// Limpa o nome digitado: sem quebras de linha/controles, espaços aparados, no máximo 24 caracteres.
pub fn clean_name(raw: &str) -> String {
    let s: String = raw.chars().filter(|c| !c.is_control()).collect();
    let s: String = s.trim().chars().take(MAX_NAME_CHARS).collect();
    let s = s.trim().to_string();
    if s.is_empty() { DEFAULT_NAME.into() } else { s }
}

pub fn app_dir() -> PathBuf {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into()));
    #[cfg(not(windows))]
    let base = xdg_dir("XDG_CONFIG_HOME", ".config");
    base.join("ClaudePet")
}

#[cfg(not(windows))]
fn xdg_dir(var: &str, fallback_in_home: &str) -> PathBuf {
    match std::env::var_os(var).filter(|v| !v.is_empty()) {
        Some(v) => PathBuf::from(v),
        None => std::env::var_os("HOME").map_or_else(|| PathBuf::from("."), PathBuf::from).join(fallback_in_home),
    }
}

/// Pasta de trabalho isolada onde o claude.exe roda (sem CLAUDE.md de projeto) e onde ficam os prints.
pub fn work_dir() -> PathBuf {
    #[cfg(windows)]
    let base = PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into()));
    #[cfg(not(windows))]
    let base = xdg_dir("XDG_DATA_HOME", ".local/share");
    base.join("ClaudePet").join("work")
}

pub fn config_path() -> PathBuf {
    app_dir().join("config.toml")
}

impl Config {
    pub fn load() -> Self {
        let path = config_path();
        let mut cfg = match std::fs::read_to_string(&path) {
            Ok(text) => toml::from_str(&text).unwrap_or_else(|e| {
                eprintln!("config.toml inválido ({e}); usando padrões");
                Config::default()
            }),
            Err(_) => {
                let cfg = Config::default();
                cfg.save();
                cfg
            }
        };
        cfg.pet_name = clean_name(&cfg.pet_name);
        cfg
    }

    /// Grava o config.toml (com o cabeçalho de ajuda; comentários escritos à mão são perdidos).
    pub fn save(&self) {
        let _ = std::fs::create_dir_all(app_dir());
        if let Ok(text) = toml::to_string_pretty(self) {
            let header = "# ClaudePet — edite e use \"Recarregar config\" no menu do pet.\n\
                          # model: haiku | sonnet | opus (usa sua assinatura via Claude Code)\n\
                          # pet_name / hat: também dá para mudar em \"Personalizar\" no menu do pet\n\
                          # claude_path = \"C:\\\\caminho\\\\claude.exe\"  (opcional; no Linux: /caminho/para/claude)\n\n";
            let _ = std::fs::write(config_path(), format!("{header}{text}"));
        }
    }

    pub fn tip_interval_secs(&self) -> f64 {
        let [a, b] = self.tip_interval_min;
        let (lo, hi) = if a <= b { (a, b) } else { (b, a) };
        let min = lo.max(0.1) as f64 * 60.0;
        let max = hi.max(0.1) as f64 * 60.0;
        min + fastrand::f64() * (max - min)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limpa_o_nome() {
        assert_eq!(clean_name("  Cranguejo  "), "Cranguejo");
        assert_eq!(clean_name(""), DEFAULT_NAME);
        assert_eq!(clean_name("   \n\t "), DEFAULT_NAME);
        assert_eq!(clean_name("a\nb"), "ab");
        assert_eq!(clean_name(&"x".repeat(100)).chars().count(), MAX_NAME_CHARS);
    }

    #[test]
    fn config_antigo_sem_nome_nem_chapeu_continua_valido() {
        let cfg: Config = toml::from_str("model = \"sonnet\"\nscale = 2.0").unwrap();
        assert_eq!(cfg.pet_name, DEFAULT_NAME);
        assert_eq!(cfg.hat, Hat::None);
        let back: Config = toml::from_str(&toml::to_string_pretty(&Config { hat: Hat::Coroa, ..cfg }).unwrap()).unwrap();
        assert_eq!(back.hat, Hat::Coroa);
    }
}
