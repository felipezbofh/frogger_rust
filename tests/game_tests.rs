use frogger_rust::assets::{MASTER_PALETTE, TILES_8X8};
use frogger_rust::audio::{FroggerAudio, SAMPLES_PER_FRAME};
use frogger_rust::controller::{detect_controller_kind, map_snapshot_with_kind, DetectedKind, GamepadSnapshot};
use frogger_rust::game::{BayOccupant, FroggerGame, GameInputs, GameState, BAY_XS, START_Y};

#[test]
fn embedded_rom_assets_present() {
    assert_eq!(MASTER_PALETTE.len(), 32);
    assert_eq!(TILES_8X8.len(), 256);
    // Frog, car, and log tiles must contain pixel data
    assert!(TILES_8X8[0x70].iter().any(|&p| p != 0));
    assert!(TILES_8X8[0x50].iter().any(|&p| p != 0));
    assert!(TILES_8X8[0xd4].iter().any(|&p| p != 0));
}

#[test]
fn starts_in_free_play_attract_and_requires_start_press() {
    let mut game = FroggerGame::new(true);
    assert!(game.free_play);
    assert_eq!(game.state, GameState::Attract);

    // Non-blank attract framebuffer
    assert!(game.framebuffer.chunks_exact(4).any(|px| px[0] > 0 || px[1] > 0 || px[2] > 0));

    game.step_frame(GameInputs {
        start1: true,
        ..Default::default()
    });
    assert_eq!(game.state, GameState::Ready);

    for _ in 0..105 {
        game.step_frame(GameInputs::default());
    }
    assert_eq!(game.state, GameState::Playing);
}

#[test]
fn coin_op_mode_requires_credit_and_f3_toggles() {
    let mut game = FroggerGame::new(true);
    assert!(!game.toggle_free_play());

    game.step_frame(GameInputs {
        start1: true,
        ..Default::default()
    });
    assert_eq!(game.state, GameState::Attract);

    game.step_frame(GameInputs {
        coin1: true,
        ..Default::default()
    });
    assert_eq!(game.credits, 1);

    game.step_frame(GameInputs {
        start1: true,
        ..Default::default()
    });
    assert_eq!(game.state, GameState::Ready);
    assert_eq!(game.credits, 0);
}

#[test]
fn hopping_forward_moves_16px_and_awards_10_points() {
    let mut game = FroggerGame::new(true);
    game.step_frame(GameInputs { start1: true, ..Default::default() });
    for _ in 0..105 {
        game.step_frame(GameInputs::default());
    }
    assert_eq!(game.state, GameState::Playing);
    assert_eq!(game.frog_y, START_Y);

    // Clear vehicles on row 12 briefly for clean deterministic hop check
    game.active_mut().vehicles.retain(|v| v.lane_row != 12);

    game.step_frame(GameInputs { up: true, ..Default::default() });
    for _ in 0..8 {
        game.step_frame(GameInputs::default());
    }
    assert_eq!(game.frog_y, START_Y - 16.0);
    assert_eq!(game.active().score, 10);
}

#[test]
fn vehicle_collision_kills_frog_and_water_splash_kills_frog() {
    let mut game = FroggerGame::new(true);
    game.step_frame(GameInputs { start1: true, ..Default::default() });
    for _ in 0..105 {
        game.step_frame(GameInputs::default());
    }
    assert_eq!(game.state, GameState::Playing);

    // Move frog onto vehicle hitbox in row 12
    let car_x = game.active().vehicles[0].x;
    game.frog_x = car_x;
    game.frog_y = 12.0 * 16.0;
    game.hop_timer = 0;
    game.step_frame(GameInputs::default());
    assert_eq!(game.state, GameState::PlayerDying);

    // Respawn and test water drowning in river row 5 where no platform exists
    for _ in 0..150 {
        game.step_frame(GameInputs::default());
    }
    assert_eq!(game.state, GameState::Playing);
    game.active_mut().platforms.retain(|p| p.lane_row != 5);
    game.frog_x = 104.0;
    game.frog_y = 5.0 * 16.0;
    game.hop_timer = 0;
    game.step_frame(GameInputs::default());
    assert_eq!(game.state, GameState::PlayerDying);
}

#[test]
fn filling_fifth_home_bay_clears_stage_and_advances_round() {
    let mut game = FroggerGame::new(true);
    game.step_frame(GameInputs { start1: true, ..Default::default() });
    for _ in 0..105 {
        game.step_frame(GameInputs::default());
    }

    {
        let p = game.active_mut();
        p.bays = [
            BayOccupant::Frog,
            BayOccupant::Frog,
            BayOccupant::Frog,
            BayOccupant::Frog,
            BayOccupant::Empty,
        ];
    }
    // Land frog directly into the 5th home bay
    game.frog_x = BAY_XS[4];
    game.frog_y = 16.0;
    game.hop_timer = 0;
    game.step_frame(GameInputs::default());

    assert_eq!(game.state, GameState::StageClear);
    assert!(game.active().score >= 1_050);

    for _ in 0..120 {
        game.step_frame(GameInputs::default());
    }
    assert_eq!(game.active().round, 2);
}

#[test]
fn audio_synth_generates_735_samples_per_frame() {
    let mut audio = FroggerAudio::new();
    audio.play_hop();
    let samples = audio.step_frame(true, false);
    assert_eq!(samples.len(), SAMPLES_PER_FRAME);
    assert!(samples.iter().any(|&s| s.abs() > 0.02));
}

#[test]
fn gamepad_detection_and_mapping_support_ps5_xbox_generic() {
    assert_eq!(detect_controller_kind("DualSense Wireless Controller", "Gamepad", Some(0x054C)), DetectedKind::Ps5);
    assert_eq!(detect_controller_kind("Xbox Wireless Controller", "Gamepad", Some(0x045E)), DetectedKind::Xbox);
    assert_eq!(detect_controller_kind("USB Retro Pad", "HID", Some(0x1234)), DetectedKind::Generic);

    let snap = GamepadSnapshot {
        dpad_up: true,
        south: true,
        select: true,
        start: true,
        ..Default::default()
    };
    let mapped = map_snapshot_with_kind(&snap, DetectedKind::Ps5);
    assert!(mapped.up && mapped.action && mapped.coin && mapped.start1);
}
