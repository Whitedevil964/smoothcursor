use std::collections::VecDeque;

use crate::config::{AppSettings, CursorState};

#[derive(Clone, Copy, Debug)]
pub struct Ripple {
    pub r: f32,
    pub max_r: f32,
    pub life: f32,
    pub is_secondary: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Spark {
    pub ox: f32,
    pub oy: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub is_secondary: bool,
}

#[derive(Clone, Copy, Debug)]
pub struct Ghost {
    pub world_x: f32,
    pub world_y: f32,
    pub angle_deg: f32,
    pub scale: f32,
    pub state: CursorState,
    pub life: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct TrailPoint {
    pub world_x: f32,
    pub world_y: f32,
    pub life: f32,
}

pub struct CursorPhysics {
    pub cur_x: f32,
    pub cur_y: f32,
    pos_vx: f32,
    pos_vy: f32,
    prev_vx: f32,
    prev_vy: f32,
    pub lean_deg: f32,
    lean_vel: f32,
    pub scale: f32,
    scale_vel: f32,
    pub stretch_x: f32,
    pub stretch_y: f32,
    pub float_x: f32,
    pub float_y: f32,
    idle_weight: f32,
    idle_time: f32,
    pub time: f32,
    pub speed: f32,
    pub is_down: bool,
    pub find_pulse: f32,
    pub find_radius: f32,
    pub prev_state: CursorState,
    pub active_state: CursorState,
    pub morph_t: f32,
    shake_last_sign: f32,
    shake_flips: u32,
    shake_timer: f32,
    pub lens_dim: f32,
    pub ripples: Vec<Ripple>,
    pub sparks: Vec<Spark>,
    pub ghosts: VecDeque<Ghost>,
    pub trail: VecDeque<TrailPoint>,
}

impl CursorPhysics {
    pub fn new(start_x: f32, start_y: f32) -> Self {
        Self {
            cur_x: start_x,
            cur_y: start_y,
            pos_vx: 0.0,
            pos_vy: 0.0,
            prev_vx: 0.0,
            prev_vy: 0.0,
            lean_deg: 0.0,
            lean_vel: 0.0,
            scale: 1.15,
            scale_vel: 0.0,
            stretch_x: 1.0,
            stretch_y: 1.0,
            float_x: 0.0,
            float_y: 0.0,
            idle_weight: 0.0,
            idle_time: 0.0,
            time: 0.0,
            speed: 0.0,
            is_down: false,
            find_pulse: 0.0,
            find_radius: 0.0,
            prev_state: CursorState::Arrow,
            active_state: CursorState::Arrow,
            morph_t: 1.0,
            shake_last_sign: 0.0,
            shake_flips: 0,
            shake_timer: 0.0,
            lens_dim: 1.0,
            ripples: Vec::with_capacity(8),
            sparks: Vec::with_capacity(24),
            ghosts: VecDeque::with_capacity(8),
            trail: VecDeque::with_capacity(28),
        }
    }

    pub fn trigger_click(&mut self, is_right: bool, cfg: &AppSettings) {
        self.is_down = true;
        let b = cfg.click_bounce.clamp(0.2, 2.0);
        self.scale_vel -= (if is_right { 4.2 } else { 6.2 }) * b;

        if cfg.ripples || matches!(cfg.particle_style, crate::config::ParticleStyle::Rings) {
            self.ripples.push(Ripple {
                r: 5.0,
                max_r: if is_right { 66.0 } else { 46.0 },
                life: 1.0,
                is_secondary: is_right,
            });
            if is_right || matches!(cfg.particle_style, crate::config::ParticleStyle::Rings) {
                self.ripples.push(Ripple {
                    r: 2.0,
                    max_r: 36.0,
                    life: 1.0,
                    is_secondary: !is_right,
                });
            }
        }

        if cfg.sparks && !matches!(cfg.particle_style, crate::config::ParticleStyle::Rings) {
            let count = if is_right { 12 } else { 8 };
            for i in 0..count {
                let angle = (std::f32::consts::TAU * i as f32) / count as f32 + 0.15;
                let spd = 72.0 + ((i * 23) % 55) as f32;
                self.sparks.push(Spark {
                    ox: 0.0,
                    oy: 0.0,
                    vx: angle.cos() * spd,
                    vy: angle.sin() * spd,
                    life: 1.0,
                    is_secondary: i % 2 == 1,
                });
            }
        }
    }

