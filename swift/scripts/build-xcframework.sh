#!/usr/bin/env bash
set -euo pipefail

# Builds WurdaFFI.xcframework across iOS, iOS Simulator, macOS, watchOS, and
# watchOS Simulator, runs uniffi-bindgen for Swift, strips debug symbols from
# staging copies of every staticlib, zips the XCFramework, and prints its byte
# size and SwiftPM SHA-256 checksum.
#
# Set WURDA_XCFRAMEWORK_TARGETS (space- or comma-separated) to build a subset
# of targets for lighter CI checks. When unset or empty, all 7 targets are built
# identically to release builds.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SWIFT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${SWIFT_DIR}/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
OUT_DIR="${1:-${TARGET_DIR}/xcframework}"

export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
export WATCHOS_DEPLOYMENT_TARGET="${WATCHOS_DEPLOYMENT_TARGET:-27.0}"

ALL_TARGETS=(
  "aarch64-apple-ios"
  "aarch64-apple-ios-sim"
  "x86_64-apple-ios"
  "aarch64-apple-darwin"
  "x86_64-apple-darwin"
  "aarch64-apple-watchos"
  "aarch64-apple-watchos-sim"
)

is_known_target() {
  local needle="$1"
  local t
  for t in "${ALL_TARGETS[@]}"; do
    if [[ "${t}" == "${needle}" ]]; then
      return 0
    fi
  done
  return 1
}

TARGETS=()
if [[ -n "${WURDA_XCFRAMEWORK_TARGETS:-}" ]]; then
  RAW_TARGETS="${WURDA_XCFRAMEWORK_TARGETS//,/ }"
  read -r -a CANDIDATES <<< "${RAW_TARGETS}"
  for candidate in "${CANDIDATES[@]}"; do
    [[ -z "${candidate}" ]] && continue
    if ! is_known_target "${candidate}"; then
      echo "ERROR: unknown target '${candidate}' in WURDA_XCFRAMEWORK_TARGETS" >&2
      exit 1
    fi
    TARGETS+=("${candidate}")
  done
  if [[ "${#TARGETS[@]}" -eq 0 ]]; then
    echo "ERROR: WURDA_XCFRAMEWORK_TARGETS produced an empty target list" >&2
    exit 1
  fi
else
  TARGETS=("${ALL_TARGETS[@]}")
fi

has_target() {
  local needle="$1"
  local t
  for t in "${TARGETS[@]}"; do
    if [[ "${t}" == "${needle}" ]]; then
      return 0
    fi
  done
  return 1
}

echo "==> Targets: ${TARGETS[*]}"

MANIFEST="${SWIFT_DIR}/Cargo.toml"

# Cargo skips link-time optimisation when a crate is built as a static library and
# a Rust library together, so only the static library is asked for here.
for target in "${TARGETS[@]}"; do
  echo "==> Building wurda-ffi (${target})"
  cargo rustc --manifest-path "${MANIFEST}" --target-dir "${TARGET_DIR}" --locked --release \
    --target "${target}" --lib --crate-type staticlib
done

rm -rf "${OUT_DIR}"
mkdir -p \
  "${OUT_DIR}/bindings" \
  "${OUT_DIR}/headers/wurda_ffiFFI" \
  "${OUT_DIR}/stripped"

# Generate Swift bindings against an unstripped macOS staticlib so UniFFI
# metadata symbols are always intact.
echo "==> Running uniffi-bindgen (Swift)"
HOST_ARCH="$(uname -m)"
if [[ "${HOST_ARCH}" == "arm64" ]]; then
  PREFERRED_HOST="aarch64-apple-darwin"
  FALLBACK_HOST="x86_64-apple-darwin"
else
  PREFERRED_HOST="x86_64-apple-darwin"
  FALLBACK_HOST="aarch64-apple-darwin"
fi
if has_target "${PREFERRED_HOST}"; then
  HOST_TARGET="${PREFERRED_HOST}"
elif has_target "${FALLBACK_HOST}"; then
  HOST_TARGET="${FALLBACK_HOST}"
else
  echo "ERROR: uniffi-bindgen requires at least one macOS target (${PREFERRED_HOST} or ${FALLBACK_HOST}) in TARGETS" >&2
  exit 1
fi
HOST_LIB="${TARGET_DIR}/${HOST_TARGET}/release/libwurda_ffi.a"
cargo run --manifest-path "${MANIFEST}" --target-dir "${TARGET_DIR}" --locked --features bindgen --bin uniffi-bindgen -- \
  generate --library "${HOST_LIB}" --language swift --out-dir "${OUT_DIR}/bindings"

cp "${OUT_DIR}/bindings/wurda_ffiFFI.h" "${OUT_DIR}/headers/wurda_ffiFFI/wurda_ffiFFI.h"
cp "${OUT_DIR}/bindings/wurda_ffiFFI.modulemap" "${OUT_DIR}/headers/wurda_ffiFFI/module.modulemap"

