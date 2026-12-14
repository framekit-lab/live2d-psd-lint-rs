# live2d-psd-lint

Zero-dependency Rust library for validating Live2D Cubism PSD layer manifests before rigging: canonical 7-part group checks, `_L` / `_R` anatomical symmetry pairing, essential rig layer coverage scoring, and PSD hygiene diagnostics.

## Features

- **Canonical 7-part Live2D group validation**: verifies layer groups against `head`, `face`, `eyes`, `mouth`, `hair`, `body`, and `accessories`, flagging empty or unknown groups.
- **Symmetry suffix pairing (`_L` / `_R`)**: checks that paired anatomical layers such as `Eye_L` / `Eye_R` and `Brow_L` / `Brow_R` have matching counterparts.
- **Essential rig coverage & score (0–100)**: evaluates visible face base, eyes, mouth, front/back hair, and body layers to compute a deterministic `rig_readiness_score`.
- **Hygiene diagnostics**: detects duplicate layer names, invalid characters or whitespace-only names, excessive nesting depth (`> 4`), zero-opacity invisible layers, and zero-dimension layers.

## Usage

```rust
use live2d_psd_lint::{LayerDescriptor, lint_manifest};

let layers = vec![
    LayerDescriptor::new("Face_Base", "face", 1, 1024, 1024, 1.0),
    LayerDescriptor::new("Eye_L", "eyes", 2, 256, 256, 1.0),
    LayerDescriptor::new("Eye_R", "eyes", 2, 256, 256, 1.0),
    LayerDescriptor::new("Mouth_Open", "mouth", 2, 180, 120, 1.0),
    LayerDescriptor::new("Mouth_Closed", "mouth", 2, 180, 80, 1.0),
    LayerDescriptor::new("Hair_Front", "hair", 1, 1024, 900, 1.0),
    LayerDescriptor::new("Hair_Back", "hair", 1, 1024, 1200, 1.0),
    LayerDescriptor::new("Body_Torso", "body", 1, 1200, 1400, 1.0),
];

let report = lint_manifest(&layers);
assert!(report.valid);
assert_eq!(report.score, 100);
```

## Online References

- Automated 17-layer Live2D PSD splitting tool: [Live2D Layer Splitter](https://makevtuber.com/live2d-layer-splitter)
- Online 2D VTuber character studio: [MakeVTuber](https://makevtuber.com/)

## License

MIT License — see [LICENSE](LICENSE).
