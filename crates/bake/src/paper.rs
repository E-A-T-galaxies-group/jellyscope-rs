//! The final paper catalogue and exact `GeoJSON` footprints on the SW cube grid.

use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::clumps::{ClumpError, ClumpProperties};

pub type Ring = Vec<[f64; 2]>;
pub type Polygons = Vec<Vec<Ring>>;

/// Keep the published column names and units; no SED quantity is re-derived.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct PaperProperties {
    #[serde(rename = "ID")]
    pub identifier: String,
    #[serde(rename = "Galaxy")]
    pub galaxy: String,
    // Only cross-checked against the mask; not part of the published manifest.
    #[serde(rename = "Galaxy_internal", skip_serializing)]
    pub internal_name: String,
    #[serde(rename = "Cluster")]
    pub cluster: String,
    pub clump_id: i64,
    #[serde(rename = "RA")]
    pub ra: f64,
    #[serde(rename = "Dec")]
    pub dec: f64,
    #[serde(rename = "Component", alias = "component")]
    pub component: String,
    #[serde(rename = "logM_50")]
    pub log_mass: Option<f64>,
    #[serde(rename = "Age_50", alias = "age_50")]
    pub age_myr: Option<f64>,
    #[serde(rename = "Z_50")]
    pub metallicity_solar: Option<f64>,
    #[serde(rename = "Av_50", alias = "AV_50")]
    pub av_mag: Option<f64>,
    #[serde(rename = "logSFR_50")]
    pub log_sfr: Option<f64>,
    #[serde(rename = "logsSFR_50", alias = "logsSFR")]
    pub log_ssfr: Option<f64>,
    #[serde(rename = "l_logSFR", default)]
    pub sfr_limit: String,
    #[serde(rename = "l_logsSFR", default)]
    pub ssfr_limit: String,
}

#[derive(Deserialize)]
struct FeatureCollection {
    #[serde(rename = "type")]
    kind: String,
    features: Vec<Feature>,
}

#[derive(Deserialize)]
struct Feature {
    properties: MaskProperties,
    geometry: Geometry,
}

#[derive(Deserialize)]
struct MaskProperties {
    #[serde(flatten)]
    shape: ClumpProperties,
    #[serde(rename = "ID")]
    identifier: String,
    #[serde(rename = "Galaxy")]
    galaxy: String,
    #[serde(rename = "Galaxy_internal")]
    internal_name: String,
    #[serde(rename = "Cluster")]
    cluster: String,
}

#[derive(Deserialize)]
#[serde(tag = "type")]
enum Geometry {
    Polygon { coordinates: Vec<Ring> },
    MultiPolygon { coordinates: Polygons },
}

impl Geometry {
    fn into_polygons(self) -> Polygons {
        match self {
            Self::Polygon { coordinates } => vec![coordinates],
            Self::MultiPolygon { coordinates } => coordinates,
        }
    }
}

fn well_formed(polygons: &Polygons) -> bool {
    !polygons.is_empty()
        && polygons.iter().all(|polygon| {
            !polygon.is_empty()
                && polygon.iter().all(|ring| {
                    ring.len() >= 4
                        && ring.first() == ring.last()
                        && ring.iter().flatten().all(|v| v.is_finite())
                })
        })
}

#[derive(Deserialize)]
struct SkyCollection {
    features: Vec<SkyFeature>,
}

#[derive(Deserialize)]
struct SkyFeature {
    properties: SkyProperties,
    geometry: Geometry,
}

#[derive(Deserialize)]
struct SkyProperties {
    #[serde(rename = "ID")]
    identifier: String,
    clump_id: i64,
}

pub struct Catalog {
    pub props: BTreeMap<i64, ClumpProperties>,
    pub grid: Vec<i32>,
    pub paper: BTreeMap<i64, PaperProperties>,
    pub polygons: BTreeMap<i64, Polygons>,
    /// The same footprints in RA/Dec degrees (ring-for-ring, vertex-for-vertex).
    pub sky_polygons: BTreeMap<i64, Polygons>,
    pub overlaps: BTreeMap<usize, Vec<i32>>,
}

