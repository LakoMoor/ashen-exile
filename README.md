# Ashen Exile

A 3D isometric action RPG in Rust (macroquad).

    cargo run --release      # native window
    cargo test               # rules tests
    npm run dev              # web build served on http://127.0.0.1:5173
    npm run build            # static web build in dist/

- `src/level.rs` area shapes (long winding paths, exits, props), `src/sim.rs` rules, `src/items.rs` loot, gems, passives
- `src/render.rs` 3D scene and isometric camera, `src/models.rs` characters, `src/mesh.rs` geometry, `src/shaders.rs` lighting and shadows
- `src/ui.rs` HUD and panels, `src/audio.rs` synthesized sounds
- `web/mq_js_bundle.js` is miniquad's js/gl.js followed by quad-snd's js/audio.js; update it with the crates

In the game press H for controls, F3 for the frame rate.

On phones (and any portrait window) the game switches to touch controls: a floating
stick under the left thumb, an attack button with auto-aim ringed by Fireball, Frost
Nova, Leap Slam and dodge on the right, flasks above the stick, and a top bar with the
globes and menu buttons. See `src/touch.rs` and `hud::draw_portrait`.

Screenshots for checking the look (native only, never touches saves):

    ASHEN_SHOT=boss ASHEN_OUT=boss.png ASHEN_SIZE=390x844 cargo run --release

Scenes: title, select, help, town, field, exit, gate, boss, inventory, gems, passives, character,
options, vendor, stash, world, map, pause, death.
