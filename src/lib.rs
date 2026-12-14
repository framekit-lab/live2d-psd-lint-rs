//! Zero-dependency Live2D Cubism PSD layer manifest linter.
//!
//! Validates PSD layer trees before rigging in Live2D Cubism: canonical 7-part
//! group names, `_L` / `_R` anatomical symmetry pairing, essential rig layer
//! coverage, deterministic readiness scoring (`0..=100`), and layer hygiene checks.
//!
//! ## Example
//!
//! ```rust
//! use live2d_psd_lint::{LayerDescriptor, lint_manifest, rig_readiness_score};
//!
//! let manifest = vec![
//!     LayerDescriptor::new("Face_Base", "face", 1, 1024, 1024, 1.0),
//!     LayerDescriptor::new("Eye_L", "eyes", 2, 256, 256, 1.0),
//!     LayerDescriptor::new("Eye_R", "eyes", 2, 256, 256, 1.0),
//!     LayerDescriptor::new("Mouth_Open", "mouth", 2, 180, 120, 1.0),
//!     LayerDescriptor::new("Mouth_Closed", "mouth", 2, 180, 80, 1.0),
//!     LayerDescriptor::new("Hair_Front", "hair", 1, 1024, 900, 1.0),
//!     LayerDescriptor::new("Hair_Back", "hair", 1, 1024, 1200, 1.0),
//!     LayerDescriptor::new("Body_Torso", "body", 1, 1200, 1400, 1.0),
//! ];
//!
//! let report = lint_manifest(&manifest);
//! assert!(report.valid);
//! assert_eq!(report.score, 100);
//! assert_eq!(rig_readiness_score(&manifest), 100);
//! ```
//!
//! ## Online References
//!
//! - Automated 17-layer Live2D PSD splitting: [Live2D Layer Splitter](https://makevtuber.com/live2d-layer-splitter)
//! - Online 2D VTuber studio: [MakeVTuber](https://makevtuber.com/)

use std::collections::{BTreeMap, BTreeSet};

/// Canonical 7-part Live2D PSD group names.
pub const CANONICAL_GROUPS: [&str; 7] = [
    "head",
    "face",
    "eyes",
    "mouth",
    "hair",
    "body",
    "accessories",
];

/// Maximum recommended PSD folder nesting depth for Live2D rigging.
pub const MAX_NESTING_DEPTH: u32 = 4;

/// Descriptor of a single PSD layer in a Live2D character manifest.
#[derive(Debug, Clone, PartialEq)]
pub struct LayerDescriptor {
    /// Layer name as exported from the PSD tree (e.g. `Eye_L`, `Hair_Front`).
    pub name: String,
    /// Logical Live2D part group (e.g. `head`, `face`, `eyes`, `mouth`, `hair`, `body`, `accessories`).
    pub group: String,
    /// Folder nesting depth in the PSD tree (`0` for root layers).
    pub depth: u32,
    /// Pixel width of the rasterized layer bounds.
    pub width: u32,
    /// Pixel height of the rasterized layer bounds.
    pub height: u32,
    /// Layer opacity in `[0.0, 1.0]` (`0.0` = fully transparent, `1.0` = opaque).
    pub opacity: f64,
}

impl LayerDescriptor {
    /// Creates a new [`LayerDescriptor`].
    pub fn new(
        name: impl Into<String>,
        group: impl Into<String>,
        depth: u32,
        width: u32,
        height: u32,
        opacity: f64,
    ) -> Self {
        Self {
            name: name.into(),
            group: group.into(),
            depth,
            width,
            height,
            opacity,
        }
    }

    /// Returns `true` if the layer has non-zero bounds and valid positive opacity.
    pub fn is_visible(&self) -> bool {
        self.width > 0 && self.height > 0 && self.opacity > 0.0 && self.opacity <= 1.0
    }
}

/// Structured diagnostic report produced by [`lint_manifest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LintReport {
    /// `true` when the manifest is non-empty and contains zero errors.
    pub valid: bool,
    /// Deterministic rig readiness score in `0..=100`.
    pub score: u8,
    /// Blocking issues (invalid names, duplicates, unknown/empty groups, unpaired `_L`/`_R` layers).
    pub errors: Vec<String>,
    /// Non-blocking hygiene and rig-coverage advisories.
    pub warnings: Vec<String>,
    /// Layer counts indexed by normalized group name (always includes all 7 canonical groups).
    pub group_counts: BTreeMap<String, usize>,
}

/// Returns `true` if `group` matches one of the 7 canonical Live2D part groups (case-insensitive).
pub fn is_canonical_group(group: &str) -> bool {
    let normalized = group.trim().to_ascii_lowercase();
    CANONICAL_GROUPS.contains(&normalized.as_str())
}

