//! GLSL for the lit world, the shadow map and the unlit glow layers.
use macroquad::miniquad::{BlendFactor, BlendState, BlendValue, Comparison, Equation, UniformDesc, UniformType};
use macroquad::prelude::*;

pub const LIGHTS: usize = 8;

const VERTEX: &str = r#"#version 100
precision highp float;
attribute vec3 position;
attribute vec2 texcoord;
attribute vec4 color0;
attribute vec4 normal;
uniform mat4 Model;
uniform mat4 Projection;
varying vec3 vPos;
varying vec3 vNormal;
varying vec2 vUv;
varying vec4 vColor;
varying float vKind;
void main() {
    vec4 world = Model * vec4(position, 1.0);
    vPos = world.xyz;
    vNormal = normal.xyz;
    vKind = normal.w;
    vUv = texcoord;
    vColor = color0 / 255.0;
    gl_Position = Projection * world;
}"#;

const LIT: &str = r#"#version 100
precision highp float;
varying vec3 vPos;
varying vec3 vNormal;
varying vec4 vColor;
varying float vKind;

uniform mat4 LightMatrix;
uniform sampler2D ShadowMap;
uniform vec3 SunDir;
uniform vec3 Hero;
uniform vec3 ViewDir;
uniform vec3 Tint;
uniform vec4 Clock;
uniform vec4 LightPos[8];
uniform vec4 LightColor[8];

float hash(vec2 p) {
    p = fract(p * vec2(0.3183099, 0.3678794));
    p += dot(p, p.yx + 19.19);
    return fract((p.x + p.y) * p.x * 17.0);
}
float noise(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(hash(i), hash(i + vec2(1.0, 0.0)), f.x),
               mix(hash(i + vec2(0.0, 1.0)), hash(i + vec2(1.0, 1.0)), f.x), f.y);
}
float fbm(vec2 p) {
    return noise(p) * 0.5 + noise(p * 2.13) * 0.3 + noise(p * 4.7) * 0.2;
}

// 3D value noise, so steep faces are not streaked.
float hash3(vec3 p) {
    p = fract(p * 0.3183099 + vec3(0.1, 0.2, 0.3));
    p *= 17.0;
    return fract(p.x * p.y * p.z * (p.x + p.y + p.z));
}
float noise3(vec3 p) {
    vec3 i = floor(p), f = fract(p);
    f = f * f * (3.0 - 2.0 * f);
    return mix(mix(mix(hash3(i), hash3(i + vec3(1, 0, 0)), f.x),
                   mix(hash3(i + vec3(0, 1, 0)), hash3(i + vec3(1, 1, 0)), f.x), f.y),
               mix(mix(hash3(i + vec3(0, 0, 1)), hash3(i + vec3(1, 0, 1)), f.x),
                   mix(hash3(i + vec3(0, 1, 1)), hash3(i + vec3(1, 1, 1)), f.x), f.y), f.z);
}
// Distance to the border between two cells: dry, split earth and stone.
float cells(vec2 p) {
    vec2 i = floor(p), f = fract(p);
    float a = 8.0, b = 8.0;
    for (int x = -1; x <= 1; x++) {
        for (int y = -1; y <= 1; y++) {
            vec2 g = vec2(float(x), float(y));
            vec2 o = vec2(hash(i + g), hash(i + g + 17.3));
            float d = length(g + o - f);
            if (d < a) { b = a; a = d; } else if (d < b) { b = d; }
        }
    }
    return b - a;
}

float shadowAt(vec3 p, float bias) {
    vec4 l = LightMatrix * vec4(p, 1.0);
    vec3 s = l.xyz / l.w * 0.5 + 0.5;
    if (s.x <= 0.0 || s.x >= 1.0 || s.y <= 0.0 || s.y >= 1.0 || s.z >= 1.0) return 1.0;
    float lit = 0.0;
    for (int x = 0; x < 2; x++) {
        for (int y = 0; y < 2; y++) {
            vec4 t = texture2D(ShadowMap, s.xy + (vec2(float(x), float(y)) * 1.5 - 0.75) / 2048.0);
            float d = dot(t, vec4(1.0, 1.0 / 255.0, 1.0 / 65025.0, 1.0 / 16581375.0));
            lit += s.z - bias > d ? 0.0 : 1.0;
        }
    }
    return lit / 4.0;
}

