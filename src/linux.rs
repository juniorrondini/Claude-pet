//! Helpers do Linux (X11/XWayland): conexão X, cursor global, área de trabalho do monitor e captura de tela.
//! Faz o papel de `win.rs` no Windows.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::OnceLock;
use x11rb::connection::Connection;
use x11rb::protocol::randr::ConnectionExt as _;
use x11rb::protocol::xproto::*;
use x11rb::rust_connection::RustConnection;

#[derive(Debug, Clone, Copy)]
pub struct Rect {
    pub left: i32,
    pub top: i32,
    pub right: i32,
    pub bottom: i32,
}

pub struct Conn {
    pub c: RustConnection,
    pub screen: usize,
    pub root: Window,
}

/// Conexão X compartilhada (o RustConnection pode ser usado de várias threads).
pub fn conn() -> Option<&'static Conn> {
    static CONN: OnceLock<Option<Conn>> = OnceLock::new();
    CONN.get_or_init(|| match RustConnection::connect(None) {
        Ok((c, screen)) => {
            let root = c.setup().roots[screen].root;
            Some(Conn { c, screen, root })
        }
        Err(e) => {
            eprintln!("ClaudePet: não consegui conectar ao servidor X (DISPLAY): {e}");
            None
        }
    })
    .as_ref()
}

fn atom(c: &Conn, name: &str) -> Option<Atom> {
    Some(c.c.intern_atom(false, name.as_bytes()).ok()?.reply().ok()?.atom)
}

pub fn cursor_pos() -> (i32, i32) {
    let Some(c) = conn() else { return (0, 0) };
    match c.c.query_pointer(c.root).ok().and_then(|r| r.reply().ok()) {
        Some(p) => (p.root_x as i32, p.root_y as i32),
        None => (0, 0),
    }
}

/// Escala de tela (Xft.dpi / 96), 1.0 se não houver.
pub fn dpi_scale() -> f32 {
    let Some(c) = conn() else { return 1.0 };
    let Some(rm) = c
        .c
        .get_property(false, c.root, AtomEnum::RESOURCE_MANAGER, AtomEnum::STRING, 0, 65536)
        .ok()
        .and_then(|r| r.reply().ok())
    else {
        return 1.0;
    };
    let text = String::from_utf8_lossy(&rm.value);
    text.lines()
        .find_map(|l| l.strip_prefix("Xft.dpi:"))
        .and_then(|v| v.trim().parse::<f32>().ok())
        .map_or(1.0, |d| (d / 96.0).clamp(1.0, 4.0))
}

fn work_area(c: &Conn) -> Option<Rect> {
    let a = atom(c, "_NET_WORKAREA")?;
    let r = c.c.get_property(false, c.root, a, AtomEnum::CARDINAL, 0, 4).ok()?.reply().ok()?;
    let v: Vec<u32> = r.value32()?.collect();
    (v.len() >= 4).then(|| Rect {
        left: v[0] as i32,
        top: v[1] as i32,
        right: (v[0] + v[2]) as i32,
        bottom: (v[1] + v[3]) as i32,
    })
}

/// (retângulo do monitor, área de trabalho sem barras/docks) do monitor que contém o ponto.
pub fn monitor_at(x: i32, y: i32) -> (Rect, Rect) {
    let fallback = Rect { left: 0, top: 0, right: 1920, bottom: 1080 };
    let Some(c) = conn() else { return (fallback, fallback) };
    let mut mon = None;
    if let Some(reply) = c.c.randr_get_monitors(c.root, true).ok().and_then(|r| r.reply().ok()) {
        let rects: Vec<(Rect, bool)> = reply
            .monitors
            .iter()
            .map(|m| {
                (
                    Rect {
                        left: m.x as i32,
                        top: m.y as i32,
                        right: m.x as i32 + m.width as i32,
                        bottom: m.y as i32 + m.height as i32,
                    },
                    m.primary,
                )
            })
            .collect();
        mon = rects
            .iter()
            .find(|(r, _)| x >= r.left && x < r.right && y >= r.top && y < r.bottom)
            .or_else(|| rects.iter().find(|(_, p)| *p))
            .or_else(|| rects.first())
            .map(|(r, _)| *r);
    }
    let mon = mon.unwrap_or_else(|| {
        let s = &c.c.setup().roots[c.screen];
        Rect { left: 0, top: 0, right: s.width_in_pixels as i32, bottom: s.height_in_pixels as i32 }
    });
    let work = match work_area(c) {
        Some(w) => {
            let r = Rect {
                left: w.left.max(mon.left),
                top: w.top.max(mon.top),
                right: w.right.min(mon.right),
                bottom: w.bottom.min(mon.bottom),
            };
            if r.right > r.left && r.bottom > r.top { r } else { mon }
        }
        None => mon,
    };
    (mon, work)
}

