//! Sound effects synthesized at start-up into in-memory WAV files.
use crate::rng::Rng;
use crate::sim::Sound;
use macroquad::audio::{load_sound_from_bytes, play_sound, PlaySoundParams};

const RATE: u32 = 22050;

fn wav(seconds: f32, mut sample: impl FnMut(f32, f32) -> f32) -> Vec<u8> {
    let n = (seconds * RATE as f32) as u32;
    let mut out = Vec::with_capacity(44 + n as usize * 2);
    out.extend(b"RIFF");
    out.extend((36 + n * 2).to_le_bytes());
    out.extend(b"WAVEfmt ");
    out.extend(16u32.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(1u16.to_le_bytes());
    out.extend(RATE.to_le_bytes());
    out.extend((RATE * 2).to_le_bytes());
    out.extend(2u16.to_le_bytes());
    out.extend(16u16.to_le_bytes());
    out.extend(b"data");
    out.extend((n * 2).to_le_bytes());
    for i in 0..n {
        let t = i as f32 / RATE as f32;
        let k = i as f32 / n as f32;
        let v = (sample(t, k).clamp(-1.0, 1.0) * 26000.0) as i16;
        out.extend(v.to_le_bytes());
    }
    out
}

const ALL: [Sound; 13] = [
    Sound::Swing,
    Sound::Hit,
    Sound::Fire,
    Sound::Nova,
    Sound::Slam,
    Sound::Dodge,
    Sound::Hurt,
    Sound::Death,
    Sound::Drop,
    Sound::Rare,
    Sound::Pick,
    Sound::Level,
    Sound::Drink,
];

fn synth(s: Sound) -> Vec<u8> {
    let mut r = Rng::new(s as u64 + 11);
    let mut low = 0.0f32;
    let mut noise = move |smooth: f32| {
        low += (r.f32() * 2.0 - 1.0 - low) * smooth;
        low
    };
    let tau = std::f32::consts::TAU;
    let sine = move |t: f32, f: f32| (t * f * tau).sin();
    match s {
        Sound::Swing => wav(0.14, |_, k| noise(0.25) * (k * 3.14).sin() * 0.7),
        Sound::Hit => wav(0.1, |t, k| (noise(0.5) * 0.7 + sine(t, 140.0) * 0.5) * (1.0 - k).powi(2)),
        Sound::Fire => wav(0.35, |_, k| noise(0.12) * (1.0 - k) * 1.4),
        Sound::Nova => wav(0.5, |t, k| (sine(t, 900.0 - 500.0 * k) * 0.3 + noise(0.8) * 0.3) * (1.0 - k)),
        Sound::Slam => wav(0.45, |t, k| (sine(t, 70.0 - 30.0 * k) + noise(0.1)) * (1.0 - k).powi(2)),
        Sound::Dodge => wav(0.22, |_, k| noise(0.08) * (k * 3.14).sin() * 1.3),
        Sound::Hurt => wav(0.18, |t, k| (sine(t, 190.0 - 80.0 * k).signum() * 0.3 + noise(0.3) * 0.4) * (1.0 - k)),
        Sound::Death => wav(1.2, |t, k| (sine(t, 160.0 - 110.0 * k) + sine(t, 163.0 - 110.0 * k)) * 0.35 * (1.0 - k)),
        Sound::Drop => wav(0.12, |t, k| sine(t, 520.0) * 0.3 * (1.0 - k)),
        Sound::Rare => wav(0.6, |t, k| (sine(t, 1175.0) + sine(t, 1760.0)) * 0.22 * (1.0 - k).powi(2)),
        Sound::Pick => wav(0.1, |t, k| sine(t, 660.0 + 500.0 * k) * 0.3 * (1.0 - k)),
        Sound::Level => wav(0.8, |t, k| {
            let f = [523.0, 659.0, 784.0, 1046.0][((k * 5.0) as usize).min(3)];
            sine(t, f) * 0.35 * (1.0 - k)
        }),
        Sound::Drink => wav(0.3, |t, k| sine(t, 300.0 + 120.0 * sine(t, 14.0)) * 0.35 * (1.0 - k)),
    }
}

pub struct Audio {
    sounds: Vec<(Sound, macroquad::audio::Sound)>,
    pub muted: bool,
    pub volume: f32,
    pub vibration: bool,
}

impl Audio {
    pub async fn load() -> Audio {
        let mut sounds = vec![];
        for s in ALL {
            if let Ok(h) = load_sound_from_bytes(&synth(s)).await {
                sounds.push((s, h));
            }
        }
        Audio { sounds, muted: false, volume: 0.7, vibration: true }
    }

    /// Plays each requested sound once, however many times it was asked for this frame.
    pub fn play(&self, requested: &mut Vec<Sound>) {
        // Phones also feel the big moments: a tap when hurt, longer for a level or death.
        if self.vibration && crate::touch::enabled() {
            let ms = if requested.contains(&Sound::Death) { 220 } else if requested.contains(&Sound::Level) { 70 } else if requested.contains(&Sound::Hurt) { 25 } else { 0 };
            if ms > 0 {
                crate::touch::buzz(ms);
            }
        }
        if !self.muted {
            for (s, h) in &self.sounds {
                if requested.contains(s) {
                    play_sound(h, PlaySoundParams { looped: false, volume: 0.55 * self.volume });
                }
            }
        }
        requested.clear();
    }
}
