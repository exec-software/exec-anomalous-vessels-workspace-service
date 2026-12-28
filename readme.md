# Anomalous workspace service

This pre-alpha service presents the desktop workspace and the Ny Uniscreen
guest in [Anomalous](https://github.com/exec-software/exec-anomalous).
The guest composites its scene on the CPU and sends RGB rows to the kernel.
The service mounts at `vessels/workspace-service`.

## Compare a hosted renderer

On Linux, a renderer can include [the raster module](src/uniscreen_raster.rs)
and use `composition::visit` to read each command and its layer in paint
order. The return value identifies the first group after a backdrop blur,
if active. Use `glyph_coverage` for clipped glyph rows in units of 1/16,000
of a pixel and `gradient_roots` for the Q15 distance table. Compare the
result with `composition::rows` on the same commands.

The [host interface](docs/adr/0001-share-uniscreen-raster-inputs.md)
requires no GPU access. Run its tests from a standalone checkout using
the [Anomalous Rust toolchain](https://github.com/exec-software/exec-anomalous/blob/main/rust-toolchain.toml).

```sh
mkdir -p target
rustc --edition 2024 --test -D warnings src/uniscreen_raster.rs -o target/raster-tests
target/raster-tests
```

## Build and test

Run `./setup.sh --components` in the Anomalous root to fetch the reviewed
revisions. The root supplies the workspace, toolchain selection and integration
targets. Make changes in a standalone clone. To verify a reviewed revision,
select its commit in the Anomalous source inventory and mount, then run the
following commands from the mounted directory.

```sh
../../djinn run -- workspace-image
../../djinn run -- workspace-smoke
../../djinn run -- uniscreen-render-smoke
```

## Package the source

Use the [Execute Starter Kit](https://github.com/exec-software/exec/blob/b1544f1ca078d34c90cca51ac9e07c5f2b9795e1/docs/projects.md)
with `KIT` set to its absolute checkout path. Inspection, checking and
source packaging work in a standalone clone. The build and test recipes
use the commands above.

```sh
"$KIT/.execute/djinn.an" inspect --project "$PWD"
"$KIT/.execute/djinn.an" check --project "$PWD"
"$KIT/.execute/djinn.an" package --project "$PWD"
```

The initial commit preserves the exact [original source tree](https://github.com/exec-software/exec-anomalous/tree/bf6f6efb24af3ba1030d6426e3b54ba278bbeab0/vessels/anomalous-workspace-service).
Earlier changes remain in the [Anomalous history](https://github.com/exec-software/exec-anomalous/commits/bf6f6efb24af3ba1030d6426e3b54ba278bbeab0/vessels/anomalous-workspace-service).

The [outline subset and its license](src/uniscreen_outlines.md) accompany the desktop service.
