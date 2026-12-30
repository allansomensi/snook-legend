#!/usr/bin/env python3
"""Builds the Android app: an .aab for Google Play and an .apk to install by hand.

    python3 tools/android.py                          # every ABI: .aab and .apk
    python3 tools/android.py --abi arm64-v8a --apk    # one phone's, quicker

The game is the same Rust code as on the desktop (crates/client), built as
the library the app's activity loads (crates/android); the activity and its
resources are in android/. No Gradle: the SDK's own tools pack the app
(javac, d8, aapt2, bundletool). See docs/ANDROID.md.

Needs:
  - Rust with the Android targets (rustup target add aarch64-linux-android
    armv7-linux-androideabi x86_64-linux-android)
  - the Android SDK (ANDROID_HOME): platforms;android-36, build-tools;36.x
  - the NDK, r27 or later (ANDROID_NDK_HOME, or the newest under
    $ANDROID_HOME/ndk)
  - a JDK, 17 or later (javac, jarsigner, keytool)
  - bundletool: downloaded into the Cargo target folder the first time and
    checked against its SHA-256, as are Google Play's libraries for the
    in-app review (LIBRARIES)

Native debug symbols: the release library is built with its symbol table
(the desktop's release profile strips it), and the copy packed into the app
is stripped by the NDK's llvm-strip, so the app is as small as before. The
symbol table (no DWARF) goes into the bundle's metadata
(BUNDLE-METADATA/com.android.tools.build.debugsymbols/<abi>/libsnooklegend.so.sym),
where Google Play finds it: crashes and ANRs in Play Console then show the
game's functions instead of addresses. Both copies carry the same build ID.

Signing: the upload key Google Play knows, from
  SNOOK_LEGEND_ANDROID_KEYSTORE (the file) or SNOOK_LEGEND_ANDROID_KEYSTORE_BASE64,
  SNOOK_LEGEND_ANDROID_KEYSTORE_PASSWORD, SNOOK_LEGEND_ANDROID_KEY_ALIAS and
  SNOOK_LEGEND_ANDROID_KEY_PASSWORD (the store's password when unset).
Without them a debug key (made once, in the target folder) signs: fine to
install by hand, refused by Google Play. --require-upload-key refuses that.
"""

from __future__ import annotations

import argparse
import base64
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import urllib.request
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
ANDROID = ROOT / "android"

# The app's identity on Google Play: never changes once the app is published.
APPLICATION_ID = "app.snooklegend"
# Android 8.0: adaptive icons, and every phone sold since 2017.
MIN_SDK = 26
# What Google Play asks of new apps and updates (from 31 August 2026).
TARGET_SDK = 36

# Android's names for the processors, and Rust's.
ABIS = {
    "arm64-v8a": "aarch64-linux-android",
    "armeabi-v7a": "armv7-linux-androideabi",
    "x86_64": "x86_64-linux-android",
}
# The NDK's compiler for each Rust target (armv7 is spelled armv7a there).
CLANG = {
    "aarch64-linux-android": "aarch64-linux-android",
    "armv7-linux-androideabi": "armv7a-linux-androideabi",
    "x86_64-linux-android": "x86_64-linux-android",
}
# 64-bit libraries are aligned for phones with 16 KB memory pages (Google
# Play refuses updates without it from 2027; NDK r28 does it already).
PAGE_16K = {"aarch64-linux-android", "x86_64-linux-android"}

BUNDLETOOL_VERSION = "1.18.3"
BUNDLETOOL_URL = (
    "https://github.com/google/bundletool/releases/download/"
    f"{BUNDLETOOL_VERSION}/bundletool-all-{BUNDLETOOL_VERSION}.jar"
)
BUNDLETOOL_SHA256 = "a099cfa1543f55593bc2ed16a70a7c67fe54b1747bb7301f37fdfd6d91028e29"

