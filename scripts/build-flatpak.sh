#!/usr/bin/env bash
set -euo pipefail

# Multi-architecture Flatpak build, install, and bundle helper for Culhalik (x86_64 & aarch64 / arm64)

APP_ID="io.github.oerisen.Culhalik"
VERSION="0.1.0"
RUNTIME_VER="50"
RUST_EXT_VER="25.08"

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(cd "${SCRIPT_DIR}/.." && pwd)"

normalize_arch() {
  case "$1" in
    x86_64|amd64) echo "x86_64" ;;
    aarch64|arm64) echo "aarch64" ;;
    *)
      echo "Error: Unsupported architecture '$1'. Supported values: x86_64, aarch64 (arm64)." >&2
      exit 1
      ;;
  esac
}

ARCH="$(normalize_arch "$(uname -m)")"
HOST_ARCH="${ARCH}"
MANIFEST="${PROJECT_ROOT}/build-aux/io.github.oerisen.Culhalik.json"
DO_INSTALL=false
DO_BUNDLE=false
DO_CLEAN=true

usage() {
  cat <<EOF
Usage: $(basename "$0") [OPTIONS]

Build Culhalik as a GNOME ${RUNTIME_VER} Flatpak for x86_64 or aarch64 (arm64).

Options:
  --arch ARCH     Target architecture: x86_64 or aarch64 / arm64 (default: host ${HOST_ARCH})
  --bundled       Use strict offline Flathub manifest (io.github.oerisen.Culhalik.Bundled.json)
  --install       Install the built Flatpak into the current user's Flatpak installation
  --bundle        Export a standalone .flatpak bundle (${APP_ID}-${VERSION}-<arch>.flatpak)
  --no-clean      Reuse existing build directory without --force-clean
  -h, --help      Show this help message

Examples:
  $(basename "$0") --install
  $(basename "$0") --arch aarch64 --bundled --bundle
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --arch)
      shift
      [[ $# -gt 0 ]] || { echo "Error: --arch requires a value." >&2; exit 1; }
      ARCH="$(normalize_arch "$1")"
      ;;
    --arch=*)
      ARCH="$(normalize_arch "${1#*=}")"
      ;;
    --bundled)
      MANIFEST="${PROJECT_ROOT}/build-aux/io.github.oerisen.Culhalik.Bundled.json"
      ;;
    --install)
      DO_INSTALL=true
      ;;
    --bundle)
      DO_BUNDLE=true
      ;;
    --no-clean)
      DO_CLEAN=false
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "Error: Unknown option '$1'." >&2
      usage >&2
      exit 1
      ;;
  esac
  shift
done

for cmd in flatpak flatpak-builder; do
  if ! command -v "${cmd}" >/dev/null 2>&1; then
    echo "Error: Required command '${cmd}' not found in PATH." >&2
    exit 1
  fi
done

if [[ "${ARCH}" != "${HOST_ARCH}" ]]; then
  echo "Note: Cross-architecture Flatpak build requested (host=${HOST_ARCH} -> target=${ARCH})."
  echo "      Ensure qemu-user-static / binfmt_misc and the ${ARCH} GNOME SDK are installed."
fi

# Verify target-arch GNOME Platform, SDK, and Rust extension availability
MISSING_REFS=()
for ref in \
  "org.gnome.Platform/${ARCH}/${RUNTIME_VER}" \
  "org.gnome.Sdk/${ARCH}/${RUNTIME_VER}" \
  "org.freedesktop.Sdk.Extension.rust-stable/${ARCH}/${RUST_EXT_VER}"; do
  if ! flatpak info "${ref}" >/dev/null 2>&1; then
    MISSING_REFS+=("${ref}")
  fi
done

if [[ ${#MISSING_REFS[@]} -gt 0 ]]; then
  echo "Missing Flatpak runtime/SDK components for architecture '${ARCH}':" >&2
  for r in "${MISSING_REFS[@]}"; do
    echo "  - ${r}" >&2
  done
  echo "" >&2
  echo "Install them with:" >&2
  echo "  flatpak install flathub --arch=${ARCH} org.gnome.Platform//${RUNTIME_VER} org.gnome.Sdk//${RUNTIME_VER} org.freedesktop.Sdk.Extension.rust-stable//${RUST_EXT_VER}" >&2
  exit 1
fi

BUILD_DIR="${PROJECT_ROOT}/build-dir-${ARCH}"
REPO_DIR="${PROJECT_ROOT}/flatpak-repo"

BUILDER_ARGS=(
  "--arch=${ARCH}"
  "--repo=${REPO_DIR}"
)

if [[ "${DO_CLEAN}" == true ]]; then
  BUILDER_ARGS+=("--force-clean")
fi
if [[ "${DO_INSTALL}" == true ]]; then
  BUILDER_ARGS+=("--user" "--install")
fi

echo "==> Building ${APP_ID} (${ARCH}) using $(basename "${MANIFEST}")"
flatpak-builder "${BUILDER_ARGS[@]}" "${BUILD_DIR}" "${MANIFEST}"

if [[ "${DO_BUNDLE}" == true ]]; then
  BUNDLE_OUT="${PROJECT_ROOT}/${APP_ID}-${VERSION}-${ARCH}.flatpak"
  echo "==> Exporting single-file bundle: ${BUNDLE_OUT}"
  flatpak build-bundle \
    --arch="${ARCH}" \
    "${REPO_DIR}" \
    "${BUNDLE_OUT}" \
    "${APP_ID}"
  echo "Done: ${BUNDLE_OUT}"
else
  echo "Done: Flatpak build completed for ${ARCH} (repo: ${REPO_DIR})."
fi
