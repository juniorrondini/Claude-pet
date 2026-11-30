//! Ponte com o Claude Code CLI (`claude -p`), que usa o login da sua assinatura claude.ai.
//! Nada de API key: as variáveis ANTHROPIC_API_KEY / ANTHROPIC_AUTH_TOKEN são removidas do processo filho.

use std::io::{Read, Write};
#[cfg(windows)]
use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;
const TIMEOUT: Duration = Duration::from_secs(150);

fn persona(name: &str) -> String {
    format!(
        "Você é o {name}, um mascote simpático que mora em cima da barra de tarefas do \
computador do usuário. Responda SEMPRE em português do Brasil, de forma curta, prática e amigável \
(no máximo ~6 frases ou uma listinha curta), em texto simples, sem tabelas nem cabeçalhos markdown. \
Quando receber o caminho de uma captura de tela, use a ferramenta Read para olhar a imagem antes de \
responder e baseie a dica no que está visível. Nunca peça para o usuário colar a imagem. \
Se perguntarem seu nome, diga que é {name}."
    )
}

#[derive(Debug, Clone)]
pub struct Request {
    pub claude_path: PathBuf,
    pub work_dir: PathBuf,
    pub model: String,
    pub prompt: String,
    pub screenshot: Option<PathBuf>,
    /// Nome do mascote (personalizável).
    pub pet_name: String,
    pub session_id: Option<String>,
}

#[derive(Debug, Clone)]
pub struct Reply {
    pub text: String,
    pub session_id: Option<String>,
}

/// Localiza o claude: config → PATH → ~/.local/bin (Linux) ou %USERPROFILE%\.local\bin (Windows).
pub fn find_claude(configured: Option<&str>) -> Option<PathBuf> {
    if let Some(p) = configured {
        let p = PathBuf::from(p);
        if p.is_file() {
            return Some(p);
        }
    }
    if let Ok(path) = std::env::var("PATH") {
        for dir in std::env::split_paths(&path) {
            for name in CLAUDE_NAMES {
                let c = dir.join(name);
                if c.is_file() {
                    return Some(c);
                }
            }
        }
    }
    let home = std::env::var(HOME_VAR).ok()?;
    let home = Path::new(&home);
    [
        home.join(".local").join("bin").join(CLAUDE_NAMES[0]),
        home.join(".claude").join("local").join(CLAUDE_NAMES[0]),
        PathBuf::from("/usr/local/bin").join(CLAUDE_NAMES[0]),
    ]
    .into_iter()
    .find(|c| c.is_file())
}

#[cfg(windows)]
const CLAUDE_NAMES: [&str; 2] = ["claude.exe", "claude.cmd"];
#[cfg(not(windows))]
const CLAUDE_NAMES: [&str; 1] = ["claude"];
#[cfg(windows)]
pub const HOME_VAR: &str = "USERPROFILE";
#[cfg(not(windows))]
pub const HOME_VAR: &str = "HOME";

fn base_command(claude: &Path, work_dir: &Path) -> Command {
    // claude.cmd (instalação via npm) precisa passar pelo cmd.exe.
    let mut cmd = if claude
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("cmd"))
    {
        let mut c = Command::new("cmd");
        c.arg("/C").arg(claude);
        c
    } else {
        Command::new(claude)
    };
    cmd.current_dir(work_dir)
        .env_remove("ANTHROPIC_API_KEY")
        .env_remove("ANTHROPIC_AUTH_TOKEN")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);
    cmd
}

/// Verifica se o CLI está logado com a conta claude.ai (assinatura). Retorna uma mensagem de aviso se não.
pub fn check_auth(claude: &Path, work_dir: &Path) -> Option<String> {
    let out = base_command(claude, work_dir)
        .args(["auth", "status"])
        .output()
        .ok()?;
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).ok()?;
    let logged = v.get("loggedIn").and_then(|x| x.as_bool()).unwrap_or(false);
    let method = v.get("authMethod").and_then(|x| x.as_str()).unwrap_or("");
    if !logged {
        Some("O Claude Code não está logado. Abra um terminal, rode `claude` e entre com sua conta.".into())
    } else if method != "claude.ai" {
        Some(format!(
            "Atenção: o Claude Code está autenticado via \"{method}\", não pela assinatura claude.ai. \
             Rode `claude auth login` e escolha a conta Claude para não gerar custos de API."
        ))
    } else {
        None
    }
}

