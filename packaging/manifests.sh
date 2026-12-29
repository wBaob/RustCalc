#!/usr/bin/env bash
# Writes a Scoop manifest and winget manifests for one release into a folder.
# Usage: packaging/manifests.sh VERSION ZIP_SHA256 OUTPUT_DIR
# The release workflow attaches the results to the GitHub release, and once
# their tokens are set up it submits them, as docs/publishing.md describes.
set -euo pipefail
version="$1"
hash="$2"
out="$3"
repo="https://github.com/wBaob/RustCalc"
zip="RustCalc-$version.zip"
url="$repo/releases/download/v$version/$zip"
mkdir -p "$out/winget"

cat > "$out/rustcalc.json" <<JSON
{
    "version": "$version",
    "description": "Calculator with exact decimals, graphing, programmer, date and unit modes",
    "homepage": "$repo",
    "license": "MIT",
    "architecture": {
        "64bit": {
            "url": "$url",
            "hash": "$hash"
        }
    },
    "extract_dir": "RustCalc",
    "bin": [
        ["RustCalc-CLI.exe", "rustcalc"]
    ],
    "shortcuts": [
        ["RustCalc.exe", "RustCalc"]
    ],
    "checkver": "github",
    "autoupdate": {
        "architecture": {
            "64bit": {
                "url": "$repo/releases/download/v\$version/RustCalc-\$version.zip"
            }
        }
    }
}
JSON

id="wBaob.RustCalc"
cat > "$out/winget/$id.yaml" <<YAML
PackageIdentifier: $id
PackageVersion: $version
DefaultLocale: en-US
ManifestType: version
ManifestVersion: 1.6.0
YAML

cat > "$out/winget/$id.installer.yaml" <<YAML
PackageIdentifier: $id
PackageVersion: $version
InstallerType: zip
NestedInstallerType: portable
NestedInstallerFiles:
  - RelativeFilePath: RustCalc\\RustCalc.exe
    PortableCommandAlias: rustcalc-gui
  - RelativeFilePath: RustCalc\\RustCalc-CLI.exe
    PortableCommandAlias: rustcalc
Installers:
  - Architecture: x64
    InstallerUrl: $url
    InstallerSha256: ${hash^^}
ManifestType: installer
ManifestVersion: 1.6.0
YAML

cat > "$out/winget/$id.locale.en-US.yaml" <<YAML
PackageIdentifier: $id
PackageVersion: $version
PackageLocale: en-US
Publisher: wBaob
PublisherUrl: https://github.com/wBaob
PackageName: RustCalc
PackageUrl: $repo
License: MIT
LicenseUrl: $repo/blob/main/LICENSE
ShortDescription: Calculator with exact decimals, graphing, programmer, date and unit modes
ReleaseNotesUrl: $repo/releases/tag/v$version
ManifestType: defaultLocale
ManifestVersion: 1.6.0
YAML
