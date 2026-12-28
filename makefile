# Requires the nightly toolchain; checks the workspace and all targets with Cargo's unstable
# lint support.
check :
	cargo +nightly check -Zcargo-lints --workspace --all-targets

# Requires cargo-shear. This target can modify Cargo.toml before checking all targets.
prune:
	cargo shear --fix
	cargo check --all-targets

# Installs the optional SVG utility's dependencies into the repository's local scripts/libs
# directory.
python-setup:
	python3 -m pip install --target ./scripts/libs/ lxml svgpathtools scour pyyaml pillow cairosvg

.PHONY: security-distributable
.PHONY: usage-distributable

# Requires latexmk and the LaTeX dependencies. Uses a temporary build directory and copies the
# resulting security PDF to the repository root.
security-distributable:
	@set -eu; \
		build_dir=$$(mktemp -d); \
		trap 'rm -rf "$$build_dir"' EXIT; \
		cd documentation/security; \
		latexmk -pdf -interaction=nonstopmode -halt-on-error \
			-jobname=SECURITY \
			-outdir="$$build_dir" main.tex; \
		cp "$$build_dir/SECURITY.pdf" ../../Silima-Information-Security-Reference.pdf

# Builds the game-content usage reference PDF using the same temporary-directory strategy.
usage-distributable:
	@set -eu; \
		build_dir=$$(mktemp -d); \
		trap 'rm -rf "$$build_dir"' EXIT; \
		cd documentation/fair-use; \
		latexmk -pdf -interaction=nonstopmode -halt-on-error \
			-jobname=FAIRUSE \
			-outdir="$$build_dir" main.tex; \
		cp "$$build_dir/FAIRUSE.pdf" ../../Silima-Game-Content-Usage.pdf

# Copies defaults over the working configuration. Note that the recipe currently references the
# old scripts/ location;
# the embedded default template now lives under default-files/.
reset-config:
	cp default-files/config.default.yaml config.yaml