fn invalid(path: &Path, message: impl Into<String>) -> ClumpError {
    ClumpError::InvalidPaper {
        path: path.display().to_string(),
        message: message.into(),
    }
}

pub fn load(root: &Path, galaxy: &str, nx: usize, ny: usize) -> Result<Catalog, ClumpError> {
    let paper = read_paper(root, galaxy)?;
    let path = root.join(format!("masks/clumps_{galaxy}_pixels.geojson"));
    let text = std::fs::read_to_string(&path).map_err(|source| ClumpError::Read {
        path: path.display().to_string(),
        source,
    })?;
    let collection: FeatureCollection =
        serde_json::from_str(&text).map_err(|e| invalid(&path, e.to_string()))?;
    if collection.kind != "FeatureCollection" {
        return Err(invalid(&path, "expected FeatureCollection"));
    }
    let mut catalog = Catalog {
        props: BTreeMap::new(),
        grid: vec![-1; nx * ny],
        paper,
        polygons: BTreeMap::new(),
        sky_polygons: BTreeMap::new(),
        overlaps: BTreeMap::new(),
    };
    for feature in collection.features {
        add_feature(&mut catalog, feature, &path, nx, ny)?;
    }
    if catalog.props.len() != catalog.paper.len() {
        return Err(invalid(&path, "catalogue clumps missing masks"));
    }
    catalog.sky_polygons = read_sky(root, galaxy, &catalog)?;
    Ok(catalog)
}

/// Sky footprints must mirror the pixel masks exactly: same clumps, same rings.
fn read_sky(
    root: &Path,
    galaxy: &str,
    catalog: &Catalog,
) -> Result<BTreeMap<i64, Polygons>, ClumpError> {
    let path = root.join(format!("masks/clumps_{galaxy}_sky.geojson"));
    let text = std::fs::read_to_string(&path).map_err(|source| ClumpError::Read {
        path: path.display().to_string(),
        source,
    })?;
    let collection: SkyCollection =
        serde_json::from_str(&text).map_err(|e| invalid(&path, e.to_string()))?;
    let mut sky = BTreeMap::new();
    for feature in collection.features {
        let id = feature.properties.clump_id;
        let polygons = feature.geometry.into_polygons();
        let (Some(pixels), Some(paper)) = (catalog.polygons.get(&id), catalog.paper.get(&id))
        else {
            return Err(invalid(
                &path,
                format!("sky mask {id} absent from pixel masks"),
            ));
        };
        let same_shape = polygons.len() == pixels.len()
            && polygons.iter().zip(pixels).all(|(a, b)| {
                a.len() == b.len() && a.iter().zip(b).all(|(ra, rb)| ra.len() == rb.len())
            });
        let in_range = polygons
            .iter()
            .flatten()
            .flatten()
            .all(|&[ra, dec]| (0.0..=360.0).contains(&ra) && (-90.0..=90.0).contains(&dec));
        if feature.properties.identifier != paper.identifier
            || !well_formed(&polygons)
            || !same_shape
            || !in_range
        {
            return Err(invalid(
                &path,
                format!("sky mask {id} inconsistent with pixel mask"),
            ));
        }
        if sky.insert(id, polygons).is_some() {
            return Err(invalid(&path, format!("duplicate sky mask {id}")));
        }
    }
    if sky.len() != catalog.polygons.len() {
        return Err(invalid(&path, "sky masks missing for some clumps"));
    }
    Ok(sky)
}

