//! Estado e "física" do mascote. Unidades: pixels físicos da tela; tempo em segundos.

use std::collections::VecDeque;

/// Quanto da velocidade sobra ao bater numa parede, no teto e no chão (quicada).
const WALL_BOUNCE: f32 = 0.45;
const CEILING_BOUNCE: f32 = 0.4;
const FLOOR_BOUNCE: f32 = 0.4;
/// Atrito horizontal ao quicar/deslizar no chão (por segundo).
const FLOOR_FRICTION: f32 = 7.0;
/// Cadeira de praia: tempo para abrir/fechar (s) e quanto tempo ele fica sentado (s, mín..máx).
const CHAIR_OPEN_SECS: f64 = 0.9;
const CHAIR_CLOSE_SECS: f64 = 0.7;
const CHAIR_SIT_SECS: (f64, f64) = (12.0, 30.0);
/// Chance de, ao terminar uma parada, abrir a cadeira em vez de voltar a andar.
const CHAIR_CHANCE: f32 = 0.15;

/// Trabalhando (esperando o Claude): vai e volta até esta distância (em "velocidades" = s de caminhada) do ponto inicial.
const WORK_SPAN_SECS: f32 = 5.0;
const WORK_SPEED_BOOST: f32 = 1.4;

/// Chance de, ao começar a trabalhar (e a cada ~1 min depois), ele "cozinhar" em vez de construir.
const COOK_CHANCE: f32 = 0.15;

/// Duração das animações curtas (s): ~ quadros / fps da folha.
const HOP_SECS: f64 = 0.45;
const LAND_SECS: f64 = 0.3;
const WALL_SECS: f64 = 0.3;
const LOOK_SECS: f64 = 1.2;

