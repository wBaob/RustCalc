# Package managers

The release workflow can publish each new version to winget and Scoop. Each part starts working once its secret is set, and is skipped until then. These steps are for the repository owner: they create accounts, accept terms and open pull requests under the owner's name.

## winget

Every Release run keeps the winget and Scoop manifests as its **package-manifests** artifact, on the run's page under Actions.

1. Submit the first version by hand: fork [microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) to the owner's account, add the three files from the `winget` folder of that artifact under `manifests/w/wBaob/RustCalc/VERSION/`, and open a pull request. Alternatively run `wingetcreate submit` or `komac` on Windows. Microsoft's bots validate the package; a reviewer merges it.
2. Create a classic personal access token with the `public_repo` scope (fine-grained tokens don't work with the action), and save it as the `WINGET_TOKEN` secret.

From the next release on, the **Submit to winget** job opens the pull request for each new version from that fork. Then `winget install wBaob.RustCalc` installs RustCalc.

## Scoop

Scoop installs from buckets, which are Git repositories with manifests.

1. Create a public repository named `scoop-bucket` in the owner's account, with an empty `bucket` folder (a README is enough to start).
2. Create a fine-grained personal access token with **Contents: read and write** on that repository only, and save it as the `SCOOP_BUCKET_TOKEN` secret.
3. Put `rustcalc.json` from the latest Release run's package-manifests artifact into `bucket/` once, or wait for the next release.

The **Update the Scoop bucket** job then commits the manifest for each release. Users install with:

```
scoop bucket add rustcalc https://github.com/wBaob/scoop-bucket
scoop install rustcalc
```