# Strip debug symbols from staging copies without mutating cargo's target dir.
echo "==> Stripping debug symbols from static libraries"
STRIP_BIN="$(xcrun --find strip)"
echo "    Using strip: ${STRIP_BIN}"
for target in "${TARGETS[@]}"; do
  src="${TARGET_DIR}/${target}/release/libwurda_ffi.a"
  dst="${OUT_DIR}/stripped/${target}.a"
  cp "${src}" "${dst}"
  before_bytes="$(stat -f%z "${dst}" 2>/dev/null || stat -c%s "${dst}")"
  "${STRIP_BIN}" -S "${dst}"
  after_bytes="$(stat -f%z "${dst}" 2>/dev/null || stat -c%s "${dst}")"
  echo "    ${target}: ${before_bytes} B -> ${after_bytes} B"
done

XCFRAMEWORK_ARGS=()

if has_target "aarch64-apple-ios"; then
  XCFRAMEWORK_ARGS+=(-library "${OUT_DIR}/stripped/aarch64-apple-ios.a" -headers "${OUT_DIR}/headers")
fi

IOS_SIM_LIBS=()
if has_target "aarch64-apple-ios-sim"; then
  IOS_SIM_LIBS+=("${OUT_DIR}/stripped/aarch64-apple-ios-sim.a")
fi
if has_target "x86_64-apple-ios"; then
  IOS_SIM_LIBS+=("${OUT_DIR}/stripped/x86_64-apple-ios.a")
fi
if [[ "${#IOS_SIM_LIBS[@]}" -gt 0 ]]; then
  mkdir -p "${OUT_DIR}/lipo/ios-sim"
  if [[ "${#IOS_SIM_LIBS[@]}" -eq 2 ]]; then
    echo "==> Combining universal ios-sim slice with lipo"
    lipo -create "${IOS_SIM_LIBS[@]}" -output "${OUT_DIR}/lipo/ios-sim/libwurda_ffi.a"
  else
    echo "==> Using single-arch ios-sim slice"
    cp "${IOS_SIM_LIBS[0]}" "${OUT_DIR}/lipo/ios-sim/libwurda_ffi.a"
  fi
  XCFRAMEWORK_ARGS+=(-library "${OUT_DIR}/lipo/ios-sim/libwurda_ffi.a" -headers "${OUT_DIR}/headers")
fi

MACOS_LIBS=()
if has_target "aarch64-apple-darwin"; then
  MACOS_LIBS+=("${OUT_DIR}/stripped/aarch64-apple-darwin.a")
fi
if has_target "x86_64-apple-darwin"; then
  MACOS_LIBS+=("${OUT_DIR}/stripped/x86_64-apple-darwin.a")
fi
if [[ "${#MACOS_LIBS[@]}" -gt 0 ]]; then
  mkdir -p "${OUT_DIR}/lipo/macos"
  if [[ "${#MACOS_LIBS[@]}" -eq 2 ]]; then
    echo "==> Combining universal macos slice with lipo"
    lipo -create "${MACOS_LIBS[@]}" -output "${OUT_DIR}/lipo/macos/libwurda_ffi.a"
  else
    echo "==> Using single-arch macos slice"
    cp "${MACOS_LIBS[0]}" "${OUT_DIR}/lipo/macos/libwurda_ffi.a"
  fi
  XCFRAMEWORK_ARGS+=(-library "${OUT_DIR}/lipo/macos/libwurda_ffi.a" -headers "${OUT_DIR}/headers")
fi

if has_target "aarch64-apple-watchos"; then
  XCFRAMEWORK_ARGS+=(-library "${OUT_DIR}/stripped/aarch64-apple-watchos.a" -headers "${OUT_DIR}/headers")
fi

if has_target "aarch64-apple-watchos-sim"; then
  XCFRAMEWORK_ARGS+=(-library "${OUT_DIR}/stripped/aarch64-apple-watchos-sim.a" -headers "${OUT_DIR}/headers")
fi

echo "==> Creating WurdaFFI.xcframework"
XCFRAMEWORK="${OUT_DIR}/WurdaFFI.xcframework"
xcodebuild -create-xcframework "${XCFRAMEWORK_ARGS[@]}" -output "${XCFRAMEWORK}"

ZIP_PATH="${OUT_DIR}/WurdaFFI.xcframework.zip"
rm -f "${ZIP_PATH}" "${ZIP_PATH}.sha256"
echo "==> Zipping WurdaFFI.xcframework"
ditto -c -k --sequesterRsrc --keepParent "${XCFRAMEWORK}" "${ZIP_PATH}"

CHECKSUM="$(swift package compute-checksum "${ZIP_PATH}")"
ZIP_SIZE="$(stat -f%z "${ZIP_PATH}" 2>/dev/null || stat -c%s "${ZIP_PATH}")"
echo "${CHECKSUM}  WurdaFFI.xcframework.zip" > "${ZIP_PATH}.sha256"

echo "==> XCFramework slice sizes"
find "${XCFRAMEWORK}" -name '*.a' -exec ls -l {} \;
echo "==> Done"
echo "    XCFramework: ${XCFRAMEWORK}"
echo "    Zip:         ${ZIP_PATH} (${ZIP_SIZE} bytes)"
echo "    SHA-256:     ${CHECKSUM}"
echo "    Swift file:  ${OUT_DIR}/bindings/wurda_ffi.swift"