// ---------------------------------------------------------------------------
// Janelas do app (chat) e captura

/// Procura uma janela de topo pelo título (_NET_CLIENT_LIST).
fn find_window(title: &str) -> Option<Window> {
    let c = conn()?;
    let list = atom(c, "_NET_CLIENT_LIST")?;
    let name = atom(c, "_NET_WM_NAME")?;
    let utf8 = atom(c, "UTF8_STRING")?;
    let r = c.c.get_property(false, c.root, list, AtomEnum::WINDOW, 0, 4096).ok()?.reply().ok()?;
    for w in r.value32()? {
        let Some(n) = c.c.get_property(false, w, name, utf8, 0, 256).ok().and_then(|r| r.reply().ok()) else {
            continue;
        };
        if n.value == title.as_bytes() {
            return Some(w);
        }
    }
    None
}

/// No Linux não existe "excluir da captura": o app esconde as janelas durante o print (`hidden_for_capture`).
/// Retorna true quando a janela já existe (o chamador para de procurar).
pub fn exclude_window_by_title(title: &str) -> bool {
    find_window(title).is_some()
}

/// Esconde (unmap) as janelas do app, executa `f` e mostra de novo.
pub fn hidden_for_capture<R>(pet: Option<&mut crate::petwin::PetWindow>, chat_title: Option<&str>, f: impl FnOnce() -> R) -> R {
    let chat = chat_title.and_then(find_window);
    if let Some(p) = pet.as_deref() {
        p.set_mapped(false);
    }
    if let (Some(w), Some(c)) = (chat, conn()) {
        let _ = c.c.unmap_window(w);
    }
    if let Some(c) = conn() {
        let _ = c.c.get_input_focus().map(|r| r.reply()); // ida e volta: garante que o servidor processou
    }
    std::thread::sleep(std::time::Duration::from_millis(350));
    let out = f();
    if let (Some(w), Some(c)) = (chat, conn()) {
        let _ = c.c.map_window(w);
        let _ = c.c.flush();
    }
    if let Some(p) = pet {
        p.set_mapped(true);
    }
    out
}

fn is_wayland() -> bool {
    std::env::var_os("WAYLAND_DISPLAY").is_some()
        || std::env::var("XDG_SESSION_TYPE").is_ok_and(|v| v.eq_ignore_ascii_case("wayland"))
}

/// Captura a tela como RGBA. Em sessões Wayland usa o portal do desktop (a captura é da área de
/// trabalho inteira); em X11 lê direto da janela raiz. Ferramentas de linha de comando são o plano B.
pub fn capture_monitor(x: i32, y: i32) -> Result<image::RgbaImage, String> {
    let mut errors: Vec<String> = Vec::new();
    if is_wayland() {
        match portal_screenshot() {
            Ok(img) => return Ok(img),
            Err(e) => errors.push(format!("portal: {e}")),
        }
    } else {
        match x11_capture(x, y) {
            Ok(img) => return Ok(img),
            Err(e) => errors.push(format!("X11: {e}")),
        }
    }
    match cli_capture() {
        Ok(img) => Ok(img),
        Err(e) => {
            errors.push(e);
            Err(errors.join("; "))
        }
    }
}

