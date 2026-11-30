# Ashen Exile

A 3D isometric action RPG in Rust (macroquad).

    cargo run --release      # native window
    cargo test               # rules tests
    npm run dev              # web build served on http://127.0.0.1:5173
    npm run build            # static web build in dist/

- `src/sim.rs` rules, `src/items.rs` loot, gems, passives
- `src/render.rs` 3D scene and isometric camera, `src/models.rs` characters, `src/mesh.rs` geometry, `src/shaders.rs` lighting and shadows
- `src/ui.rs` HUD and panels, `src/audio.rs` synthesized sounds
- `web/mq_js_bundle.js` is miniquad's js/gl.js followed by quad-snd's js/audio.js; update it with the crates

In the game press H for controls, F3 for the frame rate.