# Google Play's in-app review and what it needs, from Google's own Maven
# repository: (path, file's SHA-256). Their classes go into the app; the one
# activity they bring is in android/AndroidManifest.xml.
GOOGLE_MAVEN = "https://dl.google.com/android/maven2/"
LIBRARIES = [
    ("com/google/android/play/review/2.0.2/review-2.0.2.aar",
     "1602026678231dba0f7482d1244e45ff83d9ff22fc8b6d6be8961228ac7a32dd"),
    ("com/google/android/play/core-common/2.0.4/core-common-2.0.4.aar",
     "36400824014fc61d9379b13dd1ab13f6514847fb04347c0fdfe618bace78f3ed"),
    ("com/google/android/gms/play-services-tasks/18.2.0/play-services-tasks-18.2.0.aar",
     "7f2aaa8f502068eaf54356ca92aec04271d6e7c416c52c45c0d23440fcbd1654"),
    ("com/google/android/gms/play-services-basement/18.4.0/play-services-basement-18.4.0.aar",
     "ce5c936fd66814b3602f5c6a5e929911ff973d4b05f6de9996da596bef97cad2"),
]

DEBUG_PASSWORD = "android"


def fail(message: str) -> None:
    sys.exit(f"android.py: {message}")


def run(cmd: list, **kwargs) -> None:
    print("+", " ".join(str(c) for c in cmd), flush=True)
    subprocess.run([str(c) for c in cmd], check=True, **kwargs)


def game_version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    m = re.search(r'\[workspace\.package\][^\[]*?\bversion\s*=\s*"([^"]+)"', text, re.S)
    if not m:
        fail("no version in Cargo.toml's [workspace.package]")
    return m.group(1)


def version_code(version: str) -> int:
    """Google Play's version number: it must grow with every upload.

    0.13.1 is 130199, 0.13.2-beta.3 is 130203 (a pre-release comes before
    its version), 1.0.0 is 1000099.
    """
    m = re.fullmatch(r"(\d+)\.(\d+)\.(\d+)(?:-[0-9A-Za-z-]*?\.?(\d+))?", version)
    if not m:
        fail(f"can't make a version code of {version!r}")
    major, minor, patch = (int(m.group(i)) for i in (1, 2, 3))
    pre = int(m.group(4)) if m.group(4) is not None else 99
    if minor > 99 or patch > 99 or pre > 99:
        fail(f"{version!r}: minor, patch and pre-release go up to 99 in a version code")
    return major * 1_000_000 + minor * 10_000 + patch * 100 + pre


def cargo_target_dir() -> Path:
    out = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        cwd=ROOT, check=True, capture_output=True, text=True,
    ).stdout
    return Path(json.loads(out)["target_directory"])


def find_sdk() -> Path:
    for var in ("ANDROID_HOME", "ANDROID_SDK_ROOT"):
        if os.environ.get(var):
            return Path(os.environ[var])
    fail("set ANDROID_HOME to the Android SDK")


def newest(paths: list[Path]) -> Path | None:
    def key(p: Path):
        return [int(x) if x.isdigit() else 0 for x in re.split(r"[.-]", p.name)]

    return max(paths, key=key) if paths else None


def find_build_tools(sdk: Path) -> Path:
    tools = newest([p for p in (sdk / "build-tools").glob("*") if (p / "aapt2").exists()])
    if tools is None:
        fail(f"no build-tools in {sdk}: sdkmanager 'build-tools;{TARGET_SDK}.0.0'")
    return tools


def find_platform(sdk: Path) -> Path:
    jar = sdk / "platforms" / f"android-{TARGET_SDK}" / "android.jar"
    if not jar.exists():
        fail(f"no {jar}: sdkmanager 'platforms;android-{TARGET_SDK}'")
    return jar


