# Jellyscope

Browser viewer for JWST jellyfish-galaxy datacubes. A Rust CLI bakes NIRCam
FITS cubes into static f32 planes; a Rust→WASM WebGL viewer renders them
client-side with pan, zoom, filter/RGB switching, and clump overlays. No server
at runtime — the baked output is a static site.

This is a rewrite of the Python/FastAPI [jellyscope]. The image stretch and RGB
math is ported 1:1 into `jelly-core` and pinned by golden tests against the
original; the bake CLI preserves raw flux and derives manifest geometry.

## Layout

    crates/bake     native CLI: FITS + clump CSVs -> dist/ f32 planes + manifest.json
    crates/viewer   cdylib compiled to WASM: WebGL2 rendering + camera
    web             HTML/CSS/JS shell that drives the viewer (no framework)

## Prerequisites

- Rust stable with the `wasm32-unknown-unknown` target
- [`wasm-bindgen` CLI] at 0.2.100 (`cargo install wasm-bindgen-cli --version 0.2.100`)
- [`just`]
- A Python 3 for `just serve` (only `http.server`)
- GitHub CLI (`gh`) authenticated with read access to the private `jelly-clumps`
  repository for `just fetch-data`

## Build and run

    just fetch-data # download the final paper sample pinned in .data-source.json
    just build      # bake data/ -> dist/ and package the WASM viewer into web/pkg/
    just serve      # static file server on :8000
    # open http://localhost:8000/web/index.html

The final sample contains J1–J15 and 867 clumps. `just fetch-data` downloads
`catalog/clumps.csv`, `catalog/galaxies.csv`, the masks and both NIRCam SW
cubes per galaxy into `data/`, verifying each Git blob checksum. The normal
and F200W PSF-matched cubes share the detection grid (0.02 arcsec/pixel).
Names and cluster membership come from the catalogue and mask metadata.
Change the commit in `.data-source.json` to import a newer source revision.

The legacy dataset layout is also supported: each dataset directory holds
`cut_datacube_nircam*.fits`, `clumps_properties.csv` and `clumps_pixels.csv`.

## Development

    just check          # fmt + clippy (-D warnings) + tests — the gate
    just bake DATA DIST # bake only
    just build-viewer   # (re)build web/pkg from the viewer crate
    just wasm           # check the viewer still compiles to wasm

## How it works

`bake` reads each cube and writes raw little-endian f32 flux planes, a
pixel→clump-id grid, clump metadata, and a `manifest.json`. Paper footprints
retain their exact GeoJSON rings, including holes and disconnected regions;
pixel assignments must match each mask's area. Published RA/Dec and SED
medians are copied directly: log mass, age in Myr, metallicity in solar units,
V-band attenuation in mag, log SFR and log sSFR (including upper-limit flags).
The viewer widens
the planes to f64, applies the live `log`/`asinh` stretch or RGB composite, and
uploads the resulting RGBA image to WebGL2. Pan/zoom is a matrix uniform, so no
data is re-fetched while navigating. Clump boundaries are drawn as line
overlays; clicking maps the cursor to a pixel and looks up the clump in the grid.

The raw f64 is not shipped: f32 planes are widened to f64 before display math.
Stretch constants are fixed in `jelly-core`; the Lupton RGB Q value is live in
the viewer. See [`docs/clump-data-calculations.tex`](docs/clump-data-calculations.tex)
for the formulas and units.

`just data-archive` produces `dist.tar.gz` for the existing Pages release
workflow. Publishing updated data requires uploading that asset to a release
and setting `.data-version` to its tag; `.data-source.json` pins the input
revision and `dist/source.json` records the provenance of the baked data.

## License

MIT

[jellyscope]: https://huggingface.co/spaces/EAT-Prototypes/jellyscope
[`wasm-bindgen` CLI]: https://rustwasm.github.io/wasm-bindgen/
[`just`]: https://just.systems/
