mod audio;
mod hud;
mod items;
mod level;
mod mesh;
mod models;
mod online;
mod render;
mod replication;
mod rng;
mod save;
mod shaders;
mod shot;
mod touch;
mod sim;
mod ui;

use macroquad::prelude::*;
use sim::{Game, Input};
use ui::Panel;

const STEP: f32 = 1.0 / 60.0;

fn conf() -> macroquad::conf::Conf {
    macroquad::conf::Conf {
        miniquad_conf: Conf {
            window_title: "Ashen Exile".to_owned(),
            window_width: size().0,
            window_height: size().1,
            high_dpi: true,
            sample_count: 1,
            ..Default::default()
        },
        // Room for the 3D mesh batches built in mesh.rs.
        draw_call_vertex_capacity: 20_000,
        draw_call_index_capacity: 60_000,
        ..Default::default()
    }
}

/// Window size; `ASHEN_SIZE=WxH` overrides it for screenshot runs.
fn size() -> (i32, i32) {
    std::env::var("ASHEN_SIZE").ok()
        .and_then(|v| { let (w, h) = v.split_once('x')?; Some((w.parse().ok()?, h.parse().ok()?)) })
        .unwrap_or((1280, 720))
}

fn seed() -> u64 {
    (macroquad::miniquad::date::now() * 1000.0) as u64
}