def find_ndk(sdk: Path) -> Path:
    candidates = [
        Path(os.environ[v])
        for v in ("ANDROID_NDK_HOME", "ANDROID_NDK_ROOT", "ANDROID_NDK_LATEST_HOME")
        if os.environ.get(v)
    ]
    found = newest(list((sdk / "ndk").glob("*"))) if (sdk / "ndk").is_dir() else None
    if found:
        candidates.append(found)
    for ndk in candidates:
        props = ndk / "source.properties"
        if props.exists():
            m = re.search(r"Pkg\.Revision\s*=\s*(\d+)", props.read_text())
            if m and int(m.group(1)) >= 27:
                return ndk
            print(f"android.py: skipping {ndk} (NDK r27 or later is needed)")
    fail("no NDK r27 or later: set ANDROID_NDK_HOME")


def ndk_bin(ndk: Path) -> Path:
    prebuilt = newest(list((ndk / "toolchains" / "llvm" / "prebuilt").glob("*")))
    if prebuilt is None:
        fail(f"no LLVM toolchain in {ndk}")
    return prebuilt / "bin"


def cargo_env(triple: str, ndk: Path) -> dict:
    """Cargo's environment for one Android target: the NDK's compiler
    links the library and builds the C in the dependencies (ring)."""
    tools = ndk_bin(ndk)
    clang = tools / f"{CLANG[triple]}{MIN_SDK}-clang"
    if not clang.exists():
        fail(f"no {clang}")
    up = triple.upper().replace("-", "_")
    low = triple.replace("-", "_")
    env = dict(os.environ)
    env[f"CARGO_TARGET_{up}_LINKER"] = str(clang)
    env[f"CC_{low}"] = str(clang)
    env[f"CXX_{low}"] = str(clang) + "++"
    env[f"AR_{low}"] = str(tools / "llvm-ar")
    env["ANDROID_NDK_HOME"] = str(ndk)
    # A build ID in the library: Google Play matches the bundle's debug
    # symbols to the library by it (the NDK's clang doesn't add one when
    # rustc drives the link).
    flags = env.get(f"CARGO_TARGET_{up}_RUSTFLAGS", "") + " -C link-arg=-Wl,--build-id=sha1"
    if triple in PAGE_16K:
        flags += " -C link-arg=-Wl,-z,max-page-size=16384"
    env[f"CARGO_TARGET_{up}_RUSTFLAGS"] = flags.strip()
    return env


def build_library(triple: str, ndk: Path, profile: str) -> Path:
    """The game as libsnooklegend.so for one processor, with its symbol table
    (strip_library makes the copy that goes into the app)."""
    env = cargo_env(triple, ndk)
    if profile == "release":
        # The release profile strips everything (strip = true in Cargo.toml),
        # for the desktop's executables; here the symbols are kept, for the
        # bundle's debug symbols.
        env["CARGO_PROFILE_RELEASE_STRIP"] = "none"
    run(
        ["cargo", "build", "--locked", "--profile", profile, "--target", triple,
         "-p", "snook-legend-android"],
        cwd=ROOT, env=env,
    )
    folder = "debug" if profile == "dev" else profile
    lib = cargo_target_dir() / triple / folder / "libsnooklegend.so"
    if not lib.exists():
        fail(f"cargo made no {lib}")
    return lib


def strip_library(lib: Path, ndk: Path, work: Path, abi: str) -> tuple[Path, Path]:
    """The library to pack into the app (every symbol stripped) and its
    symbol table for Google Play (the debug info stripped: a symbol table,
    as the Android Gradle plugin's SYMBOL_TABLE level makes). The build ID
    ties the two together: without one Play couldn't match them."""
    tools = ndk_bin(ndk)
    folder = work / "native" / abi
    folder.mkdir(parents=True)
    packed = folder / "libsnooklegend.so"
    symbols = folder / "libsnooklegend.so.sym"
    run([tools / "llvm-strip", "--strip-all", "-o", packed, lib])
    run([tools / "llvm-objcopy", "--strip-debug", lib, symbols])
    notes = subprocess.run([tools / "llvm-readelf", "--notes", packed],
                           check=True, capture_output=True, text=True).stdout
    if "Build ID" not in notes:
        fail(f"{lib} has no build ID: Google Play couldn't match its symbols")
    return packed, symbols