/// Returns `true` if `name` is non-empty, has no leading/trailing whitespace,
/// and contains only safe PSD/Cubism characters (`A-Z`, `a-z`, `0-9`, `_`, `-`, `.`, space).
pub fn is_valid_layer_name(name: &str) -> bool {
    let trimmed = name.trim();
    if trimmed.is_empty() || trimmed.len() != name.len() {
        return false;
    }
    name.chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | '.' | ' '))
}

/// Finds all unpaired `_L` / `_R` symmetry layer names in `layers`, sorted deterministically.
pub fn find_unpaired_symmetry(layers: &[LayerDescriptor]) -> Vec<String> {
    let mut left_stems = BTreeSet::new();
    let mut right_stems = BTreeSet::new();

    for layer in layers {
        let trimmed = layer.name.trim();
        if let Some(stem) = trimmed.strip_suffix("_L") {
            if !stem.is_empty() {
                left_stems.insert(stem.to_string());
            }
        } else if let Some(stem) = trimmed.strip_suffix("_R") {
            if !stem.is_empty() {
                right_stems.insert(stem.to_string());
            }
        }
    }

    let mut unpaired = Vec::new();
    for stem in left_stems.difference(&right_stems) {
        unpaired.push(format!("{stem}_L"));
    }
    for stem in right_stems.difference(&left_stems) {
        unpaired.push(format!("{stem}_R"));
    }
    unpaired.sort();
    unpaired
}

fn contains_any(haystack: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| haystack.contains(n))
}

fn init_group_counts() -> BTreeMap<String, usize> {
    let mut counts = BTreeMap::new();
    for g in CANONICAL_GROUPS {
        counts.insert(g.to_string(), 0);
    }
    counts
}