void main() {
    vec3 n = normalize(vNormal);
    vec3 base = vColor.rgb;
    int kind = int(vKind + 0.5);

    // Rocks between the camera and the hero are screen-door transparent.
    if (kind == 2 && vPos.y > 0.35) {
        vec3 d = vPos - Hero;
        float front = dot(d, ViewDir);
        float side = length(d - ViewDir * front);
        if (front > 0.6 && side < 1.5 && mod(gl_FragCoord.x + gl_FragCoord.y * 2.0, 4.0) < 2.0) discard;
    }
    if (kind == 4) {
        gl_FragColor = vec4(base, 1.0);
        return;
    }

    float spec = 0.0;
    if (kind == 1) {
        float big = fbm(vPos.xz * 0.22);
        float fine = noise(vPos.xz * 2.6) * 0.65 + noise(vPos.xz * 6.1) * 0.35;
        vec2 warp = vec2(noise(vPos.xz * 2.0), noise(vPos.xz * 2.0 + 9.0)) * 0.5;
        float crack = (1.0 - smoothstep(0.0, 0.07, cells(vPos.xz * 1.1 + warp))) * smoothstep(0.35, 0.65, noise(vPos.xz * 0.6 + 5.0));
        base *= 0.62 + big * 0.55 + (fine - 0.5) * 0.55;
        // Reddish dry scrub gathers near the edge of the arena.
        float rim = 1.0 - vColor.a;
        base = mix(base, vec3(0.30, 0.19, 0.09) * (0.5 + noise(vPos.xz * 13.0)), rim * 0.75 * smoothstep(0.38, 0.72, noise(vPos.xz * 0.8 + 31.0)));
        base *= 1.0 - crack * 0.5;
        base *= 0.9 + 0.2 * noise(vPos.xz * 11.0);
        // Bumps from the noise gradient.
        float h = noise(vPos.xz * 2.6);
        n = normalize(vec3((h - noise(vPos.xz * 2.6 + vec2(0.2, 0.0))) * 1.5, 1.0,
                           (h - noise(vPos.xz * 2.6 + vec2(0.0, 0.2))) * 1.5));
    } else if (kind == 2) {
        float coarse = noise3(vPos * 2.4), middle = noise3(vPos * 6.3);
        float grain = coarse * 0.5 + middle * 0.32 + hash3(floor(vPos * 22.0)) * 0.18;
        base *= 0.5 + grain * 1.0;
        float crack = 1.0 - smoothstep(0.0, 0.035, abs(noise3(vPos * 1.7 + 7.0) - 0.5));
        base *= 1.0 - crack * 0.35;
        n = normalize(n + (vec3(middle, coarse, 1.0 - middle) - 0.5) * 0.8);
        // Moss and dry grass on flat tops.
        float moss = smoothstep(0.55, 0.9, n.y) * smoothstep(0.52, 0.72, noise(vPos.xz * 1.3));
        base = mix(base, vec3(0.23, 0.2, 0.08) * (0.6 + noise(vPos.xz * 14.0)), moss);
    } else if (kind == 3) {
        float a = fbm(vPos.xz * 0.5 + Clock.x * 0.18);
        float b = fbm(vPos.xz * 0.9 - Clock.x * 0.13);
        n = normalize(vec3(a - 0.5, 1.0, b - 0.5));
        base *= 0.7 + a * 0.6;
        base += vec3(0.25) * smoothstep(0.68, 0.8, a * b * 2.2);
        spec = pow(max(dot(reflect(-SunDir, n), ViewDir), 0.0), 40.0);
    }

    float ndl = max(dot(n, SunDir), 0.0);
    float shade = shadowAt(vPos + normalize(vNormal) * 0.04, 0.0015);
    // Dusk: a low, amber sun and a cold, dim sky fill.
    vec3 sky = mix(vec3(0.05, 0.045, 0.05), vec3(0.11, 0.14, 0.2), n.y * 0.5 + 0.5);
    vec3 light = sky + vec3(0.98, 0.76, 0.52) * ndl * shade * 0.86;
    for (int i = 0; i < 8; i++) {
        vec3 d = LightPos[i].xyz - vPos;
        float len = length(d);
        float fall = clamp(1.0 - len / max(LightPos[i].w, 0.001), 0.0, 1.0);
        light += LightColor[i].rgb * fall * fall * (0.35 + 0.65 * max(dot(n, d / max(len, 0.001)), 0.0));
    }
    vec3 col = base * light * Tint + spec * shade * 0.5;
    // Haze below the arena and darkness away from the hero.
    col = mix(col, vec3(0.03, 0.09, 0.09), clamp((-vPos.y - 0.6) * 0.16, 0.0, 0.65));
    col *= 1.0 - smoothstep(4.0, 15.0, length(vPos.xz - Hero.xz)) * 0.7;
    // Muted colour, with shadows pulled toward a cold teal.
    float luma = dot(col, vec3(0.3, 0.55, 0.15));
    col = mix(vec3(luma), col, 0.72);
    col += vec3(-0.012, 0.004, 0.018) * (1.0 - smoothstep(0.0, 0.35, luma));
    // Filmic curve with a deeper toe for contrast.
    col = col / (col + vec3(0.8)) * 1.75;
    col = col * col * (3.0 - 2.0 * col) * 0.35 + col * 0.65;
    gl_FragColor = vec4(col, 1.0);
}"#;