fn x11_capture(x: i32, y: i32) -> Result<image::RgbaImage, String> {
    let c = conn().ok_or("sem conexão X")?;
    let (mon, _) = monitor_at(x, y);
    let (w, h) = ((mon.right - mon.left) as u16, (mon.bottom - mon.top) as u16);
    let r = c
        .c
        .get_image(ImageFormat::Z_PIXMAP, c.root, mon.left as i16, mon.top as i16, w, h, !0)
        .map_err(|e| e.to_string())?
        .reply()
        .map_err(|e| e.to_string())?;
    let bpp = if r.depth == 24 || r.depth == 32 { 4 } else { return Err(format!("profundidade {} não suportada", r.depth)) };
    let mut buf = r.data;
    if buf.len() < w as usize * h as usize * bpp {
        return Err("imagem incompleta".into());
    }
    for px in buf.chunks_exact_mut(4) {
        px.swap(0, 2); // BGRX -> RGBX
        px[3] = 255;
    }
    image::RgbaImage::from_raw(w as u32, h as u32, buf).ok_or_else(|| "buffer inválido".into())
}

fn portal_screenshot() -> Result<image::RgbaImage, String> {
    use ashpd::desktop::screenshot::Screenshot;
    let response = pollster::block_on(async { Screenshot::request().interactive(false).send().await?.response() })
        .map_err(|e| e.to_string())?;
    let path = PathBuf::from(file_uri_to_path(response.uri().as_str()));
    let img = image::open(&path).map_err(|e| format!("{}: {e}", path.display()))?.to_rgba8();
    // o arquivo foi criado só para nós (o portal salva em ~/Pictures): apaga
    let _ = std::fs::remove_file(&path);
    Ok(img)
}

/// Plano B: ferramentas comuns de captura instaladas no sistema.
fn cli_capture() -> Result<image::RgbaImage, String> {
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = std::env::temp_dir().join(format!("claudepet-{stamp}.png"));
    let tools: [(&str, &[&str]); 5] = [
        ("grim", &["{}"]),
        ("gnome-screenshot", &["-f", "{}"]),
        ("spectacle", &["-b", "-n", "-f", "-o", "{}"]),
        ("scrot", &["-o", "{}"]),
        ("import", &["-window", "root", "{}"]),
    ];
    for (tool, args) in tools {
        let args: Vec<String> = args.iter().map(|a| a.replace("{}", &tmp.to_string_lossy())).collect();
        let ok = Command::new(tool)
            .args(&args)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok && tmp.is_file() {
            let img = image::open(&tmp).map(|i| i.to_rgba8());
            let _ = std::fs::remove_file(&tmp);
            if let Ok(img) = img {
                return Ok(img);
            }
        }
    }
    Err("nenhuma ferramenta de captura funcionou (instale grim, gnome-screenshot, spectacle ou scrot)".into())
}

/// Abre um arquivo no editor/visualizador padrão.
pub fn open_path(path: &Path) {
    let _ = Command::new("xdg-open").arg(path).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
}

/// `file:///home/x/Captura%20de%20tela.png` -> `/home/x/Captura de tela.png`
fn file_uri_to_path(uri: &str) -> String {
    let raw = uri.strip_prefix("file://").unwrap_or(uri).as_bytes();
    let mut out = Vec::with_capacity(raw.len());
    let mut i = 0;
    while i < raw.len() {
        let hex = |b: u8| (b as char).to_digit(16);
        if raw[i] == b'%' && i + 2 < raw.len() && let (Some(h), Some(l)) = (hex(raw[i + 1]), hex(raw[i + 2])) {
            out.push((h * 16 + l) as u8);
            i += 3;
        } else {
            out.push(raw[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decodifica_uri_de_arquivo() {
        assert_eq!(file_uri_to_path("file:///home/a/Captura%20de%20tela%20%C3%A9.png"), "/home/a/Captura de tela é.png");
        assert_eq!(file_uri_to_path("/tmp/x.png"), "/tmp/x.png");
    }
}
