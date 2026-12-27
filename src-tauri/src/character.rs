use base64::{engine::general_purpose::STANDARD, Engine};
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, fs, io::Cursor, path::Path};

const BUILTIN: &[u8] = include_bytes!("../../assets/characters/orbit/manifest.json");
const SPRITE: &[u8] = include_bytes!("../../assets/characters/orbit/idle.png");
const MAX_BYTES: usize = 8 * 1024 * 1024;

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    version: u8,
    id: String,
    name: String,
    theme_color: String,
    render_type: String,
    actions: BTreeMap<String, String>,
    lines: BTreeMap<String, BTreeMap<String, String>>,
    #[serde(default)]
    interaction: Interaction,
}

// 比例坐标均从角色纹理顶部起算。旧版清单无需重写，沿用直立玩偶的布局。
#[derive(Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
struct Interaction {
    head_bottom: f32,
    face_y: f32,
    torso_y: f32,
    speech_y: f32,
}

impl Default for Interaction {
    fn default() -> Self {
        Self {
            head_bottom: 0.34,
            face_y: 0.31,
            torso_y: 0.64,
            speech_y: 0.20,
        }
    }
}

impl Interaction {
    fn valid(&self) -> bool {
        (0.1..=0.65).contains(&self.head_bottom)
            && (0.2..=0.6).contains(&self.face_y)
            && (0.45..=0.86).contains(&self.torso_y)
            && (0.1..=0.5).contains(&self.speech_y)
    }
}

#[derive(Serialize)]
pub struct Character {
    manifest: Manifest,
    image: String,
    #[serde(skip)]
    pub mask: Mask,
}

pub struct Mask {
    width: u32,
    height: u32,
    alpha: Vec<u8>,
}

impl Character {
    // Accept a single, bounded RGBA sprite. The manifest cannot
    // redirect file access or provide executable content.
    fn decode(json: &[u8], bytes: &[u8]) -> Option<Self> {
        let manifest: Manifest = serde_json::from_slice(json).ok()?;
        if manifest.version != 1
            || manifest.render_type != "sprite_2d"
            || manifest.id.is_empty()
            || manifest.name.trim().is_empty()
            || !manifest.interaction.valid()
            || manifest.actions.get("idle")? != "idle.png"
            || manifest.actions.values().any(|name| name != "idle.png")
            || bytes.len() > MAX_BYTES
        {
            return None;
        }
        let decoder = png::Decoder::new(Cursor::new(bytes));
        let mut reader = decoder.read_info().ok()?;
        let (width, height) = reader.info().size();
        if !(32..=2048).contains(&width)
            || !(32..=2048).contains(&height)
            || width > height * 2
            || height > width * 3
            || reader.info().animation_control.is_some()
        {
            return None;
        }
        let mut data = vec![0; reader.output_buffer_size()?];
        let frame = reader.next_frame(&mut data).ok()?;
        if frame.color_type != png::ColorType::Rgba || frame.bit_depth != png::BitDepth::Eight {
            return None;
        }
        let alpha: Vec<_> = data.as_chunks::<4>().0.iter().map(|p| p[3]).collect();
        if alpha.iter().filter(|&&a| a > 100).count() < alpha.len() / 20 {
            return None;
        }
        Some(Self {
            manifest,
            image: format!("data:image/png;base64,{}", STANDARD.encode(bytes)),
            mask: Mask {
                width,
                height,
                alpha,
            },
        })
    }

    fn local(dir: &Path) -> Option<Self> {
        let read = |file: &str, max: usize| {
            let path = dir.join(file);
            let meta = fs::symlink_metadata(&path).ok()?;
            (meta.is_file() && meta.len() <= max as u64).then(|| fs::read(path).ok())?
        };
        Self::decode(
            &read("manifest.json", 16384)?,
            &read("idle.png", MAX_BYTES)?,
        )
    }

    pub fn load(dir: &Path) -> Option<Self> {
        Self::local(dir).or_else(Self::builtin)
    }

    pub fn builtin() -> Option<Self> {
        Self::decode(BUILTIN, SPRITE)
    }
}

impl Mask {
    pub fn aspect(&self) -> f64 {
        f64::from(self.width) / f64::from(self.height)
    }

    // Sample in physical window coordinates so DPI scaling preserves holes.
    pub fn runs(&self, width: u32, height: u32) -> Vec<(i32, i32, i32)> {
        let mut runs = Vec::new();
        for y in 0..height {
            let row = ((2 * y + 1) * self.height / (2 * height)) * self.width;
            let mut start = None;
            for x in 0..width {
                let col = (2 * x + 1) * self.width / (2 * width);
                if self.alpha[(row + col) as usize] > 6 {
                    start.get_or_insert(x);
                } else if let Some(left) = start.take() {
                    runs.push((left as i32, x as i32, y as i32));
                }
            }
            if let Some(left) = start {
                runs.push((left as i32, width as i32, y as i32));
            }
        }
        runs
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn corrupt_or_unsafe_local_pack_uses_original_character() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("manifest.json"), BUILTIN).unwrap();
        fs::write(dir.path().join("idle.png"), [1, 2, 3]).unwrap();
        assert_eq!(Character::load(dir.path()).unwrap().manifest.id, "orbit");
        let invalid = String::from_utf8_lossy(BUILTIN).replace("idle.png", "../secret.png");
        assert!(Character::decode(invalid.as_bytes(), SPRITE).is_none());
    }

    #[test]
    fn interaction_layout_is_bounded_and_optional_for_existing_packs() {
        let mut json: serde_json::Value = serde_json::from_slice(BUILTIN).unwrap();
        json["interaction"]["headBottom"] = serde_json::json!(1.5);
        assert!(Character::decode(json.to_string().as_bytes(), SPRITE).is_none());
        json.as_object_mut().unwrap().remove("interaction");
        let pack = Character::decode(json.to_string().as_bytes(), SPRITE).unwrap();
        assert_eq!(pack.manifest.interaction.head_bottom, 0.34);
        assert!(pack.manifest.interaction.valid());
    }

    #[test]
    fn scaled_region_preserves_transparent_gap_and_outer_edges() {
        let mask = Mask {
            width: 5,
            height: 1,
            alpha: vec![0, 255, 0, 200, 0],
        };
        for scale in [1, 2, 3] {
            let spans = mask.runs(5 * scale, scale);
            assert_eq!(spans.len(), 2 * scale as usize);
            assert_eq!(spans[0], (scale as i32, (2 * scale) as i32, 0));
            assert_eq!(spans[1], ((3 * scale) as i32, (4 * scale) as i32, 0));
        }
    }
}
