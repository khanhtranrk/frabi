"""Offline smoke tests for the distribution scripts."""
import hashlib
import os
import pathlib
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parents[1]
ASSET = "frabi-x86_64-unknown-linux-gnu"
LATEST = "https://github.com/khanhtranrk/frabi/releases/latest/download/"


def executable(path, text):
    path.write_text(text)
    path.chmod(0o755)


def run(script, env, *args):
    return subprocess.run(
        ["sh", str(ROOT / script), *args],
        env=env,
        stdin=subprocess.DEVNULL,
        capture_output=True,
        text=True,
        timeout=15,
    )


def test_distribution(release_binary=None):
    with tempfile.TemporaryDirectory(prefix="frabi-distribution-") as directory:
        base = pathlib.Path(directory)
        home, tools, release = (base / name for name in ("home", "tools", "release"))
        bin_dir = base / "system-bin"
        for path in (home, tools, release, bin_dir):
            path.mkdir()
        env = os.environ | {
            "HOME": str(home),
            "PATH": f"{tools}:/usr/bin:/bin",
            "FIXTURE_RELEASE": str(release),
            "FIXTURE_LATEST": LATEST,
            "FRABI_BIN_DIR": str(bin_dir),
        }
        executable(
            tools / "uname",
            '#!/bin/sh\ncase "$1" in -s) echo Linux;; -m) echo "${FIXTURE_ARCH:-x86_64}";; esac\n',
        )
        executable(tools / "id", '#!/bin/sh\n[ "${FIXTURE_ROOT:-0}" = 1 ] && { echo 0; exit; }\nexec /usr/bin/id "$@"\n')
        executable(
            tools / "gh",
            """#!/bin/sh
case "$1:$2" in
    auth:status) test "${FIXTURE_AUTH:-0}" = 1 ;;
    release:download)
        shift 2
        while [ "$#" -gt 0 ]; do
            case "$1" in
                --dir) directory=$2 ;;
                --repo) [ "$2" = khanhtranrk/frabi ] || exit 2 ;;
                --pattern) [ "$2" = SHA256SUMS ] || asset=$2 ;;
                *) exit 2 ;;
            esac
            shift 2
        done
        cp "$FIXTURE_RELEASE/SHA256SUMS" "$FIXTURE_RELEASE/$asset" "$directory/"
        ;;
    *) exit 2 ;;
esac
""",
        )
        executable(
            tools / "curl",
            """#!/bin/sh
for arg do
    if [ "${previous:-}" = -o ]; then output=$arg; fi
    previous=$arg
done
case "$previous" in
    "$FIXTURE_LATEST"S*|"$FIXTURE_LATEST"frabi-*)
        cp "$FIXTURE_RELEASE/${previous##*/}" "$output"
        ;;
    *) exit 2 ;;
esac
""",
        )
        binary = bin_dir / "frabi"

        def prepare(version, asset=ASSET):
            payload = f"#!/bin/sh\nprintf '%s\\n' '{version}'\n"
            (release / asset).write_text(payload)
            digest = hashlib.sha256(payload.encode()).hexdigest()
            (release / "SHA256SUMS").write_text(f"{digest}  {asset}\n")

        def installed(version):
            output = subprocess.check_output([str(binary)], text=True)
            assert output.strip() == version

        prepare("first")
        result = run("install.sh", env)
        assert result.returncode == 0, result.stderr
        installed("first")
        assert binary.stat().st_mode & 0o777 == 0o755
        original_inode = binary.stat().st_ino
        result = run("install.sh", env | {"FIXTURE_ROOT": "1", "SUDO_USER": "tester"})
        assert result.returncode != 0 and "without sudo" in result.stderr
        installed("first")
        prepare("second")
        result = run("install.sh", env)
        assert result.returncode == 0, result.stderr
        installed("second")
        assert binary.stat().st_ino != original_inode
        (release / "SHA256SUMS").write_text(f"{'0' * 64}  {ASSET}\n")
        result = run("install.sh", env)
        assert result.returncode != 0 and "SHA-256 mismatch" in result.stderr
        installed("second")
        (release / ASSET).unlink()
        result = run("install.sh", env)
        assert result.returncode != 0 and "Could not download" in result.stderr
        installed("second")
        assert not list(binary.parent.glob(".frabi-install.*"))
        arm_asset = "frabi-aarch64-unknown-linux-gnu"
        prepare("arm fixture", arm_asset)
        result = run("install.sh", env | {"FIXTURE_ARCH": "aarch64", "FIXTURE_AUTH": "1"})
        assert result.returncode == 0, result.stderr
        installed("arm fixture")
        result = run("uninstall.sh", env)
        assert result.returncode == 0 and not binary.exists(), result.stderr
        result = run("uninstall.sh", env | {"FIXTURE_ROOT": "1", "SUDO_USER": "tester"})
        assert result.returncode != 0 and "without sudo" in result.stderr
        result = run("uninstall.sh", env, "--purge")
        assert result.returncode != 0
        if release_binary:
            asset = f"frabi-{os.uname().machine}-unknown-linux-gnu"
            payload = release_binary.read_bytes()
            (release / asset).write_bytes(payload)
            digest = hashlib.sha256(payload).hexdigest()
            (release / "SHA256SUMS").write_text(f"{digest}  {asset}\n")
            result = run("install.sh", env | {"FIXTURE_ARCH": os.uname().machine})
            assert result.returncode == 0, result.stderr
            output = subprocess.check_output([str(binary), "--version"], text=True)
            assert output.startswith("frabi "), output
    print("Distribution smoke tests passed")


if __name__ == "__main__":
    test_distribution(pathlib.Path(sys.argv[1]) if len(sys.argv) > 1 else None)
