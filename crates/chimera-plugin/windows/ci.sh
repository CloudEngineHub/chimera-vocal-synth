#!/usr/bin/env bash
# What CI runs on Windows, in Git Bash: the core's tests, a build, the validators, then the plugin
# in REAPER. A failure anywhere fails the run.
set -euo pipefail
here=$(cd "$(dirname "$0")/.." && pwd)
cd "$here/../.."
tools=$(mktemp -d)
# The runner has no unzip, and Git Bash's tar is GNU's, which can't read a zip.
extract() { 7z x -y -bso0 "-o$(cygpath -w "$2")" "$(cygpath -w "$1")"; } # zip, folder

echo "::group::tests"
cargo test -p chimera-plugin --release
echo "::endgroup::"

echo "::group::build"
"$here/windows/build.sh" --package
echo "::endgroup::"

# The zip's installer, run as a tester would (CI is already an administrator, so no prompt), twice:
# onto nothing, then over itself. The host test below plays what it installed.
common=$(cygpath -u "${COMMONPROGRAMFILES:-C:\\Program Files\\Common Files}")
installer() { # "Install CHIMERA.cmd" or "Uninstall CHIMERA.cmd"
  powershell.exe -NoProfile -Command "& '$(cygpath -w "$tools/zip/CHIMERA/$1")' -NoPause; exit \$LASTEXITCODE" | tr -d '\r'
}
echo "::group::the zip's installer"
extract out/CHIMERA-windows.zip "$tools/zip"
installer "Install CHIMERA.cmd"
installer "Install CHIMERA.cmd"
# An update while a DAW has the VST3 loaded (here, its DLL held open) fails, and leaves both old
# plugins whole. The old CLAP is marked.
echo old >"$common/CLAP/CHIMERA.clap"
(cd "$common/VST3" && find CHIMERA.vst3 -type f | sort) >"$tools/before"
if powershell.exe -NoProfile -Command "\$dll = [IO.File]::Open('$(cygpath -w "$common/VST3/CHIMERA.vst3/Contents/x86_64-win/CHIMERA.vst3")', 'Open', 'Read', 'Read'); & '$(cygpath -w "$tools/zip/CHIMERA/Install CHIMERA.cmd")' -NoPause; \$code = \$LASTEXITCODE; \$dll.Close(); exit \$code"; then
  echo "an update over a loaded plugin said it worked" >&2
  exit 1
fi
(cd "$common/VST3" && find CHIMERA.vst3 -type f | sort) | diff "$tools/before" -
grep -qx old "$common/CLAP/CHIMERA.clap" || { echo "a failed update replaced the CLAP" >&2; exit 1; }
if ls -A "$common/CLAP" "$common/VST3" | grep '^\.CHIMERA'; then echo "a failed update left those behind" >&2; exit 1; fi
installer "Install CHIMERA.cmd"
cmp "$tools/zip/CHIMERA/CHIMERA.clap" "$common/CLAP/CHIMERA.clap"
cmp "$tools/zip/CHIMERA/CHIMERA.vst3/Contents/x86_64-win/CHIMERA.vst3" "$common/VST3/CHIMERA.vst3/Contents/x86_64-win/CHIMERA.vst3"
echo "::endgroup::"

echo "::group::clap-validator"
gh release download -R free-audio/clap-validator -p '*windows.zip' -D "$tools/clap-validator"
extract "$tools"/clap-validator/*.zip "$tools/clap-validator"
(cd "$tools/clap-validator" && for t in ./*.tar.gz; do [ -e "$t" ] && tar xzf "$t"; done; true)
validator=$(find "$tools/clap-validator" -iname 'clap-validator.exe' | head -1)
# the same exclusions as macos/validate.sh, for the same reasons
"$validator" validate --only-failed \
  -x 'state-reproducibility-.*' -x state-invalid-random -x process-varying-sample-rates \
  "$(cygpath -w "$PWD/target/bundled/CHIMERA.clap")"
echo "::endgroup::"

echo "::group::pluginval (VST3)"
gh release download -R Tracktion/pluginval -p 'pluginval_Windows.zip' -D "$tools/pluginval"
extract "$tools/pluginval/pluginval_Windows.zip" "$tools/pluginval"
"$(find "$tools/pluginval" -iname 'pluginval.exe' | head -1)" --strictness-level 5 --skip-gui-tests \
  --validate "$(cygpath -w "$PWD/target/bundled/CHIMERA.vst3")"
echo "::endgroup::"

echo "::group::REAPER"
"$here/host-test/run.sh"
echo "::endgroup::"

echo "::group::the zip's uninstaller"
installer "Uninstall CHIMERA.cmd"
if [ -e "$common/CLAP/CHIMERA.clap" ] || [ -e "$common/VST3/CHIMERA.vst3" ]; then
  echo "the uninstaller left CHIMERA in $common" >&2
  exit 1
fi
echo "::endgroup::"
