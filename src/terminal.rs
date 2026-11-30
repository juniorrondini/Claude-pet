//! Detecta quando o Claude Code está trabalhando num terminal (fora do chat do pet).
//!
//! O Claude Code grava cada sessão em `~/.claude/projects/<projeto>/<sessão>.jsonl`. Uma sessão está
//! "trabalhando" quando o arquivo foi alterado há pouco e a última mensagem não é uma resposta final do
//! assistente (`stop_reason: end_turn`): ou é um pedido/resultado de ferramenta ainda sem resposta, ou o
//! assistente parou para usar uma ferramenta. Não precisa configurar nada no Claude Code.

use std::collections::HashMap;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime};

static BUSY: AtomicBool = AtomicBool::new(false);

/// Sessão sem escrita há mais que isto é considerada parada (ferramentas longas podem ficar bem quietas).
const STALE: Duration = Duration::from_secs(120);
const POLL: Duration = Duration::from_secs(3);
/// Quanto do final do arquivo ler para achar a última mensagem.
const TAIL_BYTES: u64 = 64 * 1024;

pub fn busy() -> bool {
    BUSY.load(Ordering::Relaxed)
}

/// Inicia a thread que vigia as sessões. `ignore_dir`: pasta de trabalho do próprio pet (o chat já é tratado à parte).
pub fn spawn(ignore_dir: PathBuf) {
    let Some(root) = projects_dir() else { return };
    let ignore = encode_project_dir(&ignore_dir);
    std::thread::spawn(move || {
        let mut cache = Cache::new();
        loop {
            BUSY.store(any_session_busy(&root, &ignore, SystemTime::now(), &mut cache), Ordering::Relaxed);
            std::thread::sleep(POLL);
        }
    });
}

fn projects_dir() -> Option<PathBuf> {
    let base = std::env::var_os("CLAUDE_CONFIG_DIR")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| std::env::var_os(crate::claude::HOME_VAR).map(|h| PathBuf::from(h).join(".claude")))?;
    Some(base.join("projects"))
}

/// O Claude Code nomeia a pasta do projeto trocando tudo que não é letra/número por '-'.
fn encode_project_dir(path: &Path) -> String {
    path.to_string_lossy().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect()
}

/// Resultado da última leitura de cada sessão, válido enquanto o arquivo não mudar (data e tamanho):
/// arquivos parados não são lidos de novo a cada checagem.
type Cache = HashMap<PathBuf, (SystemTime, u64, bool)>;

fn any_session_busy(root: &Path, ignore: &str, now: SystemTime, cache: &mut Cache) -> bool {
    let Ok(projects) = std::fs::read_dir(root) else { return false };
    for project in projects.flatten() {
        if project.file_name().to_string_lossy() == ignore {
            continue;
        }
        let Ok(files) = std::fs::read_dir(project.path()) else { continue };
        for f in files.flatten() {
            let path = f.path();
            if path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            let Ok(meta) = f.metadata() else { continue };
            let Ok(modified) = meta.modified() else { continue };
            if now.duration_since(modified).is_ok_and(|age| age >= STALE) {
                cache.remove(&path);
                continue;
            }
            let unfinished = match cache.get(&path) {
                Some(&(m, len, res)) if m == modified && len == meta.len() => res,
                _ => {
                    let res = read_tail(&path).is_some_and(|t| last_turn_is_unfinished(&t));
                    cache.insert(path.clone(), (modified, meta.len(), res));
                    res
                }
            };
            if unfinished {
                return true;
            }
        }
    }
    false
}

fn read_tail(path: &Path) -> Option<String> {
    let mut f = std::fs::File::open(path).ok()?;
    let len = f.metadata().ok()?.len();
    f.seek(SeekFrom::Start(len.saturating_sub(TAIL_BYTES))).ok()?;
    let mut buf = Vec::new();
    f.read_to_end(&mut buf).ok()?;
    Some(String::from_utf8_lossy(&buf).into_owned())
}