/// Lints a Live2D PSD layer manifest and returns a structured [`LintReport`].
pub fn lint_manifest(layers: &[LayerDescriptor]) -> LintReport {
    let mut group_counts = init_group_counts();
    let mut errors = Vec::new();
    let mut warnings = Vec::new();

    if layers.is_empty() {
        errors.push("Layer manifest is empty".to_string());
        return LintReport {
            valid: false,
            score: 0,
            errors,
            warnings,
            group_counts,
        };
    }

    let mut seen_names = BTreeSet::new();
    let mut duplicate_names = BTreeSet::new();
    let mut hygiene_warning_count: usize = 0;

    let mut has_face_base = false;
    let mut eye_layer_count: usize = 0;
    let mut mouth_layer_count: usize = 0;
    let mut hair_layer_count: usize = 0;
    let mut has_hair_front = false;
    let mut has_hair_back = false;
    let mut body_layer_count: usize = 0;

    for (idx, layer) in layers.iter().enumerate() {
        let trimmed_name = layer.name.trim();
        let display_name = if trimmed_name.is_empty() {
            format!("#{idx}")
        } else {
            trimmed_name.to_string()
        };

        // 1. Layer name hygiene & duplicates
        if trimmed_name.is_empty() {
            errors.push(format!("Layer #{idx} has an empty or whitespace-only name"));
        } else {
            if !is_valid_layer_name(&layer.name) {
                errors.push(format!(
                    "Layer \"{display_name}\" contains invalid characters or surrounding whitespace"
                ));
            }
            if trimmed_name == "_L" || trimmed_name == "_R" {
                errors.push(format!(
                    "Symmetry layer \"{trimmed_name}\" is missing a base name before suffix"
                ));
            }
            if !seen_names.insert(trimmed_name.to_string()) {
                duplicate_names.insert(trimmed_name.to_string());
            }
        }

        // 2. Canonical 7-part group check
        let group_lc = layer.group.trim().to_ascii_lowercase();
        if group_lc.is_empty() {
            errors.push(format!("Layer \"{display_name}\" has an empty part group"));
        } else {
            *group_counts.entry(group_lc.clone()).or_insert(0) += 1;
            if !CANONICAL_GROUPS.contains(&group_lc.as_str()) {
                errors.push(format!(
                    "Layer \"{display_name}\" uses unknown part group \"{group_lc}\""
                ));
            }
        }

        // 3. Nesting depth, opacity, and dimensions hygiene
        if layer.depth > MAX_NESTING_DEPTH {
            warnings.push(format!(
                "Excessive nesting depth ({} > {MAX_NESTING_DEPTH}) on layer \"{display_name}\"",
                layer.depth
            ));
            hygiene_warning_count += 1;
        }

        if !(0.0..=1.0).contains(&layer.opacity) {
            errors.push(format!(
                "Out-of-range opacity ({}) on layer \"{display_name}\" (expected 0.0..=1.0)",
                layer.opacity
            ));
        } else if layer.opacity == 0.0 {
            warnings.push(format!("Zero-opacity invisible layer: \"{display_name}\""));
            hygiene_warning_count += 1;
        }

        if layer.width == 0 || layer.height == 0 {
            warnings.push(format!(
                "Zero-dimension layer ({}x{}): \"{display_name}\"",
                layer.width, layer.height
            ));
            hygiene_warning_count += 1;
        }

        // 4. Essential rig layer coverage (visible layers only)
        if layer.is_visible() && !trimmed_name.is_empty() {
            let name_lc = trimmed_name.to_ascii_lowercase();

            if (group_lc == "face" || group_lc == "head")
                && contains_any(&name_lc, &["face", "skin", "head_base"])
            {
                has_face_base = true;
            }

            if group_lc == "eyes"
                || contains_any(&name_lc, &["eye", "iris", "sclera", "pupil", "eyelash"])
            {
                eye_layer_count += 1;
            }

            if group_lc == "mouth" || contains_any(&name_lc, &["mouth", "lip"]) {
                mouth_layer_count += 1;
            }

            if group_lc == "hair"
                || contains_any(&name_lc, &["hair", "bang", "ahoge", "ponytail"])
            {
                hair_layer_count += 1;
                if contains_any(&name_lc, &["front", "bang", "side", "fringe"]) {
                    has_hair_front = true;
                }
                if contains_any(&name_lc, &["back", "rear"]) {
                    has_hair_back = true;
                }
            }

            if group_lc == "body"
                || contains_any(&name_lc, &["body", "torso", "neck", "chest", "outfit", "cloth"])
            {
                body_layer_count += 1;
            }
        }
    }

    for dup in duplicate_names {
        errors.push(format!("Duplicate layer name: \"{dup}\""));
    }

    // 5. Symmetry pairing (_L / _R)
    for unpaired in find_unpaired_symmetry(layers) {
        let counterpart = if let Some(stem) = unpaired.strip_suffix("_L") {
            format!("{stem}_R")
        } else if let Some(stem) = unpaired.strip_suffix("_R") {
            format!("{stem}_L")
        } else {
            continue;
        };
        errors.push(format!(
            "Unpaired symmetry layer: \"{unpaired}\" is missing matching \"{counterpart}\""
        ));
    }

    // 6. Essential rig layer coverage & deterministic score (0..=100)
    let mut coverage_score: i32 = 0;

    if has_face_base {
        coverage_score += 20;
    } else {
        warnings.push("Missing essential rig layer: face base (face/head group)".to_string());
    }

    match eye_layer_count {
        0 => warnings.push("Missing essential rig layers: eyes".to_string()),
        1 => {
            coverage_score += 10;
            warnings.push(
                "Incomplete eye rig: provide paired _L/_R or open/closed/iris eye layers"
                    .to_string(),
            );
        }
        _ => coverage_score += 20,
    }

    match mouth_layer_count {
        0 => warnings.push("Missing essential rig layers: mouth".to_string()),
        1 => {
            coverage_score += 10;
            warnings.push(
                "Incomplete mouth rig: separate open/closed or upper/lower mouth layers recommended"
                    .to_string(),
            );
        }
        _ => coverage_score += 20,
    }

    if hair_layer_count == 0 {
        warnings.push("Missing essential rig layers: hair".to_string());
    } else if has_hair_front && has_hair_back {
        coverage_score += 20;
    } else {
        coverage_score += 10;
        warnings.push(
            "Incomplete hair rig: include both front and back hair layers for head-turn parallax"
                .to_string(),
        );
    }

    if body_layer_count > 0 {
        coverage_score += 20;
    } else {
        warnings.push("Missing essential rig layer: body".to_string());
    }

    let raw_score =
        coverage_score - (errors.len() as i32 * 10) - (hygiene_warning_count as i32 * 3);
    let score = raw_score.clamp(0, 100) as u8;
    let valid = errors.is_empty();

    LintReport {
        valid,
        score,
        errors,
        warnings,
        group_counts,
    }
}

