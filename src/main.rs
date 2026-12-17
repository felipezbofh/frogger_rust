use frogger_rust::audio_macos::AudioOutput;
use frogger_rust::controller::ControllerManager;
use frogger_rust::game::{FroggerGame, GameInputs, HEIGHT, WIDTH};
use macroquad::prelude::*;

fn window_conf() -> Conf {
    Conf {
        window_title: "FROGGER — Native Rust Edition".to_string(),
        window_width: 896,
        window_height: 864,
        high_dpi: true,
        window_resizable: true,
        ..Default::default()
    }
}

#[macroquad::main(window_conf)]
async fn main() {
    let mut game = FroggerGame::new(true);
    let mut controllers = ControllerManager::new();
    let audio_out = AudioOutput::new();

    let mut screen_img = Image::gen_image_color(WIDTH as u16, HEIGHT as u16, BLACK);
    screen_img.bytes.copy_from_slice(&game.framebuffer);
    let screen_tex = Texture2D::from_image(&screen_img);
    screen_tex.set_filter(FilterMode::Nearest);

    let mut paused = false;
    let mut scanlines = true;
    let mut show_legend = true;
    let mut show_panel = false;
    let mut status_msg = String::new();
    let mut status_timer: u32 = 0;

    let mut accumulator = 0.0_f64;
    let mut last_time = get_time();
    let fixed_dt = 1.0 / 60.0;

    // Startup latch so holding Enter/Start on terminal launch never skips Attract screen.
    let mut startup_frames: u32 = 0;
    let mut start_armed = false;
    let mut prev_pad_start1 = false;
    let mut prev_pad_start2 = false;
    let mut pending_start1 = false;
    let mut pending_start2 = false;

    loop {
        let now = get_time();
        let frame_dt = (now - last_time).min(0.1);
        last_time = now;

        if is_key_pressed(KeyCode::Escape) {
            break;
        }
        if is_key_pressed(KeyCode::P) {
            paused = !paused;
        }
        if is_key_pressed(KeyCode::M) {
            let m = game.audio.toggle_mute();
            status_msg = if m { "AUDIO MUTED".into() } else { "AUDIO ON".into() };
            status_timer = 90;
        }
        if is_key_pressed(KeyCode::V) {
            scanlines = !scanlines;
            status_msg = if scanlines { "CRT SCANLINES ON".into() } else { "CRT SCANLINES OFF".into() };
            status_timer = 90;
        }
        if is_key_pressed(KeyCode::H) {
            show_legend = !show_legend;
        }
        if is_key_pressed(KeyCode::Tab) || is_key_pressed(KeyCode::E) {
            show_panel = !show_panel;
        }
        if is_key_pressed(KeyCode::F3) {
            let fp = game.toggle_free_play();
            status_msg = if fp { "FREE PLAY MODE".into() } else { "COIN-OP MODE".into() };
            status_timer = 110;
        }
        if is_key_pressed(KeyCode::F5) {
            controllers.selected_profile = controllers.selected_profile.next();
            status_msg = format!("PAD PROFILE: {}", controllers.selected_profile.label().to_uppercase());
            status_timer = 110;
        }
        if is_key_pressed(KeyCode::R) {
            let fp = game.free_play;
            game = FroggerGame::new(fp);
            status_msg = "MACHINE RESET".into();
            status_timer = 90;
        }

        let (pad_inputs, pad_ui) = controllers.poll();
        if pad_ui.toggle_panel {
            show_panel = !show_panel;
        }
        if pad_ui.toggle_scanlines {
            scanlines = !scanlines;
            status_msg = if scanlines { "CRT SCANLINES ON".into() } else { "CRT SCANLINES OFF".into() };
            status_timer = 90;
        }
        if pad_ui.cycle_profile {
            controllers.selected_profile = controllers.selected_profile.next();
            status_msg = format!("PAD PROFILE: {}", controllers.selected_profile.label().to_uppercase());
            status_timer = 110;
        }

        let key_up = is_key_down(KeyCode::Up) || is_key_down(KeyCode::W);
        let key_down = is_key_down(KeyCode::Down) || is_key_down(KeyCode::S);
        let key_left = is_key_down(KeyCode::Left) || is_key_down(KeyCode::A);
        let key_right = is_key_down(KeyCode::Right) || is_key_down(KeyCode::D);
        let key_act = is_key_down(KeyCode::Space)
            || is_key_down(KeyCode::Z)
            || is_key_down(KeyCode::LeftControl)
            || is_key_down(KeyCode::RightControl);
        let key_coin = is_key_down(KeyCode::Key5) || is_key_down(KeyCode::C);
        let raw_start1 = is_key_down(KeyCode::Key1) || is_key_down(KeyCode::Enter) || pad_inputs.start1;
        let raw_start2 = is_key_down(KeyCode::Key2) || pad_inputs.start2;

        startup_frames = startup_frames.saturating_add(1);
        if !start_armed {
            if startup_frames > 15 && !raw_start1 && !raw_start2 {
                start_armed = true;
            }
            prev_pad_start1 = pad_inputs.start1;
            prev_pad_start2 = pad_inputs.start2;
        } else {
            if is_key_pressed(KeyCode::Key1)
                || is_key_pressed(KeyCode::Enter)
                || (pad_inputs.start1 && !prev_pad_start1)
            {
                pending_start1 = true;
            }
            if is_key_pressed(KeyCode::Key2) || (pad_inputs.start2 && !prev_pad_start2) {
                pending_start2 = true;
            }
            prev_pad_start1 = pad_inputs.start1;
            prev_pad_start2 = pad_inputs.start2;
        }

        let step_once = paused && is_key_pressed(KeyCode::Period);
        if !paused {
            accumulator += frame_dt;
        } else if step_once {
            accumulator = fixed_dt;
        }

        while accumulator >= fixed_dt {
            let s1 = start_armed && pending_start1;
            let s2 = start_armed && pending_start2;
            pending_start1 = false;
            pending_start2 = false;

            let inputs = GameInputs {
                up: key_up || pad_inputs.up,
                down: key_down || pad_inputs.down,
                left: key_left || pad_inputs.left,
                right: key_right || pad_inputs.right,
                action: key_act || pad_inputs.action,
                p2_up: pad_inputs.p2_up || key_up,
                p2_down: pad_inputs.p2_down || key_down,
                p2_left: pad_inputs.p2_left || key_left,
                p2_right: pad_inputs.p2_right || key_right,
                p2_action: pad_inputs.p2_action || key_act,
                coin1: key_coin || pad_inputs.coin1,
                coin2: pad_inputs.coin2,
                start1: s1,
                start2: s2,
            };

            game.step_frame(inputs);
            audio_out.push_samples(&game.last_audio_samples);
            accumulator -= fixed_dt;
        }

        screen_img.bytes.copy_from_slice(&game.framebuffer);
        screen_tex.update(&screen_img);

        clear_background(Color::from_rgba(8, 10, 14, 255));

        let sw = screen_width();
        let sh = screen_height();
        let legend_h = if show_legend { 28.0 } else { 0.0 };
        let avail_h = (sh - legend_h).max(100.0);
        let aspect = WIDTH as f32 / HEIGHT as f32;
        let (draw_w, draw_h) = if sw / avail_h > aspect {
            (avail_h * aspect, avail_h)
        } else {
            (sw, sw / aspect)
        };
        let ox = (sw - draw_w) * 0.5;
        let oy = (avail_h - draw_h) * 0.5;

        draw_texture_ex(
            &screen_tex,
            ox,
            oy,
            WHITE,
            DrawTextureParams {
                dest_size: Some(vec2(draw_w, draw_h)),
                ..Default::default()
            },
        );

        if scanlines {
            let line_col = Color::from_rgba(0, 0, 0, 58);
            let step = (draw_h / HEIGHT as f32).max(2.0);
            let mut y = oy;
            while y < oy + draw_h {
                draw_line(ox, y, ox + draw_w, y, 1.0, line_col);
                y += step * 2.0;
            }
        }

        if show_legend {
            draw_rectangle(0.0, sh - legend_h, sw, legend_h, Color::from_rgba(14, 16, 22, 240));
            let legend = "[Arrows/WASD] Hop  [1/Enter] 1P  [2] 2P  [5/C] Coin  [F3] FreePlay  [F5] Pad  [Tab] Status  [V] CRT  [M] Mute  [P] Pause";
            draw_text(legend, 12.0, sh - 9.0, 14.0, Color::from_rgba(200, 212, 226, 255));
        }

        if show_panel {
            let pw = 370.0;
            let ph = 245.0;
            let px = (sw - pw) * 0.5;
            let py = 26.0;
            draw_rectangle(px, py, pw, ph, Color::from_rgba(10, 14, 24, 235));
            draw_rectangle_lines(px, py, pw, ph, 2.0, Color::from_rgba(64, 220, 120, 255));
            let active = game.active();
            let lines = [
                "FROGGER — MACHINE & CONTROLLER STATUS".to_string(),
                format!("Mode: {:?}   Round: {}   Lives: {}", game.state, active.round, active.lives),
                format!("1P Score: {}   2P Score: {}   High: {}", game.players[0].score, game.players[1].score, game.high_score),
                format!("Play Mode: {}   Credits: {}", if game.free_play { "FREE PLAY" } else { "COIN-OP" }, game.credits),
                format!("Active Pad Profile: {}", controllers.active_profile_label()),
                format!("Connected Pads: {}", controllers.controllers.len()),
                controllers.controllers.first().map(|c| format!("P1: {} [{}]", c.name, c.backend)).unwrap_or_else(|| "P1: None detected".into()),
                controllers.active_controls_summary().to_string(),
                "[Tab/E] Close  [F3] Toggle FreePlay  [F5] Profile  [P] Pause".to_string(),
            ];
            for (i, line) in lines.iter().enumerate() {
                draw_text(line, px + 14.0, py + 26.0 + (i as f32) * 23.0, 15.0, WHITE);
            }
        }

        if paused {
            draw_rectangle(sw * 0.5 - 70.0, 18.0, 140.0, 28.0, Color::from_rgba(0, 0, 0, 210));
            draw_text("PAUSED (P / .)", sw * 0.5 - 55.0, 37.0, 17.0, YELLOW);
        }

        if status_timer > 0 {
            status_timer -= 1;
            draw_rectangle(sw * 0.5 - 110.0, 52.0, 220.0, 26.0, Color::from_rgba(0, 0, 0, 210));
            draw_text(&status_msg, sw * 0.5 - 95.0, 70.0, 16.0, Color::from_rgba(120, 240, 180, 255));
        }

        next_frame().await;
    }
}