/// Janela (s) das amostras do arrasto usadas para medir a velocidade do arremesso.
const THROW_WINDOW: f64 = 0.12;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum State {
    Walk,
    Idle,
    Wave,
    Talk,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Chair {
    /// Sem cadeira.
    None,
    Opening,
    Sitting,
    Closing,
}

pub struct Bubble {
    pub text: String,
    pub until: f64,
    /// Mostra a lampadinha de "dica".
    pub tip: bool,
}

pub struct Pet {
    /// Centro horizontal (px físicos).
    pub x: f32,
    /// Altura acima do chão (px físicos), > 0 quando segurado/caindo.
    pub lift: f32,
    pub chair: Chair,
    hop_until: f64,
    land_until: f64,
    wall_until: f64,
    look_until: f64,
    oneshot_start: f64,
    /// Maior velocidade de queda do arremesso atual (px/s): decide se a aterrissagem agacha.
    impact: f32,
    /// Chance de cozinhar ao trabalhar (0 desliga; vem do config "easter_eggs").
    pub cook_chance: f32,
    cooking: bool,
    cook_reroll_at: f64,
    /// Velocidade máxima de queda (px/s) imposta pelo chapéu (hélice, auréola); `None` = normal.
    pub fall_cap: Option<f32>,
    work_origin: f32,
    work_turn_at: f64,
    work_pause_until: f64,
    was_working: bool,
    chair_since: f64,
    chair_until: f64,
    /// Probabilidade de abrir a cadeira quando uma parada termina (testes forçam 1.0).
    pub chair_chance: f32,
    /// Velocidade vertical (px/s), positiva = caindo.
    vy: f32,
    /// Velocidade horizontal (px/s) depois de ser arremessado.
    vx: f32,
    /// Últimas posições do arrasto: (tempo, x, altura).
    drag_samples: VecDeque<(f64, f32, f32)>,
    /// +1 direita, -1 esquerda.
    pub dir: f32,
    pub state: State,
    state_until: f64,
    pub bubble: Option<Bubble>,
    pub next_tip_at: f64,
    pub dragging: bool,
    pub paused: bool,
    pub thinking: bool,
    /// O Claude Code está trabalhando num terminal (visto por `terminal.rs`).
    pub terminal_busy: bool,
    pub sleeping: bool,
    pub dizzy_until: f64,
    // detecção de "chacoalhar"
    shake_last_x: f32,
    shake_dir: f32,
    shake_travel: f32,
    shake_flips: Vec<f64>,
}

pub const TIP_TEXT: &str = "Clique em mim para uma dica!";

impl Pet {
    pub fn new(x: f32, now: f64, first_tip_in: f64) -> Self {
        Self {
            x,
            lift: 0.0,
            vy: 0.0,
            vx: 0.0,
            chair: Chair::None,
            hop_until: 0.0,
            land_until: 0.0,
            wall_until: 0.0,
            look_until: 0.0,
            oneshot_start: 0.0,
            impact: 0.0,
            cook_chance: COOK_CHANCE,
            cooking: false,
            cook_reroll_at: 0.0,
            fall_cap: None,
            work_origin: x,
            work_turn_at: 0.0,
            work_pause_until: 0.0,
            was_working: false,
            chair_since: 0.0,
            chair_until: 0.0,
            chair_chance: CHAIR_CHANCE,
            drag_samples: VecDeque::new(),
            dir: -1.0,
            state: State::Idle,
            state_until: now + 1.5,
            bubble: None,
            next_tip_at: now + first_tip_in,
            dragging: false,
            paused: false,
            thinking: false,
            terminal_busy: false,
            sleeping: false,
            dizzy_until: 0.0,
            shake_last_x: x,
            shake_dir: 0.0,
            shake_travel: 0.0,
            shake_flips: Vec::new(),
        }
    }

    pub fn is_dizzy(&self, now: f64) -> bool {
        now < self.dizzy_until
    }

    pub fn anim(&self, now: f64) -> &'static str {
        if self.is_dizzy(now) {
            return "dizzy";
        }
        // bateu na parede / pulinho de alegria: animações curtas que tocam do começo ao fim
        if now < self.wall_until {
            return "wall";
        }
        if now < self.hop_until && !self.sleeping && !self.dragging {
            return "hop";
        }
        if self.dragging || self.lift > 0.0 {
            return "held";
        }
        if now < self.land_until && !self.sleeping {
            return "land"; // aterrissou: agacha e levanta
        }
        if self.sleeping {
            return "sleep";
        }
        if self.busy() {
            // trabalhando: anda de um lado para o outro e, às vezes, para para analisar a planta
            return if self.paused || now < self.work_pause_until { "think" } else { "walk" };
        }
        match self.state {
            State::Walk => "walk",
            State::Idle if now < self.look_until => "look", // olha para os lados
            State::Idle => "idle",
            State::Wave => "wave",
            State::Talk => "talk",
        }
    }

    /// Instante a usar na folha de sprites: animações curtas começam no primeiro quadro quando disparam.
    pub fn anim_clock(&self, now: f64) -> f64 {
        match self.anim(now) {
            "hop" | "land" | "wall" => now - self.oneshot_start,
            _ => now,
        }
    }

    /// Pulinho de alegria (clique, acordar, dica).
    pub fn hop(&mut self, now: f64) {
        if !self.sleeping && !self.dragging && now >= self.hop_until {
            self.hop_until = now + HOP_SECS;
            self.oneshot_start = now;
        }
    }

    pub fn set_state(&mut self, s: State, now: f64, dur: f64) {
        self.state = s;
        self.state_until = now + dur;
    }

    pub fn show_bubble(&mut self, text: &str, now: f64, dur: f64, tip: bool) {
        self.bubble = Some(Bubble { text: text.into(), until: now + dur, tip });
        if tip {
            self.hop(now); // chama a atenção com um pulinho
        }
        if !self.sleeping {
            self.set_state(State::Wave, now, dur.min(4.0));
        }
    }

    pub fn sleep(&mut self) {
        self.sleeping = true;
        self.bubble = None;
    }

    pub fn wake(&mut self, now: f64) {
        self.sleeping = false;
        self.hop(now);
        self.set_state(State::Wave, now, 1.5);
    }

    pub fn start_drag(&mut self, now: f64) {
        self.dragging = true;
        self.sleeping = false;
        self.chair = Chair::None; // pegou no colo: a cadeira some
        self.was_working = false; // ao soltar, o vai-e-vem recomeça de onde ele cair
        self.vx = 0.0;
        self.vy = 0.0;
        self.drag_samples.clear();
        self.shake_last_x = self.x;
        self.shake_dir = 0.0;
        self.shake_travel = 0.0;
        self.shake_flips.clear();
        let _ = now;
    }

    /// Chamado a cada movimento durante o arrasto. `min_swing`: px que contam como uma "sacudida".
    /// Retorna true quando acabou de ficar zonzo.
    pub fn drag_to(&mut self, x: f32, lift: f32, now: f64, min_swing: f32) -> bool {
        let dx = x - self.shake_last_x;
        self.x = x;
        self.lift = lift.max(0.0);
        self.drag_samples.push_back((now, x, self.lift));
        while self.drag_samples.front().is_some_and(|s| now - s.0 > THROW_WINDOW) {
            self.drag_samples.pop_front();
        }
        if dx.abs() < 1.0 {
            return false;
        }
        self.shake_last_x = x;
        let dir = dx.signum();
        if dir == self.shake_dir {
            self.shake_travel += dx.abs();
        } else {
            if self.shake_travel >= min_swing {
                self.shake_flips.push(now);
            }
            self.shake_dir = dir;
            self.shake_travel = dx.abs();
        }
        self.shake_flips.retain(|t| now - *t < 1.6);
        if self.shake_flips.len() >= 4 {
            self.shake_flips.clear();
            let was = self.is_dizzy(now);
            self.dizzy_until = now + 5.0;
            return !was;
        }
        false
    }

    /// Solta o pet. A velocidade do arrasto (últimos ~0,12 s) vira o arremesso, limitada a `max_speed` px/s.
    pub fn release(&mut self, now: f64, max_speed: f32) {
        self.dragging = false;
        self.vx = 0.0;
        self.vy = 0.0;
        if let (Some(&(t0, x0, l0)), Some(&(t1, x1, l1))) = (self.drag_samples.front(), self.drag_samples.back()) {
            // só conta se ainda estava se mexendo agora (parou antes de soltar = cai reto)
            if t1 - t0 >= 0.03 && now - t1 < 0.1 {
                let dt = (t1 - t0) as f32;
                let (vx, vup) = ((x1 - x0) / dt, (l1 - l0) / dt);
                let speed = vx.hypot(vup);
                let k = if speed > max_speed { max_speed / speed } else { 1.0 };
                self.vx = vx * k;
                self.vy = -vup * k; // vy positivo = caindo
                if self.vx.abs() > 1.0 {
                    self.dir = self.vx.signum();
                }
            }
        }
        self.drag_samples.clear();
        if self.is_dizzy(now) {
            self.dizzy_until = self.dizzy_until.max(now + 3.5);
        }
    }

    /// `speed`: px físicos/s. `tip_interval`: próximo intervalo sorteado (s). `chat_open` suprime o balão de dica.
    #[allow(clippy::too_many_arguments)]
    pub fn update(
        &mut self,
        dt: f32,
        now: f64,
        (min_x, max_x): (f32, f32),
        speed: f32,
        gravity: f32,
        max_lift: f32,
        chat_open: bool,
        tip_interval: impl FnOnce() -> f64,
    ) {
        // balão
        if let Some(b) = &self.bubble {
            if now > b.until {
                self.bubble = None;
                self.next_tip_at = now + tip_interval();
            }
        } else if now > self.next_tip_at {
            if self.paused || chat_open || self.busy() || self.sleeping || self.dragging {
                self.next_tip_at = now + 20.0;
            } else {
                self.show_bubble(TIP_TEXT, now, 12.0, true);
            }
        }

        if !self.busy() {
            self.was_working = false;
            self.cooking = false;
        }
        if self.dragging {
            return;
        }
        if self.lift > 0.0 || self.vy != 0.0 || self.vx != 0.0 {
            self.fly(dt, now, (min_x, max_x), gravity, max_lift);
            return;
        }
        if self.chair != Chair::None {
            self.update_chair(now, chat_open);
            return;
        }
        if self.busy() && !self.paused && !self.sleeping && !self.is_dizzy(now) {
            self.pace(now, dt, (min_x, max_x), speed);
            return;
        }
        if self.paused || self.sleeping || self.is_dizzy(now) {
            if self.state == State::Walk {
                self.set_state(State::Idle, now, 1.0);
            }
            return;
        }

        match self.state {
            State::Walk => {
                self.x += self.dir * speed * dt;
                if self.x < min_x {
                    self.x = min_x;
                    self.dir = 1.0;
                } else if self.x > max_x {
                    self.x = max_x;
                    self.dir = -1.0;
                }
                if now > self.state_until {
                    self.set_state(State::Idle, now, 2.0 + fastrand::f64() * 4.0);
                }
            }
            State::Idle | State::Wave | State::Talk => {
                if now > self.state_until && self.bubble.is_none() {
                    if !chat_open && fastrand::f32() < self.chair_chance {
                        self.start_chair(now);
                        return;
                    }
                    // às vezes só olha em volta antes de seguir
                    if self.state == State::Idle && now >= self.look_until && fastrand::f32() < 0.3 {
                        self.look_until = now + LOOK_SECS;
                        self.set_state(State::Idle, now, LOOK_SECS + 0.2);
                        return;
                    }
                    if fastrand::f32() < 0.35 {
                        self.dir = -self.dir;
                    }
                    self.set_state(State::Walk, now, 4.0 + fastrand::f64() * 8.0);
                }
            }
        }
        self.x = self.x.clamp(min_x, max_x.max(min_x));
    }
}

