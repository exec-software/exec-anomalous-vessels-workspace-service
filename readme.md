# anomalous-vessels-workspace-service

Desktop workspace and Uniscreen guest service. This unit mounts at `vessels/workspace-service` in
[Anomalous](https://github.com/exec-software/exec-anomalous).

## Build and test

Run `./setup.sh --components` in the Anomalous root to fetch the reviewed
revisions. The root supplies the workspace, toolchain selection and integration
targets. Follow its prerequisites for the selected target. To try local changes,
edit the mounted checkout and run these commands from this unit's directory.

```sh
../../djinn run -- workspace-image
../../djinn run -- workspace-smoke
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