def library_jars(target: Path, work: Path) -> list[Path]:
    """The classes of LIBRARIES (each one's classes.jar), downloaded into the
    Cargo target folder the first time and always checked."""
    jars, wrong = [], []
    for path, sha256 in LIBRARIES:
        name = path.rsplit("/", 1)[1]
        aar = target / "android" / name
        if aar.exists():
            data = aar.read_bytes()
        else:
            print(f"downloading {GOOGLE_MAVEN}{path}", flush=True)
            data = urllib.request.urlopen(GOOGLE_MAVEN + path, timeout=120).read()
        found = hashlib.sha256(data).hexdigest()
        if found != sha256:
            aar.unlink(missing_ok=True)
            wrong.append(f"{name}: SHA-256 {found}")
            continue
        aar.parent.mkdir(parents=True, exist_ok=True)
        aar.write_bytes(data)
        jar = work / f"{Path(name).stem}.jar"
        with zipfile.ZipFile(aar) as z:
            jar.write_bytes(z.read("classes.jar"))
        jars.append(jar)
    if wrong:
        fail("not the libraries expected:\n  " + "\n  ".join(wrong))
    return jars


def build_dex(work: Path, platform: Path, build_tools: Path, jars: list[Path]) -> Path:
    """The activity (android/java), miniquad's QuadNative and Google Play's
    libraries (`jars`), as classes.dex."""
    sources = sorted((ANDROID / "java").rglob("*.java"))
    sources.append(ROOT / "vendor" / "miniquad" / "java" / "QuadNative.java")
    classes = work / "classes"
    classes.mkdir()
    # (classfile: the libraries mention annotations that aren't packed.)
    run(["javac", "--release", "11", "-Xlint:all,-options,-classfile",
         "-classpath", os.pathsep.join(str(p) for p in [platform, *jars]),
         "-d", classes, *sources])
    dex = work / "dex"
    dex.mkdir()
    run([build_tools / "d8", "--release", "--min-api", MIN_SDK, "--lib", platform,
         "--output", dex, *sorted(classes.rglob("*.class")), *jars])
    if (dex / "classes2.dex").exists():
        fail("the classes no longer fit in one classes.dex")
    return dex / "classes.dex"


def link_resources(work: Path, platform: Path, build_tools: Path, version: str,
                   compressed_libraries: bool) -> Path:
    """The manifest and the resources, in the form app bundles take.

    Google Play's bundle keeps the native library uncompressed in the app
    (loaded straight from it: smaller once installed; Play compresses the
    download itself). The APK to install by hand compresses it (a smaller
    file) and lets Android extract it.
    """
    compiled = work / "res.zip"
    if not compiled.exists():
        run([build_tools / "aapt2", "compile", "--dir", ANDROID / "res", "-o", compiled])
    manifest = ANDROID / "AndroidManifest.xml"
    if compressed_libraries:
        text = manifest.read_text(encoding="utf-8")
        if 'android:extractNativeLibs="false"' not in text:
            fail("the manifest's extractNativeLibs isn't \"false\"")
        manifest = work / "AndroidManifest-extract.xml"
        manifest.write_text(text.replace('android:extractNativeLibs="false"',
                                         'android:extractNativeLibs="true"'), encoding="utf-8")
    linked = work / ("linked-compressed.zip" if compressed_libraries else "linked.zip")
    cmd = [
        build_tools / "aapt2", "link", "--proto-format", "-o", linked,
        "-I", platform, "--manifest", manifest,
        "--min-sdk-version", MIN_SDK, "--target-sdk-version", TARGET_SDK,
        "--version-code", version_code(version), "--version-name", version,
        compiled,
    ]
    if APPLICATION_ID != "app.snooklegend":
        cmd[3:3] = ["--rename-manifest-package", APPLICATION_ID]
    run(cmd)
    return linked


