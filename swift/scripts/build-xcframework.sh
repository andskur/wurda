#!/usr/bin/env bash
set -euo pipefail

# Builds WurdaFFI.xcframework across iOS, iOS Simulator, macOS, watchOS, and
# watchOS Simulator, runs uniffi-bindgen for Swift, strips debug symbols from
# staging copies of every staticlib, zips the XCFramework, and prints its byte
# size and SwiftPM SHA-256 checksum.

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SWIFT_DIR="$(cd "${SCRIPT_DIR}/.." && pwd)"
REPO_ROOT="$(cd "${SWIFT_DIR}/.." && pwd)"
TARGET_DIR="${CARGO_TARGET_DIR:-${REPO_ROOT}/target}"
OUT_DIR="${1:-${TARGET_DIR}/xcframework}"

export IPHONEOS_DEPLOYMENT_TARGET="${IPHONEOS_DEPLOYMENT_TARGET:-16.0}"
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-13.0}"
export WATCHOS_DEPLOYMENT_TARGET="${WATCHOS_DEPLOYMENT_TARGET:-27.0}"

TARGETS=(
  "aarch64-apple-ios"
  "aarch64-apple-ios-sim"
  "x86_64-apple-ios"
  "aarch64-apple-darwin"
  "x86_64-apple-darwin"
  "aarch64-apple-watchos"
  "aarch64-apple-watchos-sim"
)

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
  "${OUT_DIR}/stripped" \
  "${OUT_DIR}/lipo/ios-sim" \
  "${OUT_DIR}/lipo/macos"

# Generate Swift bindings against the unstripped host staticlib so UniFFI
# metadata symbols are always intact.
echo "==> Running uniffi-bindgen (Swift)"
HOST_ARCH="$(uname -m)"
if [[ "${HOST_ARCH}" == "arm64" ]]; then
  HOST_TARGET="aarch64-apple-darwin"
else
  HOST_TARGET="x86_64-apple-darwin"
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

echo "==> Combining universal slices with lipo"
lipo -create \
  "${OUT_DIR}/stripped/aarch64-apple-ios-sim.a" \
  "${OUT_DIR}/stripped/x86_64-apple-ios.a" \
  -output "${OUT_DIR}/lipo/ios-sim/libwurda_ffi.a"

lipo -create \
  "${OUT_DIR}/stripped/aarch64-apple-darwin.a" \
  "${OUT_DIR}/stripped/x86_64-apple-darwin.a" \
  -output "${OUT_DIR}/lipo/macos/libwurda_ffi.a"

echo "==> Creating WurdaFFI.xcframework"
XCFRAMEWORK="${OUT_DIR}/WurdaFFI.xcframework"
xcodebuild -create-xcframework \
  -library "${OUT_DIR}/stripped/aarch64-apple-ios.a" \
  -headers "${OUT_DIR}/headers" \
  -library "${OUT_DIR}/lipo/ios-sim/libwurda_ffi.a" \
  -headers "${OUT_DIR}/headers" \
  -library "${OUT_DIR}/lipo/macos/libwurda_ffi.a" \
  -headers "${OUT_DIR}/headers" \
  -library "${OUT_DIR}/stripped/aarch64-apple-watchos.a" \
  -headers "${OUT_DIR}/headers" \
  -library "${OUT_DIR}/stripped/aarch64-apple-watchos-sim.a" \
  -headers "${OUT_DIR}/headers" \
  -output "${XCFRAMEWORK}"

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