fn read_paper(root: &Path, galaxy: &str) -> Result<BTreeMap<i64, PaperProperties>, ClumpError> {
    let csv_path = root.join("catalog/clumps.csv");
    let mut reader =
        csv::Reader::from_path(&csv_path).map_err(|e| invalid(&csv_path, e.to_string()))?;
    let mut paper = BTreeMap::new();
    for row in reader.deserialize::<PaperProperties>() {
        let p = row.map_err(|e| invalid(&csv_path, e.to_string()))?;
        if p.galaxy != galaxy {
            continue;
        }
        if !p.ra.is_finite()
            || !p.dec.is_finite()
            || !matches!(p.component.as_str(), "disk" | "tail")
        {
            return Err(invalid(
                &csv_path,
                format!("invalid coordinates/component for {}", p.identifier),
            ));
        }
        let id = p.clump_id;
        if paper.insert(id, p).is_some() {
            return Err(invalid(&csv_path, format!("duplicate clump {galaxy}/{id}")));
        }
    }
    if paper.is_empty() {
        return Err(invalid(&csv_path, format!("no clumps for {galaxy}")));
    }
    Ok(paper)
}

fn add_feature(
    catalog: &mut Catalog,
    feature: Feature,
    path: &Path,
    nx: usize,
    ny: usize,
) -> Result<(), ClumpError> {
    let mask = feature.properties;
    let id = mask.shape.clump_id;
    if catalog.props.contains_key(&id) {
        return Err(invalid(path, format!("duplicate mask {id}")));
    }
    let Some(p) = catalog.paper.get(&id) else {
        return Err(invalid(path, format!("mask {id} absent from catalogue")));
    };
    if mask.identifier != p.identifier
        || mask.galaxy != p.galaxy
        || mask.internal_name != p.internal_name
        || mask.cluster != p.cluster
        || mask.shape.component != p.component
    {
        return Err(invalid(
            path,
            format!("mask/catalogue identity mismatch for {id}"),
        ));
    }
    let polygons = feature.geometry.into_polygons();
    if !well_formed(&polygons) {
        return Err(invalid(path, format!("invalid polygon for {id}")));
    }
    let grid_id = i32::try_from(id)
        .ok()
        .filter(|&v| v >= 0)
        .ok_or_else(|| invalid(path, "clump ID outside i32 range"))?;
    let pixels = rasterize(&polygons, nx, ny);
    if i64::try_from(pixels.len()).ok() != Some(mask.shape.area_pix) {
        return Err(invalid(
            path,
            format!(
                "mask {id}: rasterized {} pixels, expected {} (check cube grid)",
                pixels.len(),
                mask.shape.area_pix
            ),
        ));
    }
    for pixel in pixels {
        let previous = catalog.grid[pixel];
        if previous == -1 {
            catalog.grid[pixel] = grid_id;
        } else {
            let ids = catalog
                .overlaps
                .entry(pixel)
                .or_insert_with(|| vec![previous]);
            ids.push(grid_id);
            ids.sort_unstable();
            catalog.grid[pixel] = previous.min(grid_id);
        }
    }
    if catalog.props.insert(id, mask.shape).is_some() {
        return Err(invalid(path, format!("duplicate mask {id}")));
    }
    catalog.polygons.insert(id, polygons);
    Ok(())
}

fn in_ring(x: f64, y: f64, ring: &Ring) -> bool {
    ring.windows(2).fold(false, |inside, edge| {
        let ([ax, ay], [bx, by]) = (edge[0], edge[1]);
        inside ^ ((ay > y) != (by > y) && x < (bx - ax) * (y - ay) / (by - ay) + ax)
    })
}