def module_zip(work: Path, linked: Path, dex: Path, libraries: dict[str, Path]) -> Path:
    """The bundle's base module: manifest/, res/, resources.pb, dex/, lib/."""
    module = work / f"base-{linked.stem}.zip"
    with zipfile.ZipFile(linked) as src, zipfile.ZipFile(module, "w", zipfile.ZIP_DEFLATED) as out:
        for item in src.infolist():
            name = item.filename
            if name == "AndroidManifest.xml":
                name = "manifest/AndroidManifest.xml"
            out.writestr(name, src.read(item))
        out.write(dex, "dex/classes.dex")
        for abi, lib in libraries.items():
            out.write(lib, f"lib/{abi}/libsnooklegend.so")
    return module


def bundletool(target: Path) -> Path:
    jar = target / "android" / f"bundletool-all-{BUNDLETOOL_VERSION}.jar"
    if not jar.exists():
        jar.parent.mkdir(parents=True, exist_ok=True)
        print(f"downloading {BUNDLETOOL_URL}", flush=True)
        data = urllib.request.urlopen(BUNDLETOOL_URL, timeout=120).read()
        if hashlib.sha256(data).hexdigest() != BUNDLETOOL_SHA256:
            fail("bundletool's SHA-256 doesn't match")
        jar.write_bytes(data)
    return jar


class Key:
    """The key that signs the bundle and the APK."""

    def __init__(self, keystore: Path, store_password: str, alias: str, key_password: str, upload: bool):
        self.keystore, self.store_password = keystore, store_password
        self.alias, self.key_password, self.upload = alias, key_password, upload


def build_bundle(tool: Path, work: Path, module: Path, key: Key, compressed_libraries: bool,
                 symbols: dict[str, Path] | None = None) -> Path:
    """The app bundle, signed; with each processor's debug symbols in its
    metadata when given (Google Play's bundle)."""
    aab = work / f"{module.stem}.aab"
    config = work / f"{module.stem}-config.json"
    config.write_text(json.dumps({"optimizations": {"uncompressNativeLibraries": {
        "enabled": not compressed_libraries}}}))
    metadata = [
        f"--metadata-file=com.android.tools.build.debugsymbols/{abi}/{sym.name}:{sym}"
        for abi, sym in (symbols or {}).items()
    ]
    run(["java", "-jar", tool, "build-bundle", f"--modules={module}", f"--output={aab}",
         f"--config={config}", *metadata])
    run(["jarsigner", "-keystore", key.keystore, "-storepass", key.store_password,
         "-keypass", key.key_password, "-sigalg", "SHA256withRSA", "-digestalg", "SHA-256",
         aab, key.alias], stdout=subprocess.DEVNULL)
    return aab