impl Pet {
    /// Intervalo até o próximo quadro: rápido ao arrastar/voar, normal ao andar, calmo parado.
    pub fn frame_interval(&self, now: f64) -> std::time::Duration {
        use std::time::Duration;
        let moving = self.state == State::Walk
            || self.chair == Chair::Opening
            || self.chair == Chair::Closing
            || self.is_dizzy(now)
            || (self.busy() && !self.paused && !self.sleeping && now >= self.work_pause_until);
        if self.dragging || self.lift > 0.0 || self.vx != 0.0 || self.vy != 0.0 {
            Duration::from_millis(16)
        } else if now < self.hop_until || now < self.wall_until || now < self.land_until {
            Duration::from_millis(33)
        } else if moving && !self.paused && !self.sleeping {
            Duration::from_millis(24)
        } else {
            Duration::from_millis(80)
        }
    }

    /// Ocupado: esperando o Claude do chat ou trabalhando num terminal.
    fn busy(&self) -> bool {
        self.thinking || self.terminal_busy
    }

    /// Está trabalhando: esperando a resposta do Claude (capacete de obra + planta baixa).
    pub fn is_working(&self) -> bool {
        self.busy() && !self.sleeping
    }

    /// Trabalhando "cozinhando" (chapéu de cozinheiro e frigideira em chamas).
    pub fn is_cooking(&self) -> bool {
        self.is_working() && self.cooking
    }