    pub fn trigger_release(&mut self, cfg: &AppSettings) {
        self.is_down = false;
        self.scale_vel += 3.4 * cfg.click_bounce.clamp(0.2, 2.0);
    }

    pub fn trigger_find(&mut self) {
        self.find_pulse = 1.0;
        self.find_radius = 12.0;
        self.scale_vel += 5.5;
    }

    pub fn update(&mut self, target_x: f32, target_y: f32, state: CursorState, cfg: &AppSettings, dt: f32) {
        let dt = dt.clamp(0.001, 0.033);
        self.time += dt;

        // Track state transitions for pixel-by-pixel morphing (Arrow <-> Resize* <-> IBeam <-> Hand)
        if state != self.active_state {
            self.prev_state = self.active_state;
            self.active_state = state;
            self.morph_t = 0.0;
        }
        if self.morph_t < 1.0 {
            self.morph_t = (self.morph_t + dt * 3.8).min(1.0);
        }

        // ZERO-LATENCY tip tracking: exact sync with Windows hover highlights
        let dx = target_x - self.cur_x;
        let dy = target_y - self.cur_y;
        self.cur_x = target_x;
        self.cur_y = target_y;

        // Strong EMA smoothing scaled by user's Response Speed slider
        let inst_vx = (dx / dt) * 0.016;
        let inst_vy = (dy / dt) * 0.016;
        let smooth_hz = 5.0 + cfg.response_speed.clamp(0.3, 2.0) * 8.0;
        let vel_smooth = 1.0 - (-smooth_hz * dt).exp();
        self.prev_vx = self.pos_vx;
        self.prev_vy = self.pos_vy;
        self.pos_vx += (inst_vx - self.pos_vx) * vel_smooth;
        self.pos_vy += (inst_vy - self.pos_vy) * vel_smooth;

        let vx_frame = self.pos_vx;
        let vy_frame = self.pos_vy;
        self.speed = (vx_frame * vx_frame + vy_frame * vy_frame).sqrt();

        // Mouse linear acceleration (drives real physical pendulum inertia!)
        let acc_x = ((self.pos_vx - self.prev_vx) / dt).clamp(-900.0, 900.0);
        let acc_y = ((self.pos_vy - self.prev_vy) / dt).clamp(-900.0, 900.0);

        // Track continuous idle time for gentle live-wallpaper float
        let is_resting = self.speed < 0.8 && !self.is_down;
        if is_resting {
            self.idle_time += dt;
        } else {
            self.idle_time = 0.0;
        }

        // Smooth blend factor: 0 when moving/clicking (0ms snappy!), eases gently to 1 when resting
        let goal_idle = if cfg.idle_breath && is_resting && self.idle_time > 0.18 {
            1.0
        } else {
            0.0
        };
        let idle_rate = if goal_idle > self.idle_weight { 2.4 } else { 14.0 };
        self.idle_weight += (goal_idle - self.idle_weight) * (1.0 - (-idle_rate * dt).exp());

        // Live-wallpaper-style smooth floating sway while idle (visual offset only — real click tip never drifts!)
        let sway_x = (self.time * 1.15).sin() * 2.2 + (self.time * 0.47).cos() * 1.1;
        let sway_y = (self.time * 0.90).sin() * 3.0 + (self.time * 1.75).cos() * 0.8;
        self.float_x = sway_x * self.idle_weight;
        self.float_y = sway_y * self.idle_weight;
        let idle_sway_deg = (self.time * 0.85).sin() * 3.8 * self.idle_weight;

        if !matches!(state, CursorState::Arrow | CursorState::Hand) {
            self.lean_vel += ((0.0 - self.lean_deg) * 180.0 - self.lean_vel * 26.0) * dt;
            self.lean_deg += self.lean_vel * dt;
        } else if cfg.glider_rotate {
            // TRUE REAL-WORLD PENDULUM PHYSICS (100% free will — zero fake animation timers!)
            // Cursor hangs by its tip: moving accelerates the pivot, real inertia swings the body freely,
            // and gravity (-g * sin(theta)) continuously pulls the center of mass straight down!
            let theta = self.lean_deg.to_radians();
            let omega = self.lean_vel.to_radians();

            let gravity = 28.0_f32 * cfg.glider_gravity.clamp(0.0, 2.0);
            let inertia_k = 0.045_f32 * cfg.glider_momentum.clamp(0.2, 2.0);
            let air_drag = (4.8 - cfg.glider_momentum.clamp(0.2, 2.0) * 1.3).max(1.2);

            // Torque = gravity + inertial pivot coupling - air drag
            let torque_grav = -gravity * theta.sin();
            let torque_inertia = inertia_k * (-acc_x * theta.cos() + acc_y * theta.sin());
            let torque_drag = -air_drag * omega;

            // Gentle live-wallpaper breeze when resting
            let breeze = (self.time * 0.85).sin() * 0.45 * self.idle_weight;

            let alpha_rad = torque_grav + torque_inertia + torque_drag + breeze;
            let new_omega = (omega + alpha_rad * dt).clamp(-18.0, 18.0);
            let mut new_deg = self.lean_deg + new_omega.to_degrees() * dt;
            // Keep angle normalized cleanly in (-180, 180]
            while new_deg > 180.0 { new_deg -= 360.0; }
            while new_deg <= -180.0 { new_deg += 360.0; }

            self.lean_vel = new_omega.to_degrees();
            self.lean_deg = new_deg;
        } else {
            let target_angle = if cfg.lean {
                (vx_frame * 0.72).clamp(-14.0, 14.0) + idle_sway_deg
            } else {
                idle_sway_deg
            };
            self.lean_vel += ((target_angle - self.lean_deg) * 150.0 - self.lean_vel * 26.0) * dt;
            self.lean_deg += self.lean_vel * dt;
        }

        // Subtle, refined squash & stretch based on speed (no frantic stretching)
        let norm = (self.speed / 36.0).min(1.0);
        let t_sx = if cfg.lean && !cfg.glider_rotate && matches!(state, CursorState::Arrow) {
            1.0 + norm * 0.08
        } else {
            1.0
        };
        let t_sy = if cfg.lean && !cfg.glider_rotate && matches!(state, CursorState::Arrow) {
            1.0 - norm * 0.04
        } else {
            1.0
        };
        let k = 1.0 - (-12.0 * dt).exp();
        self.stretch_x += (t_sx - self.stretch_x) * k;
        self.stretch_y += (t_sy - self.stretch_y) * k;

        // Shake-to-Find detector: rapid left-right flick reversals trigger Find My Cursor radar!
        if self.shake_timer > 0.0 {
            self.shake_timer -= dt;
            if self.shake_timer <= 0.0 {
                self.shake_flips = 0;
            }
        }
        if cfg.find_on_shake && vx_frame.abs() > 14.0 {
            let sign = vx_frame.signum();
            if self.shake_last_sign != 0.0 && sign != self.shake_last_sign {
                self.shake_flips += 1;
                self.shake_timer = 0.55;
                if self.shake_flips >= 4 && self.find_pulse <= 0.1 {
                    self.shake_flips = 0;
                    self.trigger_find();
                }
            }
            self.shake_last_sign = sign;
        }

        // Update Find My Cursor radar pulse
        if self.find_pulse > 0.0 {
            self.find_radius += (108.0 - self.find_radius) * (1.0 - (-5.2 * dt).exp());
            self.find_pulse = (self.find_pulse - dt * 1.15).max(0.0);
        }

        // Gentle alive breathing + subtle Magic UI fast-move cushion + Find zoom
        let breath = if cfg.idle_breath {
            1.0 + (self.time * 1.4).sin() * 0.026 * self.idle_weight
        } else {
            1.0
        };
        let find_zoom = 1.0 + self.find_pulse * 0.45;
        let move_scale = if cfg.glider_rotate && self.speed > 3.0 { 0.95 } else { 1.0 };
        let target_scale = cfg.size_scale * if self.is_down { 0.85 } else { move_scale } * breath * find_zoom;
        self.scale_vel += ((target_scale - self.scale) * 280.0 - self.scale_vel * 32.0) * dt;
        self.scale += self.scale_vel * dt;

        // Airplane contrail / ribbon / dots trail (user-customizable length & style!)
        let max_pts = (8.0 + cfg.trail_length.clamp(0.15, 1.0) * 38.0).round() as usize;
        let fade_rate = 5.0 - cfg.trail_length.clamp(0.15, 1.0) * 3.1;
        if cfg.motion_blur && !matches!(cfg.trail_style, crate::config::TrailStyle::Ghosts) && self.speed > 0.6 {
            let push = match self.trail.back() {
                None => true,
                Some(last) => {
                    let tx = self.cur_x - last.world_x;
                    let ty = self.cur_y - last.world_y;
                    (tx * tx + ty * ty) > 3.5
                }
            };
            if push {
                self.trail.push_back(TrailPoint {
                    world_x: self.cur_x,
                    world_y: self.cur_y,
                    life: 1.0,
                });
                while self.trail.len() > max_pts {
                    self.trail.pop_front();
                }
            }
        }
        for tp in self.trail.iter_mut() {
            tp.life -= dt * fade_rate;
        }
        while self.trail.front().is_some_and(|tp| tp.life <= 0.0) {
            self.trail.pop_front();
        }

        // Motion-blur ghost trail
        if cfg.motion_blur && self.speed > 2.6 && matches!(state, CursorState::Arrow | CursorState::Hand) {
            self.ghosts.push_back(Ghost {
                world_x: self.cur_x,
                world_y: self.cur_y,
                angle_deg: self.lean_deg,
                scale: self.scale,
                state,
                life: 0.44,
            });
            if self.ghosts.len() > 7 {
                self.ghosts.pop_front();
            }
        }

        for g in self.ghosts.iter_mut() {
            g.life -= dt * 3.8;
        }
        while self.ghosts.front().is_some_and(|g| g.life <= 0.0) {
            self.ghosts.pop_front();
        }

        // Ripples
        for rp in self.ripples.iter_mut() {
            rp.r += (rp.max_r - rp.r) * (1.0 - (-9.5 * dt).exp());
            rp.life -= dt * 2.4;
        }
        self.ripples.retain(|rp| rp.life > 0.0);

        // Sparks
        let drag = 0.90_f32.powf(dt * 60.0);
        for s in self.sparks.iter_mut() {
            s.ox += s.vx * dt;
            s.oy += s.vy * dt;
            s.vx *= drag;
            s.vy *= drag;
            s.life -= dt * 2.9;
        }
        self.sparks.retain(|s| s.life > 0.0);
    }

    pub fn is_animating(&self) -> bool {
        self.speed > 0.15
            || self.lean_deg.abs() > 0.25
            || self.lean_vel.abs() > 0.4
            || !self.ripples.is_empty()
            || !self.sparks.is_empty()
            || !self.ghosts.is_empty()
            || !self.trail.is_empty()
            || self.find_pulse > 0.01
            || self.morph_t < 0.99
            || matches!(
                self.active_state,
                CursorState::IBeam
                    | CursorState::ResizeH
                    | CursorState::ResizeV
                    | CursorState::ResizeNWSE
                    | CursorState::ResizeNESW
            )
            || self.is_down
    }
}