#[macroquad::main(conf)]
async fn main() {
    let audio_ready = audio::Audio::load();
    let mut audio = audio_ready.await;
    let mut game = Game::new(seed());
    let mut saves = save::Saves::new();
    let shot = shot::Shot::from_env();
    let mut panel = Panel::None;
    let mut renderer = render::Renderer::new();
    let mut help = false;
    // 0 = title, 1 = character select, 2 = in game.
    let mut front = 0u8;
    let mut chosen = 0usize;
    let mut confirm_delete = false;
    let mut wanted_npc: Option<sim::Npc> = None;
    let mut map_act = 0u32;
    let mut map_travel = false;
    let mut show_fps;
    let mut show_map = false;
    let mut paused = false;
    let mut gem = None;
    let mut acc = 0.0;
    let mut camera = game.player.pos;
    let mut world_send_elapsed = 0.0;
    let mut world_receiver = online::WorldReceiver::default();
    let mut hit_inbox = online::HitInbox::default();
    // A click that closed a window must not also move the character.
    let mut swallow_click = false;
    // Presses wait here until a simulation step consumes them.
    let mut pending = Input::default();
    let mut touch = touch::Touch::default();
    if let Some(sh) = &shot {
        saves = save::Saves::ephemeral();
        sh.setup(&mut game, &mut front, &mut panel, &mut show_map, &mut paused, &mut help);
        map_act = (game.area.max(1) - 1) / ui::AREAS_PER_ACT + 1;
        camera = game.player.pos;
    }

    touch::detect();
    loop {
        let time = get_time() as f32;
        let ui_frame = ui::Ui::new();
        let save_ready = saves.update(&mut game, get_frame_time());
        audio.volume = saves.settings.volume;
        audio.muted = saves.settings.muted;
        audio.vibration = saves.settings.vibration;
        show_fps = saves.settings.show_fps;
        renderer.shadows = saves.settings.shadows;
        // The camera follows the hero smoothly; it snaps on area changes.
        if camera.distance(game.player.pos) > 6.0 {
            camera = game.player.pos;
        }
        camera = camera.lerp(game.player.pos, 1.0 - (-get_frame_time() * 12.0).exp());
        let view = render::View::new(&game, time, camera);
        if !save_ready {
            renderer.world(&view, &game, time);
            draw_rectangle(0.0, 0.0, screen_width(), screen_height(), Color::new(0.0, 0.0, 0.0, 0.65));
            render::label("Loading character...", screen_width() * 0.5 - 130.0, screen_height() * 0.5, 26.0, WHITE);
            { render::seal_alpha(); if let Some(sh) = &shot { sh.frame(); } next_frame().await };
            continue;
        }
        if front < 2 {
            if front == 1 {
                // The chosen hero stands facing the camera, as on a character select screen.
                game.player.facing = vec2(1.0, 1.0).normalize();
                renderer.labels = false;
                renderer.world(&render::View::showcase(&game), &game, time);
                renderer.labels = true;
            } else {
                renderer.labels = false;
                renderer.world(&render::View::title(time), &game, time);
                renderer.labels = true;
            }
            if front == 0 {
                if is_key_pressed(KeyCode::H) {
                    help = !help;
                }
                if help {
                    if ui::help(&ui_frame) || is_key_pressed(KeyCode::Escape) {
                        help = false;
                    }
                } else if ui::title(&ui_frame, time) {
                    front = 1;
                    chosen = saves.active();
                }
            } else {
                let heroes = saves.summaries(&game);
                chosen = chosen.min(heroes.len().saturating_sub(1));
                if let Some(h) = heroes.get(chosen) {
                    let feet = render::View::showcase(&game).screen(game.player.pos, 0.0);
                    ui::hero_plate(&ui_frame, feet, chosen, h.level);
                }
                let choice = ui::select(&ui_frame, &heroes, &mut chosen, confirm_delete);
                if chosen != saves.active() && !confirm_delete {
                    // Show the highlighted hero in the scene.
                    saves.switch(&mut game, chosen, seed());
                }
                match choice {
                    Some(ui::SelectChoice::Back) if confirm_delete => confirm_delete = false,
                    Some(ui::SelectChoice::Delete) if confirm_delete => {
                        saves.delete(&mut game, chosen, seed());
                        chosen = saves.active();
                        confirm_delete = false;
                    }
                    Some(ui::SelectChoice::Delete) => confirm_delete = true,
                    _ if confirm_delete => {}
                    Some(ui::SelectChoice::Play) => {
                        saves.switch(&mut game, chosen, seed());
                        front = 2;
                        swallow_click = true;
                    }
                    Some(ui::SelectChoice::Create) => {
                        if saves.create(&mut game, seed()) {
                            front = 2;
                            help = true;
                            swallow_click = true;
                        }
                    }
                    Some(ui::SelectChoice::Back) => front = 0,
                    None => {}
                }
            }
            audio.play(&mut game.sounds);
            { render::seal_alpha(); if let Some(sh) = &shot { sh.frame(); } next_frame().await };
            continue;
        }
        online::update(&game);
        if !online::follows_leader(game.area) { game.shared = false; }
        world_receiver.poll(&mut game);
        online::publish_world(&game, &mut world_send_elapsed, get_frame_time());
        hit_inbox.poll(&mut game);
        online::publish_hits(&mut game);
        let playing = save_ready && !help && !paused && panel == Panel::None && !game.dead;

        for (key, which) in [(KeyCode::I, Panel::Inventory), (KeyCode::G, Panel::Gems), (KeyCode::P, Panel::Passives), (KeyCode::C, Panel::Character), (KeyCode::O, Panel::Party)] {
            if is_key_pressed(key) && !help && !paused && !game.dead {
                panel = if panel == which { Panel::None } else { which };
                gem = None;
            }
        }
        if is_key_pressed(KeyCode::Escape) {
            // Esc closes the topmost thing; with nothing open it toggles the pause menu.
            if help {
                help = false;
            } else if panel != Panel::None {
                panel = Panel::None;
            } else if show_map {
                show_map = false;
            } else if !game.dead {
                paused = !paused;
            }
        }
        if is_key_pressed(KeyCode::H) {
            help = !help;
        }
        if is_key_pressed(KeyCode::M) {
            saves.settings.muted = !saves.settings.muted;
        }
        if !is_mouse_button_down(MouseButton::Left) {
            swallow_click = false;
        }

        if let Some(sh) = &shot { sh.stage(&mut game); }
        renderer.world(&view, &game, time);
        let hovered_loot = ui::loot_labels(&ui_frame, &view, &game);

        if playing {
            let click = is_mouse_button_pressed(MouseButton::Left);
            pending.aim = view.world(Vec2::from(mouse_position()));
            // Clicks on the HUD are not move or attack orders.
            if hud::over_hud() && (click || is_mouse_button_pressed(MouseButton::Right)) {
                swallow_click = true;
            }
            if click && !swallow_click {
                wanted_npc = if game.area == sim::TOWN {
                    sim::Npc::ALL.into_iter().find(|n| n.pos().distance(pending.aim) < 1.5)
                } else {
                    None
                };
            }
            if let Some(n) = wanted_npc.filter(|n| game.npc_near() == Some(*n)) {
                panel = match n {
                    sim::Npc::Stash => Panel::Stash,
                    sim::Npc::Vendor => Panel::Vendor,
                    sim::Npc::Smith => Panel::Smith,
                    sim::Npc::Waypoint => Panel::Waypoint,
                };
                map_travel = true;
                map_act = (game.max_area.max(1) - 1) / ui::AREAS_PER_ACT + 1;
                wanted_npc = None;
                game.player.move_to = None;
                swallow_click = true;
            }
            if is_key_pressed(KeyCode::U) {
                panel = Panel::Waypoint;
                map_travel = false;
                map_act = (game.area.max(1) - 1) / ui::AREAS_PER_ACT + 1;
            }
            if is_key_pressed(KeyCode::T) {
                game.town_portal();
                wanted_npc = None;
            }
            if click && hovered_loot.is_some() {
                pending.pick = hovered_loot;
                swallow_click = true;
            }
            // A tap shorter than a frame must still register.
            pending.primary = (is_mouse_button_down(MouseButton::Left) || pending.primary_pressed || click) && !swallow_click;
            pending.primary_pressed |= click && !swallow_click;
            pending.skills = [
                is_mouse_button_down(MouseButton::Right) && !hud::over_hud(),
                is_key_down(KeyCode::Q),
                is_key_down(KeyCode::E),
            ];
            // Short taps between two steps still count.
            pending.skills[1] |= is_key_pressed(KeyCode::Q);
            pending.skills[2] |= is_key_pressed(KeyCode::E);
            // WASD moves relative to the screen.
            let keys = vec2(
                (is_key_down(KeyCode::D) as i32 - is_key_down(KeyCode::A) as i32) as f32,
                (is_key_down(KeyCode::S) as i32 - is_key_down(KeyCode::W) as i32) as f32,
            );
            pending.dir = if keys == Vec2::ZERO {
                Vec2::ZERO
            } else {
                let c = vec2(screen_width(), screen_height()) * 0.5;
                (view.world(c + keys.normalize() * 100.0) - view.world(c)).normalize_or_zero()
            };
            if touch::enabled() {
                touch.update();
                let c = vec2(screen_width(), screen_height()) * 0.5;
                touch.apply(&game, &mut pending, |d| (view.world(c + d * 100.0) - view.world(c)).normalize_or_zero());
                // In camp the attack button talks to whoever stands close.
                if touch.pressed[touch::ATTACK] && game.area == sim::TOWN {
                    wanted_npc = game.npc_near();
                }
            }
            pending.dodge |= is_key_pressed(KeyCode::Space) || is_mouse_button_pressed(MouseButton::Middle);
            pending.life_flask |= is_key_pressed(KeyCode::Key1);
            pending.mana_flask |= is_key_pressed(KeyCode::Key2);

            acc = (acc + get_frame_time()).min(0.1);
            while acc >= STEP {
                game.update(&pending, STEP);
                acc -= STEP;
                pending.primary = is_mouse_button_down(MouseButton::Left) && !swallow_click;
                pending.primary_pressed = false;
                pending.dodge = false;
                pending.life_flask = false;
                pending.mana_flask = false;
                pending.pick = None;
            }
        } else {
            acc = 0.0;
            pending = Input::default();
            touch.reset();
        }

        if is_key_pressed(KeyCode::Tab) && !paused {
            show_map = !show_map;
        }
        if show_map {
            hud::map_overlay(&view, &game, time);
        } else if !touch::portrait() {
            // A window docked on the right would cut the map in half.
            if panel == Panel::None {
                hud::minimap(&view, &game, time);
            }
        } else if panel == Panel::None && !paused && !help {
            hud::minimap_portrait(&view, &game, time);
        }
        let (asked, map_click) = if touch::portrait() {
            hud::set_quiet(panel != Panel::None || paused || help || show_map);
            ui::set_hero(saves.active());
            match hud::draw_portrait(&ui_frame, &game, show_map) {
                Some(hud::TopTap::Panel(p)) => (Some(p), false),
                Some(hud::TopTap::Map) => (None, true),
                Some(hud::TopTap::Pause) => {
                    if panel == Panel::None && !help && !game.dead {
                        paused = !paused;
                        swallow_click = true;
                    }
                    (None, false)
                }
                None => (None, false),
            }
        } else {
            hud::set_quiet(panel != Panel::None || paused || help || show_map);
            ui::set_hero(saves.active());
            hud::draw(&ui_frame, &game, show_map)
        };
        if touch::enabled() && playing {
            if let Some(t) = touch.target {
                hud::aim_marker(&view, t);
            }
            hud::touch_controls(&touch, &game);
        }
        if hud::take_pause() && panel == Panel::None && !help && !show_map && !game.dead {
            paused = !paused;
            swallow_click = true;
        }
        if map_click && !help && !paused && !game.dead {
            show_map = !show_map;
            swallow_click = true;
        }
        if let Some(which) = asked.filter(|_| !help && !paused && !game.dead && panel == Panel::None) {
            panel = which;
            gem = None;
            swallow_click = true;
        }
        if help {
            if ui::help(&ui_frame) {
                help = false;
                swallow_click = true;
            }
        } else if game.dead {
            panel = Panel::None;
            let (retry, fresh) = ui::death(&ui_frame, &game);
            if retry || is_key_pressed(KeyCode::R) {
                game.enter_area(game.area);
                swallow_click = true;
            } else if fresh {
                game = Game::new(seed());
                swallow_click = true;
            }
        } else if paused {
            match ui::pause(&ui_frame, &game) {
                Some(ui::PauseChoice::Resume) => paused = false,
                Some(ui::PauseChoice::Party) => {
                    paused = false;
                    panel = Panel::Party;
                }
                Some(ui::PauseChoice::Character) => {
                    paused = false;
                    panel = Panel::Character;
                }
                Some(ui::PauseChoice::Portal) => {
                    paused = false;
                    game.town_portal();
                    wanted_npc = None;
                }
                Some(ui::PauseChoice::Help) => {
                    paused = false;
                    help = true;
                }
                Some(ui::PauseChoice::Options) => {
                    paused = false;
                    panel = Panel::Options;
                }
                Some(ui::PauseChoice::CharacterSelect) => {
                    paused = false;
                    panel = Panel::None;
                    show_map = false;
                    front = 1;
                    chosen = saves.active();
                }
                None => {}
            }
            if ui::take_close() {
                paused = false;
            }
            swallow_click = true;
        } else if asked.is_none() && !map_click {
            match panel {
                Panel::Inventory => ui::inventory(&ui_frame, &mut game),
                Panel::Gems => {
                    if !touch::portrait() {
                        ui::inventory(&ui_frame, &mut game);
                    }
                    ui::gems(&ui_frame, &mut game, &mut gem);
                }
                Panel::Passives => ui::passives(&ui_frame, &mut game),
                Panel::Character => ui::character(&ui_frame, &game),
                Panel::Stash => ui::stash(&ui_frame, &mut game),
                Panel::Vendor => ui::vendor(&ui_frame, &mut game, false),
                Panel::Smith => ui::vendor(&ui_frame, &mut game, true),
                Panel::Waypoint => {
                    if let Some(a) = ui::world_map(&ui_frame, &game, &mut map_act, map_travel, time) {
                        game.enter_area(a);
                        panel = Panel::None;
                    }
                }
                Panel::Party => ui::party(&ui_frame, &game),
                Panel::Options => {
                    ui::options(&ui_frame, &mut saves.settings);
                }
                Panel::None => {}
            }
            if ui::take_close() {
                panel = Panel::None;
                gem = None;
            }
            if panel != Panel::None {
                swallow_click = true;
            }
        }
        if is_key_pressed(KeyCode::F3) {
            saves.settings.show_fps = !saves.settings.show_fps;
        }
        if show_fps {
            render::label(&format!("{} FPS", get_fps()), 16.0, screen_height() * 0.5, 24.0, WHITE);
        }
        audio.play(&mut game.sounds);
        { render::seal_alpha(); if let Some(sh) = &shot { sh.frame(); } next_frame().await }
    }
}