    /// Vai e volta procurando plantas baixas, parando de vez em quando para analisá-las.
    fn pace(&mut self, now: f64, dt: f32, (min_x, max_x): (f32, f32), speed: f32) {
        if !self.was_working {
            self.was_working = true;
            self.work_origin = self.x;
            self.work_turn_at = now + 1.0 + fastrand::f64() * 2.0;
            self.work_pause_until = 0.0;
            self.cooking = fastrand::f32() < self.cook_chance;
            self.cook_reroll_at = now + 45.0 + fastrand::f64() * 45.0;
            self.set_state(State::Idle, now, 1.0);
        }
        if now >= self.cook_reroll_at {
            // de vez em quando ele muda de ideia: vira cozinheiro ou volta para a obra
            self.cooking = fastrand::f32() < self.cook_chance;
            self.cook_reroll_at = now + 45.0 + fastrand::f64() * 45.0;
        }
        if now < self.work_pause_until {
            return;
        }
        if now >= self.work_turn_at {
            self.work_turn_at = now + 1.5 + fastrand::f64() * 3.0;
            let r = fastrand::f32();
            if r < 0.35 {
                self.work_pause_until = now + 0.8 + fastrand::f64() * 0.9; // analisa a planta
            } else if r < 0.7 {
                self.dir = -self.dir;
            }
        }
        let v = speed * WORK_SPEED_BOOST;
        let span = speed * WORK_SPAN_SECS;
        self.x += self.dir * v * dt;
        if self.x - self.work_origin > span {
            self.dir = -1.0;
        } else if self.work_origin - self.x > span {
            self.dir = 1.0;
        }
        if self.x < min_x {
            self.x = min_x;
            self.dir = 1.0;
        } else if self.x > max_x.max(min_x) {
            self.x = max_x.max(min_x);
            self.dir = -1.0;
        }
    }

    #[cfg(test)]
    pub fn chair_active(&self) -> bool {
        self.chair != Chair::None
    }

    /// Quanto a cadeira está aberta (0 = sem cadeira, 1 = aberta e sentado).
    pub fn chair_openness(&self, now: f64) -> f32 {
        let t = |secs: f64| ((now - self.chair_since) / secs).clamp(0.0, 1.0) as f32;
        match self.chair {
            Chair::None => 0.0,
            Chair::Opening => t(CHAIR_OPEN_SECS).max(0.001),
            Chair::Sitting => 1.0,
            Chair::Closing => (1.0 - t(CHAIR_CLOSE_SECS)).max(0.001),
        }
    }

    fn start_chair(&mut self, now: f64) {
        self.chair = Chair::Opening;
        self.chair_since = now;
        self.set_state(State::Idle, now, 1e9);
    }

    fn begin_closing(&mut self, now: f64) {
        if matches!(self.chair, Chair::Opening | Chair::Sitting) {
            // fechando no meio da abertura: começa já do ponto em que a cadeira está
            let open = self.chair_openness(now) as f64;
            self.chair = Chair::Closing;
            self.chair_since = now - (1.0 - open) * CHAIR_CLOSE_SECS;
        }
    }