// Sample integer pixel centres. Outer rings contain pixels; inner rings are holes.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    clippy::cast_precision_loss
)]
fn rasterize(polygons: &Polygons, nx: usize, ny: usize) -> Vec<usize> {
    let vertices: Vec<_> = polygons.iter().flatten().flatten().collect();
    let bound = |axis, maximum| {
        let lo = vertices
            .iter()
            .map(|p| p[axis])
            .fold(f64::INFINITY, f64::min)
            .ceil()
            .max(0.0) as usize;
        let hi = vertices
            .iter()
            .map(|p| p[axis])
            .fold(f64::NEG_INFINITY, f64::max)
            .floor()
            .max(0.0) as usize;
        (lo.min(maximum), (hi + 1).min(maximum))
    };
    let (xlo, xhi) = bound(0, nx);
    let (ylo, yhi) = bound(1, ny);
    let mut pixels = Vec::new();
    for y in ylo..yhi {
        for x in xlo..xhi {
            if polygons.iter().any(|p| {
                in_ring(x as f64, y as f64, &p[0])
                    && !p[1..].iter().any(|hole| in_ring(x as f64, y as f64, hole))
            }) {
                pixels.push(y * nx + x);
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlapping_pixels_keep_all_clump_ids() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/paper");
        let mut catalog = load(&root, "J1", 2, 2).unwrap();
        let mut p = catalog.paper[&5].clone();
        p.clump_id = 6;
        p.identifier = "J1-006".into();
        catalog.paper.insert(6, p);
        let collection: FeatureCollection = serde_json::from_str(
            &std::fs::read_to_string(root.join("masks/clumps_J1_pixels.geojson")).unwrap(),
        )
        .unwrap();
        let mut feature = collection.features.into_iter().next().unwrap();
        feature.properties.shape.clump_id = 6;
        feature.properties.identifier = "J1-006".into();
        add_feature(&mut catalog, feature, &root, 2, 2).unwrap();
        assert_eq!(catalog.grid, vec![5, 5, 5, -1]);
        assert_eq!(catalog.overlaps.len(), 3);
        assert_eq!(catalog.overlaps[&0], vec![5, 6]);
        assert_eq!(catalog.props.len(), 2);
    }

    #[test]
    fn loads_published_values_and_rejects_inconsistent_masks() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/paper");
        let mut catalog = load(&root, "J1", 2, 2).unwrap();
        assert_eq!(catalog.paper.len(), 1, "clump IDs are scoped to the galaxy");
        let p = &catalog.paper[&5];
        assert_eq!(p.identifier, "J1-005");
        assert_eq!(p.ra.to_bits(), 11.123_456_7_f64.to_bits());
        assert_eq!(p.log_mass, Some(6.25));
        assert_eq!(p.age_myr, Some(101.094));
        assert_eq!(p.log_sfr, Some(-6.0));
        assert_eq!(p.sfr_limit, "<");
        assert_eq!(catalog.grid, vec![5, 5, 5, -1]);
        assert_eq!(catalog.polygons[&5][0][0].len(), 7, "exact concave ring");
        assert_eq!(
            catalog.sky_polygons[&5][0][0].len(),
            7,
            "sky mirrors pixels"
        );
        assert!(load(&root, "J1", 1, 1).is_err(), "wrong cube crop");
        let mut feature: Feature = serde_json::from_str::<FeatureCollection>(
            &std::fs::read_to_string(root.join("masks/clumps_J1_pixels.geojson")).unwrap(),
        )
        .unwrap()
        .features
        .remove(0);
        feature.properties.identifier = "J1-099".into();
        assert!(
            add_feature(&mut catalog, feature, &root, 2, 2).is_err(),
            "identity mismatch"
        );
    }

    #[test]
    fn raster_preserves_concavity_holes_and_disconnected_regions() {
        let polygons = vec![
            vec![
                vec![
                    [-0.5, -0.5],
                    [3.5, -0.5],
                    [3.5, 1.5],
                    [1.5, 1.5],
                    [1.5, 3.5],
                    [-0.5, 3.5],
                    [-0.5, -0.5],
                ],
                vec![[0.5, 0.5], [1.5, 0.5], [1.5, 1.5], [0.5, 1.5], [0.5, 0.5]],
            ],
            vec![vec![
                [4.5, 4.5],
                [5.5, 4.5],
                [5.5, 5.5],
                [4.5, 5.5],
                [4.5, 4.5],
            ]],
        ];
        let pixels = rasterize(&polygons, 6, 6);
        assert_eq!(pixels.len(), 12);
        assert!(pixels.contains(&0));
        assert!(!pixels.contains(&7), "hole");
        assert!(!pixels.contains(&14), "concavity");
        assert!(pixels.contains(&35), "disconnected part");
        assert_eq!(rasterize(&polygons, 2, 2), vec![0, 1, 2]);
    }
}