def signing_key(target: Path, work: Path, require_upload: bool) -> Key:
    password = os.environ.get("SNOOK_LEGEND_ANDROID_KEYSTORE_PASSWORD")
    alias = os.environ.get("SNOOK_LEGEND_ANDROID_KEY_ALIAS")
    keystore = os.environ.get("SNOOK_LEGEND_ANDROID_KEYSTORE")
    encoded = os.environ.get("SNOOK_LEGEND_ANDROID_KEYSTORE_BASE64")
    if encoded and not keystore:
        path = work / "upload.keystore"
        path.write_bytes(base64.b64decode(encoded))
        keystore = str(path)
    if keystore and password and alias:
        key_password = os.environ.get("SNOOK_LEGEND_ANDROID_KEY_PASSWORD") or password
        return Key(Path(keystore), password, alias, key_password, True)
    if require_upload:
        fail("no upload key: set SNOOK_LEGEND_ANDROID_KEYSTORE (or _BASE64), _PASSWORD and _KEY_ALIAS")
    debug = target / "android" / "debug.keystore"
    if not debug.exists():
        debug.parent.mkdir(parents=True, exist_ok=True)
        run(["keytool", "-genkeypair", "-keystore", debug, "-storepass", DEBUG_PASSWORD,
             "-alias", "debug", "-keypass", DEBUG_PASSWORD, "-keyalg", "RSA", "-keysize", "2048",
             "-validity", "10000", "-dname", "CN=Snook Legend debug"])
    print("android.py: signing with the debug key (not for Google Play)")
    return Key(debug, DEBUG_PASSWORD, "debug", DEBUG_PASSWORD, False)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--abi", action="append", choices=sorted(ABIS),
                        help="only this processor (repeatable; all three when absent)")
    parser.add_argument("--aab", action="store_true", help="the bundle for Google Play")
    parser.add_argument("--apk", action="store_true", help="an APK to install by hand")
    parser.add_argument("--dev", action="store_true", help="Cargo's dev profile (quicker, slower game)")
    parser.add_argument("--out", type=Path, help="where to put them (the Cargo target folder's android/)")
    parser.add_argument("--require-upload-key", action="store_true",
                        help="refuse to sign with the debug key")
    parser.add_argument("--clippy", action="store_true",
                        help="only lint the game for Android (warnings are errors), build nothing")
    args = parser.parse_args()
    want_aab = args.aab or not args.apk
    want_apk = args.apk or not args.aab
    abis = args.abi or list(ABIS)

    if args.clippy:
        # The code only Android compiles (crates/client/src/android.rs…).
        ndk = find_ndk(find_sdk())
        for abi in abis:
            run(["cargo", "clippy", "--locked", "--target", ABIS[abi], "-p", "snook-legend-android",
                 "-p", "snook-legend", "--all-targets", "--", "-D", "warnings"],
                cwd=ROOT, env=cargo_env(ABIS[abi], ndk))
        return

    version = game_version()
    sdk = find_sdk()
    build_tools = find_build_tools(sdk)
    platform = find_platform(sdk)
    ndk = find_ndk(sdk)
    target = cargo_target_dir()
    out = args.out or (target / "android")
    out.mkdir(parents=True, exist_ok=True)
    print(f"Snook Legend {version} (version code {version_code(version)}) for {', '.join(abis)}")
    print(f"SDK {sdk}, build-tools {build_tools.name}, NDK {ndk}")

    built = {abi: build_library(ABIS[abi], ndk, "dev" if args.dev else "release") for abi in abis}
    tool = bundletool(target)
    with tempfile.TemporaryDirectory() as tmp:
        work = Path(tmp)
        libraries, symbols = dict(built), {}
        if not args.dev:
            # The dev profile's library goes in as it is (unstripped, for a
            # debugger), and no symbols: it never goes to Google Play.
            for abi, lib in built.items():
                libraries[abi], symbols[abi] = strip_library(lib, ndk, work, abi)
        key = signing_key(target, work, args.require_upload_key)
        dex = build_dex(work, platform, build_tools, library_jars(target, work))
        name = f"snook-legend-{version}" + ("" if key.upload else "-debug-key")
        if want_aab:
            linked = link_resources(work, platform, build_tools, version, False)
            aab = build_bundle(tool, work, module_zip(work, linked, dex, libraries), key, False, symbols)
            shutil.copy(aab, out / f"{name}.aab")
            print(f"bundle: {out / (name + '.aab')}")
        if want_apk:
            # One APK with every processor's library (compressed), made from
            # a bundle of its own.
            linked = link_resources(work, platform, build_tools, version, True)
            aab = build_bundle(tool, work, module_zip(work, linked, dex, libraries), key, True)
            apks = work / "app.apks"
            run(["java", "-jar", tool, "build-apks", f"--bundle={aab}", f"--output={apks}",
                 "--mode=universal", f"--ks={key.keystore}", f"--ks-pass=pass:{key.store_password}",
                 f"--ks-key-alias={key.alias}", f"--key-pass=pass:{key.key_password}"])
            with zipfile.ZipFile(apks) as z:
                (out / f"{name}.apk").write_bytes(z.read("universal.apk"))
            apk = out / f"{name}.apk"
            run([build_tools / "apksigner", "verify", apk])
            run([build_tools / "zipalign", "-c", "-P", "16", "4", apk])
            print(f"apk: {apk}")


if __name__ == "__main__":
    main()