    fn update_chair(&mut self, now: f64, chat_open: bool) {
        // volta a ficar com a pose parada depois de acenar/falar
        if self.state != State::Idle && now > self.state_until && self.bubble.is_none() {
            self.set_state(State::Idle, now, 1e9);
        }
        // pensando, zonzo ou conversando: levanta
        if self.busy() || self.is_dizzy(now) || chat_open {
            self.begin_closing(now);
        }
        match self.chair {
            Chair::Opening if now - self.chair_since >= CHAIR_OPEN_SECS => {
                self.chair = Chair::Sitting;
                self.chair_since = now;
                let (lo, hi) = CHAIR_SIT_SECS;
                self.chair_until = now + lo + fastrand::f64() * (hi - lo);
            }
            // dormindo ou pausado: continua sentado até acordar/retomar
            Chair::Sitting if self.sleeping || self.paused => self.chair_until = self.chair_until.max(now + 1.0),
            Chair::Sitting if now >= self.chair_until => self.begin_closing(now),
            Chair::Closing if now - self.chair_since >= CHAIR_CLOSE_SECS => {
                self.chair = Chair::None;
                self.set_state(State::Idle, now, 1.5 + fastrand::f64() * 2.0);
            }
            _ => {}
        }
    }

    /// Voo, quicadas e deslize depois de soltar/arremessar: gravidade, paredes (cantos da tela), teto e chão.
    fn fly(&mut self, dt: f32, now: f64, (min_x, max_x): (f32, f32), gravity: f32, max_lift: f32) {
        let max_x = max_x.max(min_x);
        // horizontal: quica nas paredes
        self.x += self.vx * dt;
        let hit_wall = |v: f32| v.abs() > gravity * 0.15; // batida de verdade (não só encostar)
        if self.x < min_x {
            self.x = min_x;
            if hit_wall(self.vx) {
                self.wall_until = now + WALL_SECS;
                self.oneshot_start = now;
            }
            self.vx = self.vx.abs() * WALL_BOUNCE;
        } else if self.x > max_x {
            self.x = max_x;
            if hit_wall(self.vx) {
                self.wall_until = now + WALL_SECS;
                self.oneshot_start = now;
            }
            self.vx = -self.vx.abs() * WALL_BOUNCE;
        }
        if self.vx.abs() > 1.0 {
            self.dir = self.vx.signum();
        }

        // vertical
        self.vy += gravity * dt;
        if let Some(cap) = self.fall_cap {
            self.vy = self.vy.min(cap); // planando: não passa da velocidade-limite de descida
        }
        self.lift -= self.vy * dt;
        if self.lift > max_lift {
            self.lift = max_lift;
            if self.vy < 0.0 {
                self.vy = -self.vy * CEILING_BOUNCE; // bateu a cabeça no teto
            }
        }
        if self.lift <= 0.0 {
            self.lift = 0.0;
            if self.vy > gravity * 0.08 {
                self.impact = self.impact.max(self.vy);
                self.vy = -self.vy * FLOOR_BOUNCE; // quica
                self.vx *= 0.85;
            } else {
                self.vy = 0.0; // parou de quicar
                if self.impact > gravity * 0.25 {
                    self.land_until = now + LAND_SECS; // pousou de vez: agacha e levanta
                    self.oneshot_start = now;
                }
                self.impact = 0.0;
            }
        }

        // no chão, sem quicar: desliza até parar
        if self.lift == 0.0 && self.vy == 0.0 {
            self.vx *= (1.0 - FLOOR_FRICTION * dt).max(0.0);
            if self.vx.abs() < 12.0 {
                self.vx = 0.0;
                self.set_state(State::Idle, now, 1.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arrasta de um lado para o outro: `swings` idas/voltas de `amp` px, cada uma em `dt_swing` s.
    fn shake(p: &mut Pet, start: f64, swings: usize, amp: f32, dt_swing: f64) -> (bool, f64) {
        let mut t = start;
        let mut became = false;
        for s in 0..swings {
            let dir = if s % 2 == 0 { 1.0 } else { -1.0 };
            for step in 1..=10 {
                t += dt_swing / 10.0;
                let x = 500.0 + dir * amp * step as f32 / 10.0 - if dir < 0.0 { -amp } else { 0.0 };
                became |= p.drag_to(x, 50.0, t, 30.0);
            }
        }
        (became, t)
    }

    #[test]
    fn chacoalhar_rapido_deixa_zonzo() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.start_drag(0.0);
        let (became, t) = shake(&mut p, 0.0, 6, 120.0, 0.15);
        assert!(became);
        assert!(p.is_dizzy(t));
        assert_eq!(p.anim(t), "dizzy");
        p.release(t, 3000.0);
        assert!(p.is_dizzy(t + 3.0), "continua zonzo um tempinho depois de soltar");
        assert!(!p.is_dizzy(t + 6.0), "passa depois de alguns segundos");
    }

    #[test]
    fn arrastar_devagar_nao_deixa_zonzo() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.start_drag(0.0);
        let (became, t) = shake(&mut p, 0.0, 6, 120.0, 1.0); // uma ida/volta por segundo
        assert!(!became);
        assert!(!p.is_dizzy(t));
        assert_eq!(p.anim(t), "held");
    }

    #[test]
    fn mexidinha_pequena_nao_conta() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.start_drag(0.0);
        let (became, _) = shake(&mut p, 0.0, 10, 10.0, 0.1); // tremidinha de 10 px
        assert!(!became);
    }

    #[test]
    fn dormir_e_acordar() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.sleep();
        assert_eq!(p.anim(1.0), "sleep");
        // dormindo não anda nem mostra dica
        let x0 = p.x;
        p.next_tip_at = 0.0;
        for i in 0..100 {
            p.update(0.033, 1.0 + i as f64 * 0.033, (0.0, 2000.0), 100.0, 1000.0, 800.0, false, || 60.0);
        }
        assert_eq!(p.x, x0);
        assert!(p.bubble.is_none());
        p.wake(5.0);
        assert!(!p.sleeping);
        assert_eq!(p.anim(5.1), "hop", "acorda com um pulinho");
        assert_eq!(p.anim(5.0 + HOP_SECS + 0.2), "wave");
    }