/// Dispara a requisição numa thread; o resultado chega pelo Receiver.
pub fn ask(req: Request, ctx: eframe::egui::Context) -> Receiver<Result<Reply, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let res = run(&req);
        let _ = tx.send(res);
        ctx.request_repaint();
    });
    rx
}

fn run(req: &Request) -> Result<Reply, String> {
    std::fs::create_dir_all(&req.work_dir).map_err(|e| e.to_string())?;

    let mut prompt = req.prompt.clone();
    if let Some(shot) = &req.screenshot {
        prompt.push_str(&format!(
            "\n\n[Captura de tela atual do usuário: {} — use a ferramenta Read para vê-la antes de responder.]",
            shot.display()
        ));
    }

    let mut cmd = base_command(&req.claude_path, &req.work_dir);
    cmd.stdin(Stdio::piped()).args([
        "-p",
        "--output-format",
        "json",
        "--model",
        &req.model,
        "--tools",
        "Read",
        "--allowedTools",
        "Read",
        "--append-system-prompt",
        &persona(&req.pet_name),
    ]);
    if let Some(id) = &req.session_id {
        cmd.args(["--resume", id]);
    }

    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Não consegui iniciar o Claude Code: {e}"))?;

    // Prompt via stdin (evita problemas de escape/tamanho na linha de comando).
    if let Some(mut stdin) = child.stdin.take() {
        stdin
            .write_all(prompt.as_bytes())
            .map_err(|e| e.to_string())?;
    }

    // Lê stdout/stderr em threads para não travar em pipe cheio.
    let mut so = child.stdout.take().unwrap();
    let mut se = child.stderr.take().unwrap();
    let t_out = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = so.read_to_end(&mut b);
        b
    });
    let t_err = std::thread::spawn(move || {
        let mut b = Vec::new();
        let _ = se.read_to_end(&mut b);
        b
    });

    let start = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if start.elapsed() > TIMEOUT => {
                let _ = child.kill();
                return Err("O Claude demorou demais para responder (timeout).".into());
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100)),
            Err(e) => return Err(e.to_string()),
        }
    }
    let stdout = t_out.join().unwrap_or_default();
    let stderr = t_err.join().unwrap_or_default();

    parse_output(&stdout).map_err(|e| {
        let err = String::from_utf8_lossy(&stderr);
        let err = err.trim();
        if err.is_empty() {
            e
        } else {
            format!("{e}\n{}", err.chars().take(400).collect::<String>())
        }
    })
}

fn parse_output(stdout: &[u8]) -> Result<Reply, String> {
    let text = String::from_utf8_lossy(stdout);
    // O JSON final é a última linha não vazia.
    let line = text
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{'))
        .ok_or_else(|| "Resposta vazia do Claude Code.".to_string())?;
    let v: serde_json::Value =
        serde_json::from_str(line).map_err(|e| format!("JSON inválido do Claude Code: {e}"))?;
    let session_id = v
        .get("session_id")
        .and_then(|x| x.as_str())
        .map(String::from);
    let result = v
        .get("result")
        .and_then(|x| x.as_str())
        .unwrap_or("")
        .trim()
        .to_string();
    if v.get("is_error").and_then(|x| x.as_bool()).unwrap_or(false) {
        return Err(if result.is_empty() {
            "O Claude retornou um erro (talvez o limite da assinatura tenha sido atingido).".into()
        } else {
            result
        });
    }
    Ok(Reply {
        text: if result.is_empty() {
            "(sem resposta)".into()
        } else {
            result
        },
        session_id,
    })
}