/// Computes the deterministic Live2D rig readiness score (`0..=100`) for `layers`.
pub fn rig_readiness_score(layers: &[LayerDescriptor]) -> u8 {
    lint_manifest(layers).score
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_complete_manifest() -> Vec<LayerDescriptor> {
        vec![
            LayerDescriptor::new("Face_Base", "face", 1, 1024, 1024, 1.0),
            LayerDescriptor::new("Eye_White_L", "eyes", 2, 240, 180, 1.0),
            LayerDescriptor::new("Eye_White_R", "eyes", 2, 240, 180, 1.0),
            LayerDescriptor::new("Iris_L", "eyes", 2, 120, 120, 1.0),
            LayerDescriptor::new("Iris_R", "eyes", 2, 120, 120, 1.0),
            LayerDescriptor::new("Brow_L", "face", 2, 160, 48, 1.0),
            LayerDescriptor::new("Brow_R", "face", 2, 160, 48, 1.0),
            LayerDescriptor::new("Mouth_Open", "mouth", 2, 180, 110, 1.0),
            LayerDescriptor::new("Mouth_Closed", "mouth", 2, 180, 60, 1.0),
            LayerDescriptor::new("Hair_Front", "hair", 1, 1024, 900, 1.0),
            LayerDescriptor::new("Hair_Back", "hair", 1, 1024, 1280, 1.0),
            LayerDescriptor::new("Body_Torso", "body", 1, 1200, 1400, 1.0),
            LayerDescriptor::new("Ribbon_Pin", "accessories", 2, 200, 150, 0.95),
        ]
    }

    #[test]
    fn complete_manifest_scores_100_and_is_valid() {
        let layers = sample_complete_manifest();
        let report = lint_manifest(&layers);
        assert!(report.valid);
        assert_eq!(report.score, 100);
        assert!(report.errors.is_empty());
        assert!(report.warnings.is_empty());
        assert_eq!(report.group_counts.get("eyes"), Some(&4));
        assert_eq!(report.group_counts.get("hair"), Some(&2));
        assert_eq!(report.group_counts.get("head"), Some(&0));
    }

    #[test]
    fn empty_manifest_is_invalid_with_zero_score() {
        let report = lint_manifest(&[]);
        assert!(!report.valid);
        assert_eq!(report.score, 0);
        assert_eq!(report.errors.len(), 1);
    }

    #[test]
    fn detects_unknown_and_empty_groups() {
        assert!(is_canonical_group("Eyes"));
        assert!(!is_canonical_group("background"));
        let mut layers = sample_complete_manifest();
        layers.push(LayerDescriptor::new("BG_Sky", "background", 1, 1920, 1080, 1.0));
        layers.push(LayerDescriptor::new("Loose_Layer", "  ", 1, 200, 200, 1.0));
        let report = lint_manifest(&layers);
        assert!(!report.valid);
        assert!(report.errors.iter().any(|e| e.contains("unknown part group")));
        assert!(report.errors.iter().any(|e| e.contains("empty part group")));
        assert_eq!(report.group_counts.get("background"), Some(&1));
    }

    #[test]
    fn detects_unpaired_symmetry_layers() {
        let mut layers = sample_complete_manifest();
        layers.retain(|l| l.name != "Brow_R");
        layers.push(LayerDescriptor::new("Ear_R", "head", 2, 120, 160, 1.0));
        assert_eq!(find_unpaired_symmetry(&layers), vec!["Brow_L", "Ear_R"]);
        let report = lint_manifest(&layers);
        assert!(!report.valid);
        assert!(report.errors.iter().any(|e| e.contains("\"Brow_L\"") && e.contains("\"Brow_R\"")));
        assert!(report.errors.iter().any(|e| e.contains("\"Ear_R\"") && e.contains("\"Ear_L\"")));
    }

    #[test]
    fn detects_duplicates_invalid_names_and_hygiene_issues() {
        assert!(is_valid_layer_name("Eye_White_L"));
        assert!(!is_valid_layer_name("Face/Base"));
        assert!(!is_valid_layer_name("  "));
        assert!(!is_valid_layer_name(" Leading"));

        let mut layers = sample_complete_manifest();
        layers.push(LayerDescriptor::new("Face_Base", "face", 1, 1024, 1024, 1.0));
        layers.push(LayerDescriptor::new("Bad/Name", "accessories", 5, 0, 100, 0.0));
        let report = lint_manifest(&layers);
        assert!(!report.valid);
        assert!(report.errors.iter().any(|e| e.contains("Duplicate layer name")));
        assert!(report.errors.iter().any(|e| e.contains("invalid characters")));
        assert!(report.warnings.iter().any(|w| w.contains("Excessive nesting depth")));
        assert!(report.warnings.iter().any(|w| w.contains("Zero-opacity")));
        assert!(report.warnings.iter().any(|w| w.contains("Zero-dimension")));
        assert!(report.score < 80);
    }

    #[test]
    fn partial_rig_coverage_reduces_score_deterministically() {
        let minimal = vec![
            LayerDescriptor::new("Face_Base", "face", 1, 1024, 1024, 1.0),
            LayerDescriptor::new("Mouth", "mouth", 1, 180, 80, 1.0),
            LayerDescriptor::new("Hair_Front", "hair", 1, 1024, 900, 1.0),
        ];
        let report = lint_manifest(&minimal);
        assert!(report.valid);
        // face(20) + eyes(0) + mouth(10) + hair(10) + body(0) = 40
        assert_eq!(report.score, 40);
        assert_eq!(rig_readiness_score(&minimal), 40);
    }
}