    fn step(p: &mut Pet, t: &mut f64, secs: f64, chat_open: bool) {
        let end = *t + secs;
        while *t < end {
            *t += 1.0 / 60.0;
            p.update(1.0 / 60.0, *t, BOUNDS, 40.0, G, 800.0, chat_open, || 999.0);
        }
    }

    #[test]
    fn abre_a_cadeira_senta_e_levanta() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.chair_chance = 1.0;
        let mut t = 2.0; // passa o tempo da primeira parada
        step(&mut p, &mut t, 0.1, false);
        assert_eq!(p.chair, Chair::Opening);
        assert!(p.chair_openness(t) < 0.5);
        step(&mut p, &mut t, 1.2, false);
        assert_eq!(p.chair, Chair::Sitting);
        assert_eq!(p.chair_openness(t), 1.0);
        assert_eq!(p.anim(t), "idle");
        let x = p.x;
        step(&mut p, &mut t, 5.0, false);
        assert_eq!(p.x, x, "sentado não anda");
        step(&mut p, &mut t, 40.0, false);
        // levantou (e, com chance 1.0, pode já ter sentado de novo): passou por Closing e voltou ao None
        p.chair_chance = 0.0;
        step(&mut p, &mut t, 40.0, false);
        assert_eq!(p.chair, Chair::None);
        assert_eq!(p.chair_openness(t), 0.0);
    }

    #[test]
    fn nao_abre_a_cadeira_com_o_chat_aberto() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.chair_chance = 1.0;
        let mut t = 2.0;
        step(&mut p, &mut t, 30.0, true);
        assert_eq!(p.chair, Chair::None);
    }

    #[test]
    fn abrir_o_chat_levanta_da_cadeira() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.chair_chance = 1.0;
        let mut t = 2.0;
        step(&mut p, &mut t, 3.0, false);
        assert_eq!(p.chair, Chair::Sitting);
        p.chair_chance = 0.0;
        step(&mut p, &mut t, 1.0, true);
        assert!(matches!(p.chair, Chair::Closing | Chair::None));
        step(&mut p, &mut t, 1.0, true);
        assert_eq!(p.chair, Chair::None);
    }

    #[test]
    fn pegar_no_colo_desfaz_a_cadeira() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.chair_chance = 1.0;
        let mut t = 2.0;
        step(&mut p, &mut t, 3.0, false);
        assert!(p.chair_active());
        p.start_drag(t);
        assert!(!p.chair_active());
    }

    #[test]
    fn dormindo_continua_na_cadeira() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.chair_chance = 1.0;
        let mut t = 2.0;
        step(&mut p, &mut t, 3.0, false);
        p.chair_chance = 0.0;
        p.sleep();
        step(&mut p, &mut t, 120.0, false);
        assert_eq!(p.chair, Chair::Sitting);
        assert_eq!(p.anim(t), "sleep");
    }

    #[test]
    fn pulinho_ao_acordar_e_ao_mostrar_a_dica() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.sleep();
        p.wake(1.0);
        assert_eq!(p.anim(1.1), "hop");
        assert!(p.anim_clock(1.1) < 0.2, "o pulinho começa do primeiro quadro");
        assert_ne!(p.anim(1.0 + HOP_SECS + 0.1), "hop");
        let mut q = Pet::new(500.0, 0.0, 999.0);
        q.show_bubble("oi", 5.0, 3.0, false);
        assert_ne!(q.anim(5.1), "hop", "só a dica faz o pulinho");
        q.show_bubble(TIP_TEXT, 9.0, 3.0, true);
        assert_eq!(q.anim(9.1), "hop");
    }

    #[test]
    fn aterrissagem_dura_agacha_e_batida_na_parede_amassa() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.lift = 300.0;
        let (mut t, mut landed) = (0.0, false);
        for _ in 0..400 {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
            landed |= p.anim(t) == "land";
        }
        assert!(landed, "queda de 300 px termina agachando");

        let mut w = Pet::new(900.0, 0.0, 999.0);
        let mut t = throw(&mut w, 900.0, 60.0, 1500.0, 0.0);
        let mut bonk = false;
        for _ in 0..120 {
            t += 1.0 / 60.0;
            w.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
            bonk |= w.anim(t) == "wall";
        }
        assert!(bonk, "bater na parede com força dispara a animação");
    }

    #[test]
    fn de_vez_em_quando_olha_em_volta() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        let (mut t, mut looked) = (0.0, false);
        for _ in 0..(60 * 120) {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
            looked |= p.anim(t) == "look";
        }
        assert!(looked, "em 2 minutos ele olha em volta ao menos uma vez");
    }

    #[test]
    fn quadro_rapido_voando_e_calmo_parado() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.sleep();
        let calm = p.frame_interval(1.0);
        p.wake(1.0);
        p.lift = 50.0;
        assert!(p.frame_interval(1.0) < calm);
        p.lift = 0.0;
        p.sleep();
        assert_eq!(p.frame_interval(5.0), calm);
    }

    #[test]
    fn trabalhando_anda_de_um_lado_para_o_outro() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.thinking = true;
        assert!(p.is_working());
        let mut t = 0.0;
        let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
        let (mut walked, mut analyzed, mut turned) = (false, false, false);
        let mut last_dir = p.dir;
        for _ in 0..(60 * 60) {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            match p.anim(t) {
                "walk" => walked = true,
                "think" => analyzed = true,
                other => panic!("anim inesperada: {other}"),
            }
            turned |= p.dir != last_dir;
            last_dir = p.dir;
        }
        assert!(walked && analyzed && turned);
        assert!(min_x >= BOUNDS.0 && max_x <= BOUNDS.1);
        assert!(max_x - min_x > 40.0, "tem que andar de verdade");
        assert!(max_x - min_x <= 2.0 * 40.0 * WORK_SPAN_SECS + 20.0, "vai e volta perto do ponto inicial");
        p.thinking = false;
        assert!(!p.is_working());
    }

    #[test]
    fn as_vezes_cozinha_em_vez_de_construir() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.cook_chance = 1.0;
        p.thinking = true;
        p.update(1.0 / 60.0, 1.0, BOUNDS, 40.0, G, 800.0, false, || 999.0);
        assert!(p.is_cooking());
        p.thinking = false;
        p.update(1.0 / 60.0, 2.0, BOUNDS, 40.0, G, 800.0, false, || 999.0);
        assert!(!p.is_cooking(), "parou de trabalhar: guarda a frigideira");
        p.cook_chance = 0.0;
        p.thinking = true;
        p.update(1.0 / 60.0, 3.0, BOUNDS, 40.0, G, 800.0, false, || 999.0);
        assert!(p.is_working() && !p.is_cooking());
    }

    #[test]
    fn terminal_ocupado_tambem_trabalha() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.terminal_busy = true;
        assert!(p.is_working());
        let x0 = p.x;
        let mut t = 0.0;
        for _ in 0..180 {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
        }
        assert_ne!(p.x, x0);
        assert!(matches!(p.anim(t), "walk" | "think"));
        p.terminal_busy = false;
        assert!(!p.is_working());
    }

    #[test]
    fn helice_desce_devagar_e_pousa_sem_quicar() {
        let drop = |cap: Option<f32>| {
            let mut p = Pet::new(500.0, 0.0, 999.0);
            p.fall_cap = cap;
            p.lift = 400.0;
            let (mut t, mut bounced) = (0.0, false);
            let mut landed_at = None;
            while t < 12.0 {
                t += 1.0 / 60.0;
                p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
                if p.lift == 0.0 && landed_at.is_none() {
                    landed_at = Some(t);
                } else if landed_at.is_some() && p.lift > 0.0 {
                    bounced = true;
                }
            }
            (landed_at.unwrap(), bounced)
        };
        let (normal_t, normal_bounce) = drop(None);
        let (glide_t, glide_bounce) = drop(Some(0.06 * G));
        assert!(normal_bounce, "sem hélice quica");
        assert!(glide_t > normal_t * 4.0, "com hélice leva bem mais tempo ({glide_t} vs {normal_t})");
        assert!(!glide_bounce, "com hélice pousa suave, sem quicar");
    }

    const G: f32 = 2600.0;
    const BOUNDS: (f32, f32) = (50.0, 950.0);

    /// Roda a física `secs` segundos a 60 fps.
    fn simulate(p: &mut Pet, start: f64, secs: f64, max_lift: f32) -> f64 {
        let mut t = start;
        while t < start + secs {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, max_lift, false, || 999.0);
        }
        t
    }

    /// Arrasta em linha reta a `vx` px/s e `vup` px/s (para cima) por 0,3 s e solta.
    fn throw(p: &mut Pet, x0: f32, lift0: f32, vx: f32, vup: f32) -> f64 {
        p.start_drag(0.0);
        let mut t = 0.0;
        while t < 0.3 {
            t += 1.0 / 60.0;
            p.drag_to(x0 + vx * t as f32, lift0 + vup * t as f32, t, 30.0);
        }
        p.release(t, 3000.0);
        t
    }

    #[test]
    fn arremesso_herda_a_velocidade_do_arrasto() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        throw(&mut p, 500.0, 100.0, 900.0, 0.0);
        assert!((p.vx - 900.0).abs() < 60.0, "vx = {}", p.vx);
        assert_eq!(p.dir, 1.0);
    }

    #[test]
    fn arremesso_e_limitado_pela_velocidade_maxima() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.start_drag(0.0);
        p.drag_to(100.0, 0.0, 0.0, 30.0);
        p.drag_to(900.0, 0.0, 0.05, 30.0); // 16000 px/s
        p.release(0.05, 3000.0);
        assert!(p.vx <= 3000.0 + 1.0);
    }

    #[test]
    fn parar_antes_de_soltar_nao_arremessa() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.start_drag(0.0);
        p.drag_to(300.0, 80.0, 0.0, 30.0);
        p.drag_to(600.0, 80.0, 0.05, 30.0);
        p.drag_to(600.0, 80.0, 0.3, 30.0); // ficou parado
        p.release(0.3, 3000.0);
        assert_eq!(p.vx, 0.0);
    }

    #[test]
    fn quica_na_parede_e_volta() {
        let mut p = Pet::new(800.0, 0.0, 999.0);
        let mut t = throw(&mut p, 800.0, 60.0, 1200.0, 0.0);
        let (mut min_x, mut max_x) = (f32::MAX, f32::MIN);
        let mut bounced = false;
        for _ in 0..240 {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            bounced |= p.vx < 0.0;
        }
        assert!(bounced, "deveria voltar depois de bater na parede direita");
        assert!(max_x <= BOUNDS.1 && min_x >= BOUNDS.0, "nunca sai da área de trabalho");
        assert!(p.x < BOUNDS.1 - 20.0, "voltou da parede (x = {})", p.x);
    }

    #[test]
    fn quica_no_chao_e_para() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        p.lift = 300.0;
        let mut t = 0.0;
        let (mut touched, mut rose_again) = (false, false);
        for _ in 0..600 {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 800.0, false, || 999.0);
            if p.lift == 0.0 {
                touched = true;
            } else if touched {
                rose_again = true;
            }
        }
        assert!(touched && rose_again, "tem que quicar ao menos uma vez");
        assert_eq!(p.lift, 0.0, "e no fim fica no chão");
        assert_eq!(p.vy, 0.0);
    }

    #[test]
    fn jogar_para_cima_bate_no_teto() {
        let mut p = Pet::new(500.0, 0.0, 999.0);
        let mut t = throw(&mut p, 500.0, 100.0, 0.0, 2500.0);
        let mut peak: f32 = 0.0;
        for _ in 0..180 {
            t += 1.0 / 60.0;
            p.update(1.0 / 60.0, t, BOUNDS, 40.0, G, 400.0, false, || 999.0);
            peak = peak.max(p.lift);
        }
        assert!(peak <= 400.0 + 0.01, "não passa do teto (pico {peak})");
    }

    #[test]
    fn desliza_no_chao_ate_parar() {
        let mut p = Pet::new(300.0, 0.0, 999.0);
        p.vx = 600.0;
        simulate(&mut p, 0.0, 3.0, 800.0);
        assert_eq!(p.vx, 0.0);
        assert!(p.x > 300.0 && p.x < BOUNDS.1);
    }
}
