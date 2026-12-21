#!/usr/bin/env sh
set -eu

manifest_dir=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
tmp_dir=$(mktemp -d)
trap 'rm -rf "$tmp_dir"' EXIT HUP INT TERM

cargo test --manifest-path "$manifest_dir/Cargo.toml"
cargo clippy --manifest-path "$manifest_dir/Cargo.toml" --all-targets -- -D warnings
cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" \
    --example package_fixture -- "$tmp_dir/sample.sgp"
cmp "$tmp_dir/sample.sgp" "$manifest_dir/testdata/package-v1.sgp"
cc -std=c11 -Wall -Wextra -Werror -pedantic \
    -I "$manifest_dir/c/include" \
    "$manifest_dir/c/src/sgd_package.c" \
    "$manifest_dir/c/tests/sgdp_reader_test.c" \
    -o "$tmp_dir/sgdp_reader_test"
"$tmp_dir/sgdp_reader_test" "$tmp_dir/sample.sgp"

cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_ui_compile -- \
    "$manifest_dir/testdata/ui-presentation-v1.json" "$tmp_dir/ui-presentation.sgp"
cmp "$tmp_dir/ui-presentation.sgp" "$manifest_dir/testdata/ui-presentation-v1.sgp"
cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_ui_compile -- \
    "$manifest_dir/testdata/ui-presentation-v1.json" "$tmp_dir/ui-presentation-repeat.sgp"
cmp "$tmp_dir/ui-presentation.sgp" "$tmp_dir/ui-presentation-repeat.sgp"
cc -std=c11 -Wall -Wextra -Werror -pedantic \
    -I "$manifest_dir/c/include" \
    "$manifest_dir/c/src/sgd_package.c" \
    "$manifest_dir/c/tests/sgdp_ui_compile_test.c" \
    -o "$tmp_dir/sgdp_ui_compile_test"
"$tmp_dir/sgdp_ui_compile_test" "$tmp_dir/ui-presentation.sgp"
printf 'keep-existing-output\n' > "$tmp_dir/existing-ui-output.sgp"
if cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_ui_compile -- \
    "$manifest_dir/testdata/ui-presentation-v1.json" "$tmp_dir/existing-ui-output.sgp" >/dev/null 2>&1; then
    echo "UI compiler overwrote an existing output" >&2
    exit 1
fi
test "$(cat "$tmp_dir/existing-ui-output.sgp")" = "keep-existing-output"

cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" \
    --example max_sections_fixture -- "$tmp_dir/max-sections.sgp"
cc -std=c11 -Wall -Wextra -Werror -pedantic \
    -I "$manifest_dir/c/include" \
    "$manifest_dir/c/src/sgd_package.c" \
    "$manifest_dir/c/tests/sgdp_max_sections_test.c" \
    -o "$tmp_dir/sgdp_max_sections_test"
"$tmp_dir/sgdp_max_sections_test" "$tmp_dir/max-sections.sgp"

mkdir "$tmp_dir/project"
cp -R "$manifest_dir/../../fixtures/ci/minimal-lcf/." "$tmp_dir/project/"
if cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_export -- \
    "$tmp_dir/project" "$tmp_dir/project/forbidden.sgp" >/dev/null 2>&1; then
    echo "exporter accepted an output inside the source project" >&2
    exit 1
fi
if cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_export -- \
    "$tmp_dir/project" "$tmp_dir/same.sgp" "$tmp_dir/./same.sgp" >/dev/null 2>&1; then
    echo "exporter accepted equivalent package/report paths" >&2
    exit 1
fi
ln -s "$tmp_dir/project/RPG_RT.ini" "$tmp_dir/project-link.sgp"
if cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_export -- \
    "$tmp_dir/project" "$tmp_dir/project-link.sgp" >/dev/null 2>&1; then
    echo "exporter accepted a symlink output" >&2
    exit 1
fi
cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_export -- \
    "$tmp_dir/project" "$tmp_dir/project-a.sgp" "$tmp_dir/project-a.json"
cargo run --quiet --manifest-path "$manifest_dir/Cargo.toml" --bin sgdp_export -- \
    "$tmp_dir/project" "$tmp_dir/project-b.sgp"
cmp "$tmp_dir/project-a.sgp" "$tmp_dir/project-b.sgp"
cc -std=c11 -Wall -Wextra -Werror -pedantic \
    -I "$manifest_dir/c/include" \
    "$manifest_dir/c/src/sgd_package.c" \
    "$manifest_dir/c/tests/sgdp_snapshot_test.c" \
    -o "$tmp_dir/sgdp_snapshot_test"
"$tmp_dir/sgdp_snapshot_test" "$tmp_dir/project-a.sgp"
python3 - "$tmp_dir/project-a.json" <<'PY'
import json
import sys
from pathlib import Path

report = json.loads(Path(sys.argv[1]).read_text())
assert report["format"] == "SGDP"
assert report["package_version"] == "1.0"
assert report["project_id"].startswith("sha256:")
assert report["source_revision"].startswith("sha256:")
assert report["package_bytes"] > 32
PY