const DEPTH: &str = r#"#version 100
precision highp float;
void main() {
    vec4 e = fract(gl_FragCoord.z * vec4(1.0, 255.0, 65025.0, 16581375.0));
    e -= e.yzww * vec4(1.0 / 255.0, 1.0 / 255.0, 1.0 / 255.0, 0.0);
    gl_FragColor = e;
}"#;

const FLAT: &str = r#"#version 100
precision highp float;
varying vec4 vColor;
void main() { gl_FragColor = vColor; }"#;

const SOFT: &str = r#"#version 100
precision highp float;
varying vec4 vColor;
varying vec2 vUv;
void main() {
    float d = clamp(1.0 - length(vUv - 0.5) * 2.0, 0.0, 1.0);
    gl_FragColor = vec4(vColor.rgb, vColor.a * d * d);
}"#;

pub struct Materials {
    pub lit: Material,
    pub depth: Material,
    /// Alpha blended flat colour (ground markings).
    pub flat: Material,
    /// Alpha blended soft sprite (smoke).
    pub smoke: Material,
    /// Additive soft sprite (glows, sparks).
    pub glow: Material,
}

fn material(fragment: &str, blend: Option<BlendFactor>, depth_write: bool, params: MaterialParams) -> Material {
    let mut params = params;
    params.pipeline_params = PipelineParams {
        depth_write,
        depth_test: Comparison::LessOrEqual,
        color_blend: blend.map(|dst| {
            BlendState::new(Equation::Add, BlendFactor::Value(BlendValue::SourceAlpha), dst)
        }),
        // Blended layers leave the framebuffer's alpha alone: the frame stays
        // opaque instead of letting the page (or an image viewer) show through.
        alpha_blend: blend.map(|_| BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)),
        ..Default::default()
    };
    load_material(ShaderSource::Glsl { vertex: VERTEX, fragment }, params).expect("shader failed to compile")
}

impl Materials {
    pub fn load() -> Materials {
        let u = UniformDesc::new;
        let lit = MaterialParams {
            uniforms: vec![
                u("LightMatrix", UniformType::Mat4),
                u("SunDir", UniformType::Float3),
                u("Hero", UniformType::Float3),
                u("ViewDir", UniformType::Float3),
                u("Tint", UniformType::Float3),
                u("Clock", UniformType::Float4),
                u("LightPos", UniformType::Float4).array(LIGHTS),
                u("LightColor", UniformType::Float4).array(LIGHTS),
            ],
            textures: vec!["ShadowMap".to_string()],
            ..Default::default()
        };
        let over = BlendFactor::OneMinusValue(BlendValue::SourceAlpha);
        Materials {
            lit: material(LIT, None, true, lit),
            depth: material(DEPTH, None, true, Default::default()),
            flat: material(FLAT, Some(over), false, Default::default()),
            smoke: material(SOFT, Some(over), false, Default::default()),
            glow: material(SOFT, Some(BlendFactor::One), false, Default::default()),
        }
    }
}

const SEAL: &str = r#"#version 100
precision lowp float;
void main() { gl_FragColor = vec4(0.0, 0.0, 0.0, 1.0); }"#;

const SEAL_VERTEX: &str = r#"#version 100
attribute vec3 position;
uniform mat4 Model;
uniform mat4 Projection;
void main() { gl_Position = Projection * Model * vec4(position, 1.0); }"#;

/// A pass that leaves colour alone and sets the framebuffer's alpha to 1.
pub fn seal_material() -> Material {
    let params = MaterialParams {
        pipeline_params: PipelineParams {
            color_blend: Some(BlendState::new(Equation::Add, BlendFactor::Zero, BlendFactor::One)),
            alpha_blend: Some(BlendState::new(Equation::Add, BlendFactor::One, BlendFactor::Zero)),
            ..Default::default()
        },
        ..Default::default()
    };
    load_material(ShaderSource::Glsl { vertex: SEAL_VERTEX, fragment: SEAL }, params).expect("seal shader")
}