/// Olha a última mensagem de usuário/assistente do trecho final do arquivo.
fn last_turn_is_unfinished(tail: &str) -> bool {
    for line in tail.lines().rev() {
        let Ok(v) = serde_json::from_str::<serde_json::Value>(line) else { continue };
        match v.get("type").and_then(|t| t.as_str()) {
            Some("assistant") => {
                let stop = v.pointer("/message/stop_reason").and_then(|s| s.as_str());
                // sem stop_reason = ainda escrevendo; tool_use = vai rodar ferramenta
                return !matches!(stop, Some("end_turn" | "stop_sequence" | "max_tokens" | "refusal"));
            }
            Some("user") => {
                let text = v.pointer("/message/content").map(|c| c.to_string()).unwrap_or_default();
                return !text.contains("Request interrupted by user");
            }
            _ => continue, // metadados (api-request, summary, ...)
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    const USER: &str = r#"{"type":"user","message":{"role":"user","content":"faz isso"}}"#;
    const TOOL_USE: &str = r#"{"type":"assistant","message":{"role":"assistant","stop_reason":"tool_use","content":[]}}"#;
    const TOOL_RESULT: &str = r#"{"type":"user","message":{"role":"user","content":[{"type":"tool_result"}]}}"#;
    const DONE: &str = r#"{"type":"assistant","message":{"role":"assistant","stop_reason":"end_turn","content":[]}}"#;
    const META: &str = r#"{"type":"api-request"}"#;

    fn tail(lines: &[&str]) -> String {
        lines.join("\n")
    }

    #[test]
    fn terminou_o_turno_esta_parado() {
        assert!(!last_turn_is_unfinished(&tail(&[USER, TOOL_USE, TOOL_RESULT, DONE])));
        assert!(!last_turn_is_unfinished(&tail(&[USER, DONE, META])));
    }

    #[test]
    fn pedido_ou_ferramenta_pendente_esta_trabalhando() {
        assert!(last_turn_is_unfinished(&tail(&[DONE, USER])));
        assert!(last_turn_is_unfinished(&tail(&[USER, TOOL_USE])));
        assert!(last_turn_is_unfinished(&tail(&[USER, TOOL_USE, TOOL_RESULT, META])));
    }

    #[test]
    fn interrompido_pelo_usuario_para() {
        let interrupted = r#"{"type":"user","message":{"role":"user","content":[{"type":"text","text":"[Request interrupted by user]"}]}}"#;
        assert!(!last_turn_is_unfinished(&tail(&[USER, TOOL_USE, interrupted])));
    }

    #[test]
    fn linha_cortada_no_comeco_do_trecho_e_ignorada() {
        assert!(!last_turn_is_unfinished(&tail(&["lhas\":[]}}", DONE])));
        assert!(!last_turn_is_unfinished(""));
    }

    #[test]
    fn nome_da_pasta_do_projeto() {
        assert_eq!(
            encode_project_dir(Path::new("/home/erick/IdeaProjects/pessoais/Claude-pet")),
            "-home-erick-IdeaProjects-pessoais-Claude-pet"
        );
    }

    #[test]
    fn varre_sessoes_recentes_e_ignora_a_pasta_do_pet() {
        let dir = std::env::temp_dir().join(format!("claudepet-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for (proj, lines) in [("-a", [USER, TOOL_USE]), ("-pet", [USER, TOOL_USE]), ("-b", [USER, DONE])] {
            std::fs::create_dir_all(dir.join(proj)).unwrap();
            std::fs::write(dir.join(proj).join("s.jsonl"), tail(&lines)).unwrap();
        }
        let now = SystemTime::now();
        let mut cache = Cache::new();
        assert!(any_session_busy(&dir, "-pet", now, &mut cache));
        assert_eq!(cache.len(), 2, "lê só as sessões recentes (não a da pasta do pet)");
        std::fs::remove_dir_all(dir.join("-a")).unwrap();
        assert!(!any_session_busy(&dir, "-pet", now, &mut cache), "só sobraram a do pet (ignorada) e a finalizada");
        assert!(!any_session_busy(&dir, "-nenhuma", now + STALE * 2, &mut cache), "sessões antigas não contam");
        assert!(!cache.contains_key(&dir.join("-b").join("s.jsonl")), "sessões velhas saem do cache");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
